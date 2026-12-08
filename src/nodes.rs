//! Built-in node implementations.

use crate::expr::{self, Ctx};
use crate::model::Node;
use anyhow::{anyhow, bail, Result};
use rhai::{Array, Dynamic, Engine, Map as RMap};
use serde_json::{json, Map, Value};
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
}

impl RunCtx {
    fn ctx<'a>(&'a self, item: &'a Value) -> Ctx<'a> {
        Ctx { item, nodes: &self.nodes, env: &self.env }
    }
    fn render_params(&self, node: &Node, item: &Value) -> Result<Value> {
        expr::render(&self.engine, &node.params, &self.ctx(item))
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

pub async fn run(node: &Node, items: Vec<Value>, rc: &mut RunCtx) -> Result<Outputs> {
    let items = if items.is_empty() { vec![json!({})] } else { items };
    match node.kind.as_str() {
        "trigger.manual" | "trigger.webhook" | "trigger.schedule" => Ok(main(items)),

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
                let mut res = llm_call(&rc.http, &p).await?;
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

fn strip_fences(t: &str) -> &str {
    let t = t.trim();
    let t = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")).unwrap_or(t);
    t.strip_suffix("```").unwrap_or(t).trim()
}

async fn llm_call(client: &reqwest::Client, p: &Value) -> Result<Value> {
    let provider = s(p, "provider").unwrap_or("openai");
    let model = s(p, "model").ok_or_else(|| anyhow!("model is required"))?.to_string();
    let prompt = p.get("prompt").map(as_text).unwrap_or_default();
    if prompt.trim().is_empty() {
        bail!("prompt is empty");
    }
    let json_mode = p.get("jsonMode").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut system = p.get("system").map(as_text).unwrap_or_default();
    if json_mode {
        system.push_str("\nRespond with a single valid JSON object and nothing else.");
    }
    let temperature = p.get("temperature").and_then(|v| v.as_f64()).unwrap_or(0.2);
    let max_tokens = p.get("maxTokens").and_then(|v| v.as_u64()).unwrap_or(1024);
    let key_env = s(p, "apiKeyEnv").map(|x| x.to_string()).unwrap_or_else(|| {
        if provider == "anthropic" { "ANTHROPIC_API_KEY".into() } else { "OPENAI_API_KEY".into() }
    });
    let key = std::env::var(&key_env).unwrap_or_default();

    let (text, usage) = if provider == "anthropic" {
        let base = s(p, "baseUrl").unwrap_or("https://api.anthropic.com/v1");
        if key.is_empty() {
            bail!("missing API key: set the {} environment variable", key_env);
        }
        let body = json!({
            "model": model, "max_tokens": max_tokens, "temperature": temperature,
            "system": system.trim(),
            "messages": [{ "role": "user", "content": prompt }]
        });
        let r: Value = client
            .post(format!("{}/messages", base.trim_end_matches('/')))
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .timeout(Duration::from_secs(120))
            .send()
            .await?
            .json()
            .await?;
        if let Some(err) = r.get("error") {
            bail!("Anthropic error: {}", err);
        }
        let text = r["content"]
            .as_array()
            .map(|a| a.iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join(""))
            .unwrap_or_default();
        (text, r.get("usage").cloned().unwrap_or(Value::Null))
    } else {
        // OpenAI and any OpenAI-compatible endpoint (Ollama, Groq, OpenRouter, vLLM, LM Studio...).
        let base = s(p, "baseUrl").unwrap_or("https://api.openai.com/v1");
        let mut messages = vec![];
        if !system.trim().is_empty() {
            messages.push(json!({ "role": "system", "content": system.trim() }));
        }
        messages.push(json!({ "role": "user", "content": prompt }));
        let mut body = json!({ "model": model, "messages": messages, "temperature": temperature, "max_tokens": max_tokens });
        if json_mode && provider == "openai" {
            body["response_format"] = json!({ "type": "json_object" });
        }
        let mut req = client
            .post(format!("{}/chat/completions", base.trim_end_matches('/')))
            .json(&body)
            .timeout(Duration::from_secs(120));
        if !key.is_empty() {
            req = req.bearer_auth(key);
        } else if provider == "openai" {
            bail!("missing API key: set the {} environment variable", key_env);
        }
        let r: Value = req.send().await?.json().await?;
        if let Some(err) = r.get("error") {
            bail!("LLM error: {}", err);
        }
        let text = r["choices"][0]["message"]["content"].as_str().unwrap_or_default().to_string();
        (text, r.get("usage").cloned().unwrap_or(Value::Null))
    };

    let mut out = json!({ "text": text, "model": model, "usage": usage });
    if json_mode {
        match serde_json::from_str::<Value>(strip_fences(&text)) {
            Ok(v) => out["data"] = v,
            Err(e) => bail!("model did not return valid JSON: {} — got: {}", e, text.chars().take(200).collect::<String>()),
        }
    }
    Ok(out)
}

/// Exposed so the script node's map type is referenced (keeps rhai's Map import meaningful).
#[allow(dead_code)]
pub fn empty_map() -> RMap {
    RMap::new()
}
