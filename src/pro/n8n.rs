//! Import n8n workflow JSON (copy from n8n with Ctrl+C or "Download"). Known nodes are converted
//! with their main settings; anything else becomes a deactivated placeholder so the graph stays intact.

use anyhow::{anyhow, Result};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// n8n resource locators look like { "__rl": true, "value": "...", "mode": "list" }.
fn rl(v: &Value) -> Value {
    if let Some(o) = v.as_object() {
        if let Some(x) = o.get("value") { return x.clone(); }
    }
    v.clone()
}
fn st(v: &Value) -> String {
    match rl(v) { Value::String(s) => s, Value::Null => String::new(), x => x.to_string() }
}
fn get<'a>(p: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(p, |acc, k| acc.get(k).unwrap_or(&Value::Null))
}
/// "={{ $json.x }}" → "$json.x" for places that want a bare expression (If conditions).
fn bare(v: &Value) -> String {
    let s = st(v);
    let t = s.trim().trim_start_matches('=').trim();
    if let Some(inner) = t.strip_prefix("{{").and_then(|x| x.strip_suffix("}}")) { return inner.trim().to_string(); }
    if t.parse::<f64>().is_ok() || t == "true" || t == "false" { return t.to_string(); }
    format!("{:?}", t) // a quoted string literal
}
fn pairs(list: &Value) -> Map<String, Value> {
    let mut m = Map::new();
    for x in list.as_array().into_iter().flatten() {
        if let Some(n) = x["name"].as_str() { m.insert(n.into(), json!(st(&x["value"]))); }
    }
    m
}

fn condition(p: &Value, version: f64) -> Option<String> {
    let comb = if get(p, "conditions.combinator").as_str() == Some("or") { " || " } else { " && " };
    if version >= 2.0 {
        let parts: Vec<String> = get(p, "conditions.conditions").as_array()?.iter().map(|c| {
            let (l, r) = (bare(&c["leftValue"]), bare(&c["rightValue"]));
            match c["operator"]["operation"].as_str().unwrap_or("equals") {
                "equals" => format!("{l} == {r}"),
                "notEquals" => format!("{l} != {r}"),
                "gt" => format!("{l} > {r}"), "gte" => format!("{l} >= {r}"),
                "lt" => format!("{l} < {r}"), "lte" => format!("{l} <= {r}"),
                "contains" => format!("{l}.contains({r})"),
                "notContains" => format!("!{l}.contains({r})"),
                "startsWith" => format!("{l}.starts_with({r})"),
                "endsWith" => format!("{l}.ends_with({r})"),
                "exists" | "notEmpty" | "isNotEmpty" => format!("{l} != ()"),
                "notExists" | "empty" | "isEmpty" => format!("{l} == ()"),
                "true" => format!("{l} == true"), "false" => format!("{l} == false"),
                op => format!("{l} == {r} /* n8n operator '{op}' — check */"),
            }
        }).collect();
        return Some(parts.join(comb));
    }
    // v1: conditions.{string,number,boolean}[{value1, operation, value2}]
    let mut parts = vec![];
    for kind in ["string", "number", "boolean"] {
        for c in get(p, &format!("conditions.{kind}")).as_array().into_iter().flatten() {
            let (l, r) = (bare(&c["value1"]), bare(&c["value2"]));
            let op = match c["operation"].as_str().unwrap_or("equal") {
                "larger" => ">", "largerEqual" => ">=", "smaller" => "<", "smallerEqual" => "<=", "notEqual" => "!=",
                "contains" => { parts.push(format!("{l}.contains({r})")); continue; }
                _ => "==",
            };
            parts.push(format!("{l} {op} {r}"));
        }
    }
    if parts.is_empty() { None } else { Some(parts.join(comb)) }
}

fn cron_from_rule(p: &Value) -> Option<String> {
    let iv = get(p, "rule.interval").as_array()?.first()?.clone();
    match iv["field"].as_str().unwrap_or("days") {
        "cronExpression" => iv["expression"].as_str().map(String::from),
        "minutes" => Some(format!("*/{} * * * *", iv["minutesInterval"].as_u64().unwrap_or(5))),
        "hours" => Some(format!("{} */{} * * *", iv["triggerAtMinute"].as_u64().unwrap_or(0), iv["hoursInterval"].as_u64().unwrap_or(1))),
        "weeks" => Some(format!("{} {} * * {}", iv["triggerAtMinute"].as_u64().unwrap_or(0), iv["triggerAtHour"].as_u64().unwrap_or(9),
            iv["triggerAtDay"].as_array().map(|d| d.iter().filter_map(|x| x.as_u64()).map(|x| x.to_string()).collect::<Vec<_>>().join(",")).filter(|s| !s.is_empty()).unwrap_or("1".into()))),
        _ => Some(format!("{} {} * * *", iv["triggerAtMinute"].as_u64().unwrap_or(0), iv["triggerAtHour"].as_u64().unwrap_or(9))),
    }
}

/// Returns (kind, params) or None for unsupported nodes.
fn convert(t: &str, p: &Value, version: f64, warn: &mut Vec<String>, name: &str) -> Option<(&'static str, Value)> {
    let short = t.rsplit('.').next().unwrap_or(t).trim_end_matches("Tool");
    Some(match short {
        "manualTrigger" | "start" => ("trigger.manual", json!({})),
        "webhook" => ("trigger.webhook", json!({ "path": st(&p["path"]), "method": p["httpMethod"].as_str().unwrap_or("GET") })),
        "scheduleTrigger" | "cron" => ("trigger.schedule", json!({ "cron": cron_from_rule(p).unwrap_or_else(|| { warn.push(format!("{name}: schedule converted to weekdays 09:00 — check it.")); "0 9 * * Mon-Fri".into() }) })),
        "chatTrigger" => ("trigger.chat", json!({})),
        "agent" => {
            let mut q = json!({ "provider": "default", "model": "", "memory": false });
            if p["promptType"] == "define" { q["prompt"] = json!(st(&p["text"])); }
            if let Some(sm) = get(p, "options.systemMessage").as_str() { q["system"] = json!(sm); }
            if let Some(n) = get(p, "options.maxIterations").as_u64() { q["maxIterations"] = json!(n); }
            ("ai.agent", q)
        }
        "chainLlm" | "openAi" => ("ai.llm", json!({ "provider": "default", "model": "", "prompt": st(if p["text"].is_null() { &p["prompt"] } else { &p["text"] }) })),
        "httpRequest" => {
            let mut q = json!({ "method": p["method"].as_str().unwrap_or("GET"), "url": st(&p["url"]) });
            q["headers"] = json!(pairs(get(p, "headerParameters.parameters")));
            q["query"] = json!(pairs(get(p, "queryParameters.parameters")));
            if p["sendBody"] == true {
                q["body"] = if p["specifyBody"] == "json" { json!(st(&p["jsonBody"])) } else { json!(Value::Object(pairs(get(p, "bodyParameters.parameters"))).to_string()) };
            }
            if p["authentication"].as_str().map_or(false, |a| a != "none") { warn.push(format!("{name}: HTTP authentication was not imported — add the header or credential again.")); }
            ("http.request", q)
        }
        "set" => {
            let mut fields = vec![];
            for a in get(p, "assignments.assignments").as_array().into_iter().flatten() {
                fields.push(json!({ "name": st(&a["name"]), "value": st(&a["value"]) }));
            }
            for kind in ["string", "number", "boolean"] {
                for a in get(p, &format!("values.{kind}")).as_array().into_iter().flatten() {
                    fields.push(json!({ "name": st(&a["name"]), "value": st(&a["value"]) }));
                }
            }
            ("data.set", json!({ "fields": fields, "keepExisting": p["includeOtherFields"] == true || p["keepOnlySet"] != true }))
        }
        "if" => ("logic.if", json!({ "condition": condition(p, version).unwrap_or_else(|| { warn.push(format!("{name}: condition could not be converted.")); "true".into() }) })),
        "filter" => {
            warn.push(format!("{name}: Filter became an If step; connect only its true output."));
            ("logic.if", json!({ "condition": condition(p, 2.0).unwrap_or_else(|| "true".into()) }))
        }
        "code" | "function" | "functionItem" => {
            let js = p["jsCode"].as_str().or(p["functionCode"].as_str()).unwrap_or("");
            warn.push(format!("{name}: JavaScript cannot run here; the code was kept as a comment. Rewrite it in the Code step (Rhai) or ask AI to convert it."));
            let commented: String = js.lines().map(|l| format!("// {l}\n")).collect();
            ("code.script", json!({ "code": format!("// Imported from n8n (JavaScript):\n{commented}items") }))
        }
        "wait" => {
            let amount = p["amount"].as_f64().unwrap_or(1.0);
            let ms = match p["unit"].as_str().unwrap_or("seconds") { "minutes" => amount * 60000.0, "hours" => amount * 3_600_000.0, _ => amount * 1000.0 };
            if ms > 60000.0 { warn.push(format!("{name}: waits longer than 60 s are capped at 60 s.")); }
            ("flow.delay", json!({ "ms": ms.min(60000.0) as u64 }))
        }
        "respondToWebhook" => ("flow.respond", json!({ "status": get(p, "options.responseCode").as_u64().unwrap_or(200),
            "body": if p["respondWith"] == "json" { st(&p["responseBody"]) } else if p["respondWith"] == "text" { st(&p["responseBody"]) } else { "{{ $json }}".into() } })),
        "splitOut" => ("data.split", json!({ "expression": format!("$json.{}", st(&p["fieldToSplitOut"])) })),
        "itemLists" => ("data.split", json!({ "expression": format!("$json.{}", st(&p["fieldToSplitOut"])) })),
        "slack" => ("app.slack", json!({ "channel": st(if p["channelId"].is_null() { &p["channel"] } else { &p["channelId"] }), "text": st(&p["text"]) })),
        "telegram" => ("app.telegram", json!({ "chatId": st(&p["chatId"]), "text": st(&p["text"]) })),
        "discord" => ("app.discord", json!({ "content": st(&p["content"]) })),
        "gmail" | "emailSend" | "microsoftOutlook" => ("app.email", json!({
            "to": st(if p["sendTo"].is_null() { &p["toEmail"] } else { &p["sendTo"] }), "subject": st(&p["subject"]),
            "text": st(if p["message"].is_null() { &p["text"] } else { &p["message"] }), "html": st(&p["html"]) })),
        "googleSheets" => {
            let sheet = st(&p["sheetName"]);
            let range = if sheet.is_empty() || sheet.starts_with("gid=") { "Sheet1".to_string() } else { sheet };
            let op = if matches!(p["operation"].as_str(), Some("read") | Some("get") | Some("lookup")) { "read" } else { "append" };
            ("app.sheets", json!({ "operation": op, "spreadsheetId": st(&p["documentId"]), "range": range }))
        }
        "notion" => ("app.notion", json!({ "operation": if p["operation"] == "getAll" { "query" } else { "create" }, "databaseId": st(&p["databaseId"]), "title": st(&p["title"]) })),
        "airtable" => ("app.airtable", json!({ "operation": if matches!(p["operation"].as_str(), Some("search") | Some("list")) { "list" } else { "create" }, "baseId": st(&p["base"]), "table": st(&p["table"]) })),
        "github" => ("app.github", json!({ "operation": if p["resource"] == "repository" { "getRepo" } else { "createIssue" }, "owner": st(&p["owner"]), "repo": st(&p["repository"]), "title": st(&p["title"]), "body": st(&p["body"]) })),
        "hubspot" => ("app.hubspot", json!({ "email": st(&p["email"]) })),
        "postgres" => ("app.postgres", json!({ "operation": if p["operation"] == "executeQuery" { "select" } else { "execute" }, "query": st(&p["query"]) })),
        "rssFeedRead" | "rssFeedReadTrigger" => ("app.rss", json!({ "url": st(&p["url"]) })),
        "noOp" => ("data.set", json!({ "fields": [], "keepExisting": true })),
        _ => return None,
    })
}

pub fn import(src: &Value) -> Result<(Value, Vec<String>)> {
    // Accept a full workflow or a clipboard snippet ({ nodes, connections }).
    let src = if src["nodes"].is_array() { src } else if src["data"]["nodes"].is_array() { &src["data"] } else {
        return Err(anyhow!("This is not n8n workflow JSON (no \"nodes\" list)."));
    };
    let mut warn = vec![];
    let mut nodes = vec![];
    let mut name_to_id: HashMap<String, String> = HashMap::new();
    let mut agent_extras: HashMap<String, Value> = HashMap::new(); // agent name -> memory/model settings
    let mut skipped_sub: HashMap<String, String> = HashMap::new(); // sub-node name -> type

    let (mut minx, mut miny) = (f64::MAX, f64::MAX);
    for n in src["nodes"].as_array().unwrap() {
        if let Some(p) = n["position"].as_array() {
            minx = minx.min(p.first().and_then(|v| v.as_f64()).unwrap_or(0.0));
            miny = miny.min(p.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0));
        }
    }
    if minx == f64::MAX { minx = 0.0; miny = 0.0; }

    for n in src["nodes"].as_array().unwrap() {
        let t = n["type"].as_str().unwrap_or("");
        let name = n["name"].as_str().unwrap_or("Step").to_string();
        let p = &n["parameters"];
        let version = n["typeVersion"].as_f64().unwrap_or(1.0);
        if t.ends_with("stickyNote") { continue; }
        // LangChain sub-nodes (models, memory) become settings on their agent.
        if t.contains("langchain.lmChat") || t.contains("langchain.lm") || t.contains("langchain.memory") {
            skipped_sub.insert(name.clone(), t.to_string());
            continue;
        }
        let pos = n["position"].as_array().map(|a| json!({
            "x": ((a[0].as_f64().unwrap_or(0.0) - minx) / 20.0).round() * 20.0,
            "y": ((a[1].as_f64().unwrap_or(0.0) - miny) / 20.0).round() * 20.0 + 100.0,
        })).unwrap_or(json!({ "x": 0, "y": 0 }));
        let id = uuid::Uuid::new_v4().to_string()[..8].to_string();
        let (kind, mut params, disabled) = match convert(t, p, version, &mut warn, &name) {
            Some((k, q)) => (k, q, n["disabled"] == true),
            None => {
                warn.push(format!("{name}: “{t}” has no Ferroflow equivalent yet — added as a deactivated placeholder."));
                ("data.set", json!({ "fields": [], "keepExisting": true, "notes": format!("Imported from n8n type {t}:\n{}", p) }), true)
            }
        };
        if n["retryOnFail"] == true { params["retries"] = json!(n["maxTries"].as_u64().unwrap_or(3).saturating_sub(1).min(5)); params["retryDelayMs"] = json!(n["waitBetweenTries"].as_u64().unwrap_or(1000)); }
        if n["continueOnFail"] == true || matches!(n["onError"].as_str(), Some("continueRegularOutput") | Some("continueErrorOutput")) { params["continueOnFail"] = json!(true); }
        if let Some(desc) = p["toolDescription"].as_str().or(p["description"].as_str()) { params["toolDescription"] = json!(desc); }
        if !n["credentials"].is_null() && kind.starts_with("app.") { warn.push(format!("{name}: choose its credential again (credentials are not exported by n8n).")); }
        let mut node = json!({ "id": id, "kind": kind, "name": name, "params": params, "position": pos });
        if disabled { node["disabled"] = json!(true); }
        name_to_id.insert(name, id);
        nodes.push(node);
    }

    let kind_of = |id: &str, nodes: &[Value]| nodes.iter().find(|n| n["id"] == id).and_then(|n| n["kind"].as_str()).unwrap_or("").to_string();
    let mut edges = vec![];
    for (src_name, conns) in src["connections"].as_object().into_iter().flatten() {
        for (ctype, outs) in conns.as_object().into_iter().flatten() {
            for (idx, list) in outs.as_array().into_iter().flatten().enumerate() {
                for c in list.as_array().into_iter().flatten() {
                    let tgt = c["node"].as_str().unwrap_or("");
                    match ctype.as_str() {
                        "main" => {
                            let (Some(s), Some(t)) = (name_to_id.get(src_name), name_to_id.get(tgt)) else { continue };
                            let k = kind_of(s, &nodes);
                            let handle = if k == "logic.if" { if idx == 0 { "true" } else { "false" } }
                                else if idx >= 1 { "error" } else { "main" };
                            if k == "logic.if" && idx > 1 { continue; }
                            edges.push(json!({ "id": uuid::Uuid::new_v4().to_string()[..8].to_string(), "source": s, "sourceHandle": handle, "target": t }));
                        }
                        "ai_tool" => {
                            // n8n draws tool → agent; Ferroflow draws agent → tool.
                            let (Some(tool), Some(agent)) = (name_to_id.get(src_name), name_to_id.get(tgt)) else { continue };
                            edges.push(json!({ "id": uuid::Uuid::new_v4().to_string()[..8].to_string(), "source": agent, "sourceHandle": "tool", "target": tool }));
                        }
                        "ai_memory" => { agent_extras.entry(tgt.to_string()).or_insert(json!({}))["memory"] = json!(src_name); }
                        "ai_languageModel" => { agent_extras.entry(tgt.to_string()).or_insert(json!({}))["model"] = json!(src_name); }
                        _ => {}
                    }
                }
            }
        }
    }
    // Fold memory/model sub-nodes into their agents.
    for (agent_name, extra) in agent_extras {
        let Some(id) = name_to_id.get(&agent_name) else { continue };
        let Some(node) = nodes.iter_mut().find(|n| n["id"] == id.as_str()) else { continue };
        if let Some(mem) = extra["memory"].as_str() {
            node["params"]["memory"] = json!(true);
            node["params"]["sessionKey"] = json!("{{ $json.sessionId }}");
            if let Some(m) = src["nodes"].as_array().unwrap().iter().find(|n| n["name"] == mem) {
                if let Some(w) = m["parameters"]["contextWindowLength"].as_u64() { node["params"]["memoryWindow"] = json!(w * 2); }
            }
        }
        if let Some(model) = extra["model"].as_str() {
            if let Some(m) = src["nodes"].as_array().unwrap().iter().find(|n| n["name"] == model) {
                let name = st(&m["parameters"]["model"]);
                let ty = m["type"].as_str().unwrap_or("");
                if !name.is_empty() {
                    node["params"]["model"] = json!(name);
                    node["params"]["provider"] = json!(if ty.contains("Anthropic") { "anthropic" } else if ty.contains("Ollama") { "ollama" } else { "openai" });
                }
            }
        }
    }
    for (n, t) in skipped_sub {
        if !t.contains("lmChat") && !t.contains("memory") { warn.push(format!("{n}: sub-node {t} was not imported.")); }
    }
    let wf = json!({ "id": "", "name": src["name"].as_str().unwrap_or("Imported from n8n"), "active": false, "nodes": nodes, "edges": edges });
    Ok((wf, warn))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_agent_with_tool_memory_and_if() {
        let src = json!({
          "name": "Support bot",
          "nodes": [
            {"name": "When chat message received", "type": "@n8n/n8n-nodes-langchain.chatTrigger", "typeVersion": 1.1, "position": [0, 0], "parameters": {}},
            {"name": "AI Agent", "type": "@n8n/n8n-nodes-langchain.agent", "typeVersion": 1.7, "position": [220, 0], "parameters": {"options": {"systemMessage": "Be nice"}}},
            {"name": "OpenAI Chat Model", "type": "@n8n/n8n-nodes-langchain.lmChatOpenAi", "typeVersion": 1, "position": [200, 200], "parameters": {"model": {"__rl": true, "value": "gpt-4o-mini"}}},
            {"name": "Window Buffer Memory", "type": "@n8n/n8n-nodes-langchain.memoryBufferWindow", "typeVersion": 1.3, "position": [320, 200], "parameters": {"contextWindowLength": 5}},
            {"name": "Orders API", "type": "n8n-nodes-base.httpRequestTool", "typeVersion": 4.2, "position": [440, 200], "parameters": {"url": "https://x.test/orders", "toolDescription": "Find orders"}},
            {"name": "Hot?", "type": "n8n-nodes-base.if", "typeVersion": 2, "position": [480, 0], "parameters": {"conditions": {"combinator": "and", "conditions": [{"leftValue": "={{ $json.score }}", "rightValue": 70, "operator": {"type": "number", "operation": "gt"}}]}}},
            {"name": "Post", "type": "n8n-nodes-base.slack", "typeVersion": 2.2, "position": [700, 0], "parameters": {"channelId": {"__rl": true, "value": "C123"}, "text": "={{ $json.output }}"}},
            {"name": "Weird", "type": "n8n-nodes-base.someUnknownThing", "typeVersion": 1, "position": [700, 200], "parameters": {}}
          ],
          "connections": {
            "When chat message received": {"main": [[{"node": "AI Agent", "type": "main", "index": 0}]]},
            "OpenAI Chat Model": {"ai_languageModel": [[{"node": "AI Agent", "type": "ai_languageModel", "index": 0}]]},
            "Window Buffer Memory": {"ai_memory": [[{"node": "AI Agent", "type": "ai_memory", "index": 0}]]},
            "Orders API": {"ai_tool": [[{"node": "AI Agent", "type": "ai_tool", "index": 0}]]},
            "AI Agent": {"main": [[{"node": "Hot?", "type": "main", "index": 0}]]},
            "Hot?": {"main": [[{"node": "Post", "type": "main", "index": 0}], [{"node": "Weird", "type": "main", "index": 0}]]}
          }
        });
        let (wf, warn) = import(&src).unwrap();
        let nodes = wf["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 6, "model and memory sub-nodes fold into the agent");
        let agent = nodes.iter().find(|n| n["kind"] == "ai.agent").unwrap();
        assert_eq!(agent["params"]["memory"], true);
        assert_eq!(agent["params"]["memoryWindow"], 10);
        assert_eq!(agent["params"]["model"], "gpt-4o-mini");
        assert_eq!(agent["params"]["system"], "Be nice");
        let iff = nodes.iter().find(|n| n["kind"] == "logic.if").unwrap();
        assert_eq!(iff["params"]["condition"], "$json.score > 70");
        let slack = nodes.iter().find(|n| n["kind"] == "app.slack").unwrap();
        assert_eq!(slack["params"]["channel"], "C123");
        let edges = wf["edges"].as_array().unwrap();
        assert!(edges.iter().any(|e| e["sourceHandle"] == "tool" && e["source"] == agent["id"]));
        assert!(edges.iter().any(|e| e["sourceHandle"] == "false"));
        assert!(warn.iter().any(|w| w.contains("someUnknownThing")));
    }
}
