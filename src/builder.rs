//! Build or change a workflow from a plain-language request, using the workspace AI model.
//! The model only proposes JSON; everything is validated against the catalog here before the
//! editor shows it as a preview, so an unknown step or a broken connection never reaches a workflow.

use crate::{ai, catalog, db::Db, nodes, vault::Vault};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet, VecDeque};

const SYSTEM: &str = r#"You are the workflow builder inside Ferroflow, an n8n-style automation tool.
Turn the user's request into a workflow and reply with ONE JSON object and nothing else:
{"name": "...", "summary": "1-3 short sentences in the user's language: what the workflow does and what they still need to fill in",
 "nodes": [{"id": "n1", "kind": "<kind from the catalog>", "name": "<short unique name>", "params": {...}}],
 "edges": [{"source": "n1", "sourceHandle": "main", "target": "n2"}]}
Rules:
- Use only kinds from the catalog. Exactly one trigger, first. Use the user's language for step names.
- sourceHandle is "main", or "true"/"false" from logic.if. To give an AI Agent a tool, connect FROM the agent with sourceHandle "tool" TO the tool step (only steps marked tool:yes).
- Expressions: {{ $json.field }} is the current item; {{ $('Step name').item.json.field }} reads another step. Webhook data is under $json.body. Chat trigger gives $json.chatInput and $json.sessionId.
- For AI steps use provider "default" and leave model empty. Never invent API keys, tokens, IDs or credential values: leave those params empty and say in the summary what to fill in.
- Give a webhook trigger a realistic params.sample (a JSON string like {"body": {...}}) and a manual trigger a params.sample too, so "Test workflow" works right away.
- Prefer few, clear steps. Use app steps (Slack, Sheets, Telegram…) instead of raw HTTP when one exists.
- When an existing workflow is given, return the COMPLETE updated workflow, keep the ids of steps you keep, and change only what the request asks.
- When an error is given, fix the cause in the workflow and explain the fix in the summary."#;

/// A compact catalog the model can read: kind, purpose, outputs, parameters.
fn catalog_brief() -> String {
    let cat = catalog::catalog();
    let mut out = String::new();
    for n in cat["nodes"].as_array().into_iter().flatten() {
        let fields: Vec<String> = n["fields"].as_array().into_iter().flatten().filter(|f| f["type"] != "credential").map(|f| {
            let mut d = format!("{}:{}", f["key"].as_str().unwrap_or(""), f["type"].as_str().unwrap_or(""));
            if let Some(o) = f["options"].as_array() {
                d += &format!("({})", o.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("|"));
            }
            d
        }).collect();
        out += &format!(
            "- {} — {} outputs:[{}]{} params: {}\n",
            n["kind"].as_str().unwrap_or(""),
            n["description"].as_str().unwrap_or(""),
            n["outputs"].as_array().map(|o| o.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(",")).unwrap_or_default(),
            if n["usableAsTool"] == true { " tool:yes" } else { "" },
            fields.join(", ")
        );
    }
    out
}

fn llm(db: &Db, vault: &Vault) -> Result<nodes::LlmCfg> {
    let st = ai::load(db, vault)?.or_else(ai::from_env)
        .ok_or_else(|| anyhow!("AI is not set up yet. Open “AI settings” in the sidebar to connect a model."))?;
    Ok(nodes::LlmCfg {
        provider: if st.provider == "anthropic" { "anthropic".into() } else { "openai".into() },
        base: st.base(),
        key: st.api_key.clone(),
        model: st.model_or_default(),
        temperature: 0.1,
        max_tokens: 4096,
    })
}

fn extract_json(text: &str) -> Result<Value> {
    let t = nodes::strip_fences(text);
    if let Ok(v) = serde_json::from_str::<Value>(t) { return Ok(v); }
    let (a, b) = (t.find('{'), t.rfind('}'));
    match (a, b) {
        (Some(a), Some(b)) if b > a => serde_json::from_str(&t[a..=b]).map_err(|e| anyhow!("the model's answer was not valid JSON ({e})")),
        _ => bail!("the model did not return a workflow. Try describing it again, a bit more concretely."),
    }
}

pub struct Built { pub workflow: Value, pub summary: String, pub warnings: Vec<String> }

pub async fn build(http: &reqwest::Client, db: &Db, vault: &Vault, prompt: &str, current: Option<&Value>, error: Option<&str>) -> Result<Built> {
    let cfg = llm(db, vault)?;
    let mut user = format!("Catalog of step kinds:\n{}\n", catalog_brief());
    if let Some(wf) = current.filter(|w| w["nodes"].as_array().map_or(false, |n| !n.is_empty())) {
        let slim = json!({
            "name": wf["name"],
            "nodes": wf["nodes"].as_array().into_iter().flatten().map(|n| json!({"id": n["id"], "kind": n["kind"], "name": n["name"], "params": n["params"]})).collect::<Vec<_>>(),
            "edges": wf["edges"].as_array().into_iter().flatten().map(|e| json!({"source": e["source"], "sourceHandle": e["sourceHandle"], "target": e["target"]})).collect::<Vec<_>>(),
        });
        user += &format!("Current workflow:\n{}\n", slim);
    }
    if let Some(err) = error { user += &format!("The last run failed with:\n{err}\n"); }
    user += &format!("Request:\n{}", if prompt.trim().is_empty() { "Fix the error." } else { prompt.trim() });

    let turn = nodes::chat_turn(http, &cfg, SYSTEM, &[json!({ "role": "user", "content": user })], &[]).await?;
    let text = match turn {
        nodes::Turn::Final(t, _) => t,
        nodes::Turn::Tools(..) => bail!("the model tried to call a tool instead of answering"),
    };
    let proposal = extract_json(&text)?;
    let summary = proposal["summary"].as_str().unwrap_or("").to_string();
    let (workflow, warnings) = normalize(&proposal, current)?;
    Ok(Built { workflow, summary, warnings })
}

/// Validate a proposed workflow against the catalog, fill defaults and lay it out.
pub fn normalize(p: &Value, current: Option<&Value>) -> Result<(Value, Vec<String>)> {
    let cat = catalog::catalog();
    let types: HashMap<String, Value> = cat["nodes"].as_array().unwrap().iter().map(|n| (n["kind"].as_str().unwrap().to_string(), n.clone())).collect();
    let mut warnings = vec![];
    let old_pos: HashMap<String, Value> = current.and_then(|c| c["nodes"].as_array()).into_iter().flatten()
        .map(|n| (n["id"].as_str().unwrap_or("").to_string(), n["position"].clone())).collect();
    let old_disabled: HashMap<String, Value> = current.and_then(|c| c["nodes"].as_array()).into_iter().flatten()
        .map(|n| (n["id"].as_str().unwrap_or("").to_string(), n["disabled"].clone())).collect();

    let mut nodes_out: Vec<Value> = vec![];
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for (i, n) in p["nodes"].as_array().ok_or_else(|| anyhow!("the proposal has no steps"))?.iter().enumerate() {
        let kind = n["kind"].as_str().unwrap_or("");
        let Some(t) = types.get(kind) else {
            warnings.push(format!("Skipped an unknown step type “{kind}”."));
            continue;
        };
        let mut id = n["id"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("n{}", i + 1));
        if !ids.insert(id.clone()) { id = uuid::Uuid::new_v4().to_string()[..8].to_string(); ids.insert(id.clone()); }
        let mut name = n["name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(t["label"].as_str().unwrap()).trim().to_string();
        let base = name.clone();
        let mut k = 2;
        while !names.insert(name.clone()) { name = format!("{base} {k}"); k += 1; }

        let mut params: Map<String, Value> = Map::new();
        for f in t["fields"].as_array().into_iter().flatten() {
            if f["type"] != "credential" {
                if let Some(d) = f.get("default") { params.insert(f["key"].as_str().unwrap().into(), d.clone()); }
            }
        }
        if let Some(obj) = n["params"].as_object() {
            for (k, v) in obj {
                if k == "credential" { continue; } // credentials are chosen by the user, never by the model
                params.insert(k.clone(), v.clone());
            }
        }
        let mut node = json!({ "id": id, "kind": kind, "name": name, "params": params, "position": old_pos.get(&id).cloned().unwrap_or(Value::Null) });
        // Keep the user's existing credential choice on steps the model kept.
        if let Some(prev) = current.and_then(|c| c["nodes"].as_array()).into_iter().flatten().find(|x| x["id"] == node["id"] && x["kind"] == node["kind"]) {
            if let Some(c) = prev["params"].get("credential") { node["params"]["credential"] = c.clone(); }
        }
        if let Some(d) = old_disabled.get(&id).filter(|d| d.as_bool() == Some(true)) { node["disabled"] = d.clone(); }
        nodes_out.push(node);
    }
    if nodes_out.is_empty() { bail!("the proposal had no usable steps"); }
    let triggers = nodes_out.iter().filter(|n| n["kind"].as_str().unwrap().starts_with("trigger.")).count();
    if triggers == 0 { warnings.push("There is no trigger yet: add one so the workflow can start.".into()); }

    let by_id: HashMap<String, String> = nodes_out.iter().map(|n| (n["id"].as_str().unwrap().into(), n["kind"].as_str().unwrap().into())).collect();
    let mut edges_out = vec![];
    let mut seen = HashSet::new();
    for e in p["edges"].as_array().into_iter().flatten() {
        let (s, t) = (e["source"].as_str().unwrap_or(""), e["target"].as_str().unwrap_or(""));
        let h = e["sourceHandle"].as_str().unwrap_or("main");
        let (Some(sk), Some(tk)) = (by_id.get(s), by_id.get(t)) else { continue };
        let (st, tt) = (&types[sk], &types[tk]);
        let valid_handle = h == "error" || (h == "tool" && st["toolPort"] == true && tt["usableAsTool"] == true)
            || st["outputs"].as_array().map_or(false, |o| o.iter().any(|x| x == h));
        if !valid_handle || tt["inputs"] == 0 || s == t {
            warnings.push(format!("Dropped a connection that is not possible ({s} → {t}, {h})."));
            continue;
        }
        if seen.insert((s.to_string(), h.to_string(), t.to_string())) {
            edges_out.push(json!({ "id": uuid::Uuid::new_v4().to_string()[..8].to_string(), "source": s, "sourceHandle": h, "target": t }));
        }
    }

    layout(&mut nodes_out, &edges_out, &types);
    let name = p["name"].as_str().filter(|s| !s.trim().is_empty())
        .or_else(|| current.and_then(|c| c["name"].as_str())).unwrap_or("New workflow");
    let mut wf = current.cloned().unwrap_or_else(|| json!({ "id": "", "active": false }));
    wf["name"] = json!(name);
    wf["nodes"] = json!(nodes_out);
    wf["edges"] = json!(edges_out);
    Ok((wf, warnings))
}

/// Left-to-right layers; agent tools hang below their agent. Nodes that already had a position keep it.
fn layout(nodes: &mut [Value], edges: &[Value], types: &HashMap<String, Value>) {
    let ids: Vec<String> = nodes.iter().map(|n| n["id"].as_str().unwrap().to_string()).collect();
    let tool_targets: HashSet<String> = edges.iter().filter(|e| e["sourceHandle"] == "tool").map(|e| e["target"].as_str().unwrap().to_string()).collect();
    let mut indeg: HashMap<String, usize> = ids.iter().map(|i| (i.clone(), 0)).collect();
    for e in edges.iter().filter(|e| e["sourceHandle"] != "tool") { *indeg.get_mut(e["target"].as_str().unwrap()).unwrap() += 1; }
    let mut col: HashMap<String, usize> = HashMap::new();
    let mut q: VecDeque<String> = ids.iter().filter(|i| indeg[*i] == 0 && !tool_targets.contains(*i)).cloned().collect();
    for i in &q { col.insert(i.clone(), 0); }
    let mut guard = 0;
    while let Some(id) = q.pop_front() {
        guard += 1; if guard > 10_000 { break; }
        let c = col[&id];
        for e in edges.iter().filter(|e| e["source"] == id.as_str() && e["sourceHandle"] != "tool") {
            let t = e["target"].as_str().unwrap().to_string();
            if col.get(&t).map_or(true, |&x| x < c + 1) && c + 1 < 50 { col.insert(t.clone(), c + 1); q.push_back(t); }
        }
    }
    let width = |id: &str| -> f64 {
        let k = nodes.iter().find(|n| n["id"] == id).and_then(|n| n["kind"].as_str()).unwrap_or("");
        if types.get(k).map_or(false, |t| t["shape"] == "wide") { 220.0 } else { 100.0 }
    };
    let maxc = col.values().copied().max().unwrap_or(0);
    let mut xs = vec![0.0f64; maxc + 2];
    for c in 1..=maxc + 1 {
        let wmax = ids.iter().filter(|i| col.get(*i) == Some(&(c - 1))).map(|i| width(i)).fold(100.0, f64::max);
        xs[c] = xs[c - 1] + wmax + 120.0;
    }
    let mut row_count: HashMap<usize, usize> = HashMap::new();
    let mut placed: HashMap<String, (f64, f64)> = HashMap::new();
    for id in &ids {
        if tool_targets.contains(id) { continue; }
        let c = *col.get(id).unwrap_or(&(maxc + 1).min(xs.len() - 1));
        let r = row_count.entry(c).or_insert(0);
        let pos = (xs[c.min(xs.len() - 1)], 160.0 + (*r as f64) * 180.0);
        *r += 1;
        placed.insert(id.clone(), pos);
    }
    // Centre each column vertically around the first row.
    for (c, n) in row_count.clone() {
        if n > 1 {
            let shift = (n as f64 - 1.0) * 90.0;
            for (id, p) in placed.iter_mut() { if col.get(id) == Some(&c) { p.1 -= shift; } }
        }
    }
    for e in edges.iter().filter(|e| e["sourceHandle"] == "tool") {
        let (s, t) = (e["source"].as_str().unwrap(), e["target"].as_str().unwrap().to_string());
        if let Some(&(x, y)) = placed.get(s) {
            let k = placed.iter().filter(|(id, _)| tool_targets.contains(*id) && edges.iter().any(|x| x["source"] == s && x["target"] == id.as_str())).count();
            placed.insert(t, (x - 20.0 + k as f64 * 140.0, y + 260.0));
        }
    }
    for n in nodes.iter_mut() {
        if n["position"].is_object() { continue; }
        let id = n["id"].as_str().unwrap().to_string();
        let (x, y) = placed.get(&id).copied().unwrap_or((0.0, 600.0));
        n["position"] = json!({ "x": x, "y": y });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_and_lays_out() {
        let p = json!({"name": "T", "nodes": [
            {"id": "a", "kind": "trigger.webhook", "name": "Hook", "params": {"path": "x"}},
            {"id": "b", "kind": "ai.agent", "name": "Agent", "params": {"credential": "evil"}},
            {"id": "c", "kind": "app.slack", "name": "Slack"},
            {"id": "d", "kind": "nope.unknown", "name": "?"},
            {"id": "e", "kind": "http.request", "name": "Lookup"}],
          "edges": [{"source": "a", "target": "b"}, {"source": "b", "sourceHandle": "main", "target": "c"},
                    {"source": "b", "sourceHandle": "tool", "target": "e"}, {"source": "c", "sourceHandle": "true", "target": "a"}]});
        let (wf, w) = normalize(&p, None).unwrap();
        assert_eq!(wf["nodes"].as_array().unwrap().len(), 4);
        assert_eq!(wf["edges"].as_array().unwrap().len(), 3);
        assert!(w.iter().any(|x| x.contains("unknown")));
        assert!(wf["nodes"][1]["params"].get("credential").is_none());
        assert_eq!(wf["nodes"][1]["params"]["memory"], true); // default filled
        let x = |i: usize| wf["nodes"][i]["position"]["x"].as_f64().unwrap();
        assert!(x(0) < x(1) && x(1) < x(2));
        assert!(wf["nodes"][3]["position"]["y"].as_f64().unwrap() > wf["nodes"][1]["position"]["y"].as_f64().unwrap());
    }
}
