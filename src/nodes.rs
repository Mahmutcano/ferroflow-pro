//! Built-in node implementations.

use crate::db::Db;
use crate::expr::{self, Ctx};
use crate::model::{Node, Workflow};
use crate::vault::Vault;
use anyhow::{anyhow, bail, Result};
use rhai::{Array, Dynamic, Engine, Map as RMap};
use serde_json::{json, Map, Value};
use std::sync::Arc;
use std::time::Duration;

/// Output of a node: one list of items per output handle ("main", "true", "false").
pub type Outputs = Vec<(String, Vec<Value>)>;

pub struct RunCtx {
    pub engine: Engine,
    pub http: reqwest::Client,
    /// Node name -> {"json": first item, "items": [...]}, visible to expressions as `nodes`.
    pub nodes: Map<String, Value>,
    pub env: Value,
    pub response: Option<Value>,
    pub wf: Arc<Workflow>,
    pub db: Option<Arc<Db>>,
    pub vault: Option<Arc<Vault>>,
}

impl RunCtx {
    fn ctx<'a>(&'a self, item: &'a Value) -> Ctx<'a> {
        Ctx { item, nodes: &self.nodes, env: &self.env }
    }
    fn render_params(&self, node: &Node, item: &Value) -> Result<Value> {
        expr::render(&self.engine, &node.params, &self.ctx(item))
    }
    pub fn credential(&self, id: Option<&str>) -> Result<Value> {
        let id = id.filter(|x| !x.is_empty()).ok_or_else(|| anyhow!("no credential selected for this step"))?;
        let db = self.db.as_ref().ok_or_else(|| anyhow!("credentials need a database"))?;
        let vault = self.vault.as_ref().ok_or_else(|| anyhow!("credential vault is not available"))?;
        let (_, _, enc) = db.get_credential(id)?.ok_or_else(|| anyhow!("credential not found (was it deleted?)"))?;
        vault.decrypt(&enc)
    }
}

fn main(items: Vec<Value>) -> Outputs {
    vec![("main".into(), items)]
}

fn s<'a>(p: &'a Value, k: &str) -> Option<&'a str> {
    p.get(k).and_then(|v| v.as_str()).filter(|x| !x.trim().is_empty())
}

fn as_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        o => o.to_string(),
    }
}

/// Set a dotted path like `user.email` inside an object.
fn set_path(target: &mut Value, path: &str, val: Value) {
    if !target.is_object() {
        *target = json!({});
    }
    let parts: Vec<&str> = path.split('.').filter(|p| !p.is_empty()).collect();
    let mut cur = target;
    for (i, part) in parts.iter().enumerate() {
        let obj = cur.as_object_mut().unwrap();
        if i == parts.len() - 1 {
            obj.insert(part.to_string(), val);
            return;
        }
        let next = obj.entry(part.to_string()).or_insert_with(|| json!({}));
        if !next.is_object() {
            *next = json!({});
        }
        cur = next;
    }
}

#[async_recursion::async_recursion]
pub async fn run(node: &Node, items: Vec<Value>, rc: &mut RunCtx) -> Result<Outputs> {
    let items = if items.is_empty() { vec![json!({})] } else { items };
    if node.kind.starts_with("app.") {
        let mut out = vec![];
        for item in &items {
            let p = rc.render_params(node, item)?;
            let cred = if node.kind == "app.rss" { json!({}) } else { rc.credential(s(&p, "credential"))? };
            out.extend(crate::apps::run(&node.kind, &p, &cred, &rc.http).await?);
        }
        return Ok(main(out));
    }
    match node.kind.as_str() {
        "trigger.manual" | "trigger.webhook" | "trigger.schedule" | "trigger.chat" => Ok(main(items)),

        "ai.agent" => {
            let mut out = vec![];
            for item in &items {
                let p = rc.render_params(node, item)?;
                out.push(run_agent(node, &p, rc).await?);
            }
            Ok(main(out))
        }

        "data.set" => {
            let keep = node.params.get("keepExisting").and_then(|v| v.as_bool()).unwrap_or(true);
            let mut out = Vec::with_capacity(items.len());
            for item in &items {
                let p = rc.render_params(node, item)?;
                let mut obj = if keep { item.clone() } else { json!({}) };
                if let Some(fields) = p.get("fields").and_then(|f| f.as_array()) {
                    for f in fields {
                        if let Some(name) = s(f, "name") {
                            set_path(&mut obj, name, f.get("value").cloned().unwrap_or(Value::Null));
                        }
                    }
                }
                out.push(obj);
            }
            Ok(main(out))
        }

        "data.split" => {
            let field = node.param_str("expression").unwrap_or("json.items");
            let mut out = vec![];
            for item in &items {
                let v = expr::eval(&rc.engine, field, &rc.ctx(item))?;
                match v {
                    Value::Array(a) => {
                        for x in a {
                            out.push(if x.is_object() { x } else { json!({ "value": x }) });
                        }
                    }
                    Value::Null => {}
                    other => out.push(if other.is_object() { other } else { json!({ "value": other }) }),
                }
            }
            Ok(main(out))
        }

        "logic.if" => {
            let cond = node.param_str("condition").unwrap_or("true");
            let (mut t, mut f) = (vec![], vec![]);
            for item in items {
                let v = expr::eval(&rc.engine, cond, &rc.ctx(&item))?;
                if expr::truthy(&v) { t.push(item) } else { f.push(item) }
            }
            Ok(vec![("true".into(), t), ("false".into(), f)])
        }

        "code.script" => {
            let code = node.param_str("code").unwrap_or("items");
            let mut scope = rhai::Scope::new();
            let arr: Array = items.iter().map(expr::to_dyn).collect();
            scope.push("items", arr);
            scope.push_dynamic("nodes", expr::to_dyn(&Value::Object(rc.nodes.clone())));
            scope.push_dynamic("env", expr::to_dyn(&rc.env));
            scope.push("now", chrono::Utc::now().to_rfc3339());
            let d: Dynamic = rc
                .engine
                .eval_with_scope(&mut scope, code)
                .map_err(|e| anyhow!("script error: {}", e))?;
            let v = expr::from_dyn(&d);
            let out = match v {
                Value::Array(a) => a
                    .into_iter()
                    .map(|x| if x.is_object() { x } else { json!({ "value": x }) })
                    .collect(),
                Value::Object(_) => vec![v],
                Value::Null => items,
                other => vec![json!({ "value": other })],
            };
            Ok(main(out))
        }

        "flow.delay" => {
            let ms = node.params.get("ms").and_then(|v| v.as_u64()).unwrap_or(1000).min(60_000);
            tokio::time::sleep(Duration::from_millis(ms)).await;
            Ok(main(items))
        }

        "flow.respond" => {
            let first = items.first().cloned().unwrap_or(json!({}));
            let p = rc.render_params(node, &first)?;
            let status = p.get("status").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(200);
            let body = match p.get("body") {
                None | Some(Value::Null) => first.clone(),
                Some(Value::String(t)) if t.trim().is_empty() => first.clone(),
                Some(Value::String(t)) => serde_json::from_str(t).unwrap_or(Value::String(t.clone())),
                Some(other) => other.clone(),
            };
            rc.response = Some(json!({ "status": status, "body": body }));
            Ok(main(items))
        }

        "http.request" => {
            let mut out = vec![];
            for item in &items {
                let p = rc.render_params(node, item)?;
                out.push(http_call(&rc.http, &p).await?);
            }
            Ok(main(out))
        }

        "ai.llm" => {
            let mut out = vec![];
            for item in &items {
                let p = rc.render_params(node, item)?;
                let cfg = llm_cfg(&p, rc)?;
                let mut res = llm_call(&rc.http, &p, &cfg).await?;
                if p.get("mergeInput").and_then(|v| v.as_bool()).unwrap_or(false) {
                    let mut merged = item.clone();
                    set_path(&mut merged, "ai", res.take());
                    out.push(merged);
                } else {
                    out.push(res);
                }
            }
            Ok(main(out))
        }

        other => bail!("unknown node type `{}`", other),
    }
}

async fn http_call(client: &reqwest::Client, p: &Value) -> Result<Value> {
    let method = s(p, "method").unwrap_or("GET").to_uppercase();
    let url = s(p, "url").ok_or_else(|| anyhow!("URL is required"))?;
    let timeout = p.get("timeoutSec").and_then(|v| v.as_u64()).unwrap_or(30);
    let mut req = client
        .request(reqwest::Method::from_bytes(method.as_bytes())?, url)
        .timeout(Duration::from_secs(timeout));
    if let Some(h) = p.get("headers").and_then(|h| h.as_object()) {
        for (k, v) in h {
            if !k.trim().is_empty() {
                req = req.header(k.as_str(), as_text(v));
            }
        }
    }
    if let Some(q) = p.get("query").and_then(|h| h.as_object()) {
        let pairs: Vec<(String, String)> = q.iter().map(|(k, v)| (k.clone(), as_text(v))).collect();
        req = req.query(&pairs);
    }
    match p.get("body") {
        None | Some(Value::Null) => {}
        Some(Value::String(b)) if b.trim().is_empty() => {}
        Some(Value::String(b)) => {
            req = match serde_json::from_str::<Value>(b) {
                Ok(j) => req.json(&j),
                Err(_) => req.body(b.clone()),
            }
        }
        Some(other) => req = req.json(other),
    }
    let resp = req.send().await.map_err(|e| anyhow!("request failed: {}", e))?;
    let status = resp.status().as_u16();
    let headers: Map<String, Value> = resp
        .headers()
        .iter()
        .filter_map(|(k, v)| v.to_str().ok().map(|v| (k.to_string(), json!(v))))
        .collect();
    let text = resp.text().await?;
    let body = serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
    let fail = p.get("failOnError").and_then(|v| v.as_bool()).unwrap_or(true);
    if fail && status >= 400 {
        bail!("HTTP {}: {}", status, as_text(&body).chars().take(300).collect::<String>());
    }
    Ok(json!({ "status": status, "headers": headers, "body": body }))
}

pub fn strip_fences(t: &str) -> &str {
    let t = t.trim();
    let t = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")).unwrap_or(t);
    t.strip_suffix("```").unwrap_or(t).trim()
}

pub struct LlmCfg {
    pub provider: String,
    pub base: String,
    pub key: String,
    pub model: String,
    pub temperature: f64,
    pub max_tokens: u64,
}

/// Resolve provider, endpoint, key and model for an AI step.
/// Order: the step's own credential → the workspace AI settings → server env vars.
pub fn llm_cfg(p: &Value, rc: &RunCtx) -> Result<LlmCfg> {
    let asked = s(p, "provider").unwrap_or("default").to_string();
    let mut provider = asked.clone();
    let mut base = s(p, "baseUrl").map(|x| x.to_string());
    let mut key = String::new();
    let mut fallback_model = String::new();

    let settings = match (&rc.db, &rc.vault) {
        (Some(db), Some(v)) => crate::ai::load(db, v)?,
        _ => None,
    };

    if let Some(cid) = s(p, "credential") {
        let c = rc.credential(Some(cid))?;
        key = c.get("apiKey").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if base.is_none() {
            base = c.get("baseUrl").and_then(|v| v.as_str()).filter(|x| !x.is_empty()).map(|x| x.to_string());
        }
        if provider == "default" {
            provider = if key.starts_with("sk-ant-") { "anthropic".into() } else { "openai".into() };
        }
    } else {
        let pick = settings.clone().filter(|st| asked == "default" || st.provider == asked)
            .or_else(|| crate::ai::from_env().filter(|st| asked == "default" || st.provider == asked));
        match pick {
            Some(st) => {
                if provider == "default" { provider = st.provider.clone(); }
                key = st.api_key.clone();
                if base.is_none() && !st.base_url.trim().is_empty() { base = Some(st.base_url.clone()); }
                fallback_model = st.model_or_default();
            }
            None if asked == "default" => bail!("AI is not set up yet. Open “AI settings” in the sidebar and add an OpenAI or Anthropic key, or connect a local Ollama."),
            None => {}
        }
    }
    if crate::ai::needs_key(&provider) && key.is_empty() {
        bail!("missing API key for {provider}: open “AI settings” or select a credential on this step");
    }
    let base = base.unwrap_or_else(|| crate::ai::default_base(&provider).to_string());
    let model = s(p, "model").map(|x| x.to_string())
        .unwrap_or_else(|| if fallback_model.is_empty() { crate::ai::default_model(&provider).to_string() } else { fallback_model });
    // Ollama and other compatible servers speak the OpenAI wire format.
    let wire = if provider == "anthropic" { "anthropic" } else { "openai" };
    Ok(LlmCfg {
        provider: wire.to_string(),
        base: base.trim_end_matches('/').to_string(),
        key,
        model,
        temperature: p.get("temperature").and_then(|v| v.as_f64()).unwrap_or(0.2),
        max_tokens: p.get("maxTokens").and_then(|v| v.as_u64()).unwrap_or(1024),
    })
}

pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub schema: Value,
}

pub enum Turn {
    Final(String, Value),
    Tools(Value, Vec<(String, String, Value)>, Value),
}

/// One model call in the provider's native message format.
pub async fn chat_turn(http: &reqwest::Client, cfg: &LlmCfg, system: &str, messages: &[Value], tools: &[ToolDef]) -> Result<Turn> {
    if cfg.provider == "anthropic" {
        let mut body = json!({ "model": cfg.model, "max_tokens": cfg.max_tokens, "temperature": cfg.temperature, "messages": messages });
        if !system.trim().is_empty() {
            body["system"] = json!(system.trim());
        }
        if !tools.is_empty() {
            body["tools"] = json!(tools.iter().map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.schema })).collect::<Vec<_>>());
        }
        let r: Value = http
            .post(format!("{}/messages", cfg.base))
            .header("x-api-key", &cfg.key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .timeout(Duration::from_secs(180))
            .send().await?.json().await?;
        if let Some(err) = r.get("error") {
            bail!("Anthropic error: {}", err);
        }
        let blocks = r["content"].as_array().cloned().unwrap_or_default();
        let usage = r.get("usage").cloned().unwrap_or(Value::Null);
        let calls: Vec<(String, String, Value)> = blocks.iter().filter(|b| b["type"] == "tool_use")
            .map(|b| (b["id"].as_str().unwrap_or("").to_string(), b["name"].as_str().unwrap_or("").to_string(), b["input"].clone()))
            .collect();
        if !calls.is_empty() {
            return Ok(Turn::Tools(json!({ "role": "assistant", "content": blocks }), calls, usage));
        }
        let text = blocks.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("");
        Ok(Turn::Final(text, usage))
    } else {
        let mut msgs = vec![];
        if !system.trim().is_empty() {
            msgs.push(json!({ "role": "system", "content": system.trim() }));
        }
        msgs.extend(messages.iter().cloned());
        let mut body = json!({ "model": cfg.model, "messages": msgs, "temperature": cfg.temperature, "max_tokens": cfg.max_tokens });
        if !tools.is_empty() {
            body["tools"] = json!(tools.iter().map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.schema } })).collect::<Vec<_>>());
        }
        let mut req = http.post(format!("{}/chat/completions", cfg.base)).json(&body).timeout(Duration::from_secs(180));
        if !cfg.key.is_empty() {
            req = req.bearer_auth(&cfg.key);
        }
        let r: Value = req.send().await?.json().await?;
        if let Some(err) = r.get("error") {
            bail!("LLM error: {}", err);
        }
        let msg = r["choices"][0]["message"].clone();
        let usage = r.get("usage").cloned().unwrap_or(Value::Null);
        let calls: Vec<(String, String, Value)> = msg["tool_calls"].as_array().cloned().unwrap_or_default().iter().map(|c| {
            let args = c["function"]["arguments"].as_str().and_then(|a| serde_json::from_str(a).ok()).unwrap_or(json!({}));
            (c["id"].as_str().unwrap_or("").to_string(), c["function"]["name"].as_str().unwrap_or("").to_string(), args)
        }).collect();
        if !calls.is_empty() {
            return Ok(Turn::Tools(msg, calls, usage));
        }
        Ok(Turn::Final(msg["content"].as_str().unwrap_or("").to_string(), usage))
    }
}

fn tool_result_messages(cfg: &LlmCfg, results: &[(String, String)]) -> Vec<Value> {
    if cfg.provider == "anthropic" {
        vec![json!({ "role": "user", "content": results.iter().map(|(id, out)| json!({ "type": "tool_result", "tool_use_id": id, "content": out })).collect::<Vec<_>>() })]
    } else {
        results.iter().map(|(id, out)| json!({ "role": "tool", "tool_call_id": id, "content": out })).collect()
    }
}

async fn llm_call(client: &reqwest::Client, p: &Value, cfg: &LlmCfg) -> Result<Value> {
    let prompt = p.get("prompt").map(as_text).unwrap_or_default();
    if prompt.trim().is_empty() {
        bail!("prompt is empty");
    }
    let json_mode = p.get("jsonMode").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut system = p.get("system").map(as_text).unwrap_or_default();
    if json_mode {
        system.push_str("\nRespond with a single valid JSON object and nothing else.");
    }
    let messages = vec![json!({ "role": "user", "content": prompt })];
    let (text, usage) = match chat_turn(client, cfg, &system, &messages, &[]).await? {
        Turn::Final(t, u) => (t, u),
        Turn::Tools(..) => bail!("model asked for tools, but this step has none (use the AI Agent step)"),
    };
    let mut out = json!({ "text": text, "model": cfg.model, "usage": usage });
    if json_mode {
        match serde_json::from_str::<Value>(strip_fences(&text)) {
            Ok(v) => out["data"] = v,
            Err(e) => bail!("model did not return valid JSON: {} — got: {}", e, text.chars().take(200).collect::<String>()),
        }
    }
    Ok(out)
}

fn tool_name(name: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    let n = n.trim_matches('_').to_string();
    let n = if n.is_empty() { "tool".to_string() } else { n };
    n.chars().take(60).collect()
}

/// AI Agent: an LLM loop that can call the steps connected to its Tool port, with optional memory.
async fn run_agent(node: &Node, p: &Value, rc: &mut RunCtx) -> Result<Value> {
    let cfg = llm_cfg(p, rc)?;
    let prompt = p.get("prompt").map(as_text).unwrap_or_default();
    if prompt.trim().is_empty() {
        bail!("prompt is empty (for chat workflows use {{{{ $json.chatInput }}}})");
    }
    let system = p.get("system").map(as_text).unwrap_or_default();
    let max_iter = p.get("maxIterations").and_then(|v| v.as_u64()).unwrap_or(6).clamp(1, 20);

    // Tools = nodes connected to this agent's "tool" port.
    let wf = rc.wf.clone();
    let mut tools: Vec<ToolDef> = vec![];
    let mut tool_nodes: Vec<(String, Node)> = vec![];
    for e in wf.edges.iter().filter(|e| e.source == node.id && e.source_handle == "tool") {
        let Some(t) = wf.nodes.iter().find(|n| n.id == e.target) else { continue };
        if t.disabled { continue; }
        let mut name = tool_name(&t.name);
        while tool_nodes.iter().any(|(n, _)| *n == name) { name.push('_'); }
        let inputs: Vec<String> = t.param_str("toolInputs").unwrap_or("query").split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        let props: Map<String, Value> = inputs.iter().map(|i| (i.clone(), json!({ "type": "string", "description": i }))).collect();
        tools.push(ToolDef {
            name: name.clone(),
            description: t.param_str("toolDescription").map(|x| x.to_string()).unwrap_or_else(|| format!("Run the step \"{}\" ({})", t.name, t.kind)),
            schema: json!({ "type": "object", "properties": props, "required": inputs }),
        });
        tool_nodes.push((name, t.clone()));
    }

    // Memory
    let use_memory = p.get("memory").and_then(|v| v.as_bool()).unwrap_or(false);
    let session = s(p, "sessionKey").unwrap_or("default").to_string();
    let session_key = format!("{}:{}", wf.id, session);
    let mut messages: Vec<Value> = vec![];
    if use_memory {
        if let Some(db) = &rc.db {
            let window = p.get("memoryWindow").and_then(|v| v.as_i64()).unwrap_or(10).clamp(1, 100) * 2;
            for (role, content) in db.memory_load(&session_key, window)? {
                messages.push(json!({ "role": role, "content": content }));
            }
        }
    }
    messages.push(json!({ "role": "user", "content": prompt }));

    let mut steps = vec![];
    let mut final_text = String::new();
    let mut usage_all = vec![];
    for i in 0..max_iter {
        let tools_now: &[ToolDef] = if i + 1 == max_iter { &[] } else { &tools };
        match chat_turn(&rc.http, &cfg, &system, &messages, tools_now).await? {
            Turn::Final(t, u) => {
                usage_all.push(u);
                final_text = t;
                break;
            }
            Turn::Tools(assistant, calls, u) => {
                usage_all.push(u);
                messages.push(assistant);
                let mut results = vec![];
                for (id, name, args) in calls {
                    let item = if args.is_object() { args.clone() } else { json!({ "query": args }) };
                    let res = match tool_nodes.iter().find(|(n, _)| *n == name) {
                        None => Err(anyhow!("unknown tool `{}`", name)),
                        Some((_, tn)) => run(tn, vec![item.clone()], rc).await,
                    };
                    let (out_val, out_text) = match res {
                        Ok(outs) => {
                            let all: Vec<Value> = outs.into_iter().flat_map(|(_, v)| v).collect();
                            let v = if all.len() == 1 { all[0].clone() } else { Value::Array(all) };
                            let t = v.to_string();
                            (v, t.chars().take(8000).collect::<String>())
                        }
                        Err(e) => (json!({ "error": e.to_string() }), format!("Error: {}", e)),
                    };
                    steps.push(json!({ "tool": name, "input": item, "output": out_val }));
                    results.push((id, out_text));
                }
                messages.extend(tool_result_messages(&cfg, &results));
            }
        }
    }
    if use_memory {
        if let Some(db) = &rc.db {
            db.memory_append(&session_key, "user", &prompt)?;
            db.memory_append(&session_key, "assistant", &final_text)?;
        }
    }
    Ok(json!({ "output": final_text, "steps": steps, "model": cfg.model, "usage": usage_all }))
}

/// Exposed so the script node's map type is referenced (keeps rhai's Map import meaningful).
#[allow(dead_code)]
pub fn empty_map() -> RMap {
    RMap::new()
}
