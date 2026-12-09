//! Marketplace: ready-made automations users can install with one click.
//! The built-in catalog ships inside the binary; `FERRO_MARKETPLACE_URL` can point at a remote
//! catalog (same JSON format) whose items are added on top. Items marked `"price": "pro"`
//! install only on the Pro edition.

use crate::{api::{ApiErr, AppState, R}, model::Workflow};
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}, Json, Router};
use serde_json::{json, Value};
use std::{sync::Mutex, time::{Duration, Instant}};

const BUILTIN: &str = include_str!("../marketplace/catalog.json");
static REMOTE: Mutex<Option<(Instant, Vec<Value>)>> = Mutex::new(None);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/marketplace", get(list))
        .route("/api/marketplace/:id/install", post(install))
}

async fn items(http: &reqwest::Client) -> Vec<Value> {
    let mut out: Vec<Value> = serde_json::from_str::<Value>(BUILTIN).ok()
        .and_then(|v| v["items"].as_array().cloned()).unwrap_or_default();
    if let Ok(url) = std::env::var("FERRO_MARKETPLACE_URL") {
        let cached = REMOTE.lock().unwrap().as_ref().filter(|(t, _)| t.elapsed() < Duration::from_secs(600)).map(|(_, v)| v.clone());
        let remote = match cached {
            Some(v) => v,
            None => {
                let fetched = async {
                    let r = http.get(&url).timeout(Duration::from_secs(8)).send().await.ok()?;
                    let v: Value = r.json().await.ok()?;
                    v["items"].as_array().cloned()
                }.await.unwrap_or_default();
                *REMOTE.lock().unwrap() = Some((Instant::now(), fetched.clone()));
                fetched
            }
        };
        for it in remote {
            if !out.iter().any(|x| x["id"] == it["id"]) { out.push(it); }
        }
    }
    out
}

/// The list leaves out the full workflow but keeps the step kinds, so the UI can show app logos.
async fn list(State(s): State<AppState>) -> R<Json<Value>> {
    let pro = crate::pro::EDITION == "pro";
    let list: Vec<Value> = items(&s.http).await.into_iter().map(|mut it| {
        let kinds: Vec<Value> = it["workflow"]["nodes"].as_array().into_iter().flatten().map(|n| n["kind"].clone()).collect();
        let steps: Vec<Value> = it["workflow"]["nodes"].as_array().into_iter().flatten().map(|n| json!({ "kind": n["kind"], "name": n["name"] })).collect();
        it.as_object_mut().map(|o| o.remove("workflow"));
        it["kinds"] = json!(kinds);
        it["steps"] = json!(steps);
        it["locked"] = json!(it["price"] == "pro" && !pro);
        it
    }).collect();
    Ok(Json(json!({ "edition": crate::pro::EDITION, "items": list })))
}

async fn install(State(s): State<AppState>, Path(id): Path<String>) -> R<Json<Workflow>> {
    let item = items(&s.http).await.into_iter().find(|x| x["id"] == id.as_str())
        .ok_or_else(|| ApiErr(StatusCode::NOT_FOUND, "automation not found".into()))?;
    if item["price"] == "pro" && crate::pro::EDITION != "pro" {
        return Err(ApiErr(StatusCode::PAYMENT_REQUIRED, "This automation is part of Ferroflow Pro.".into()));
    }
    let mut wf: Workflow = serde_json::from_value(item["workflow"].clone())
        .map_err(|e| ApiErr(StatusCode::INTERNAL_SERVER_ERROR, format!("broken catalog item: {e}")))?;
    let existing = s.db.list_workflows()?;
    // Unique name and webhook paths, so installing twice never clashes.
    let names: Vec<String> = existing.iter().map(|w| w.name.clone()).collect();
    let mut name = wf.name.clone();
    let mut k = 2;
    while names.contains(&name) { name = format!("{} ({k})", wf.name); k += 1; }
    wf.name = name;
    let used: Vec<String> = existing.iter().flat_map(|w| w.nodes.iter()).filter(|n| n.kind == "trigger.webhook")
        .filter_map(|n| n.param_str("path").map(|p| p.trim_matches('/').to_string())).collect();
    for n in wf.nodes.iter_mut().filter(|n| n.kind == "trigger.webhook") {
        let base = n.param_str("path").unwrap_or("hook").trim_matches('/').to_string();
        let mut p = base.clone();
        let mut i = 2;
        while used.contains(&p) { p = format!("{base}-{i}"); i += 1; }
        n.params["path"] = json!(p);
    }
    wf.id = String::new();
    wf.active = false;
    s.db.save_workflow(&mut wf)?;
    Ok(Json(wf))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_valid() {
        let v: Value = serde_json::from_str(BUILTIN).unwrap();
        let kinds: Vec<String> = crate::catalog::catalog()["nodes"].as_array().unwrap().iter().map(|n| n["kind"].as_str().unwrap().to_string()).collect();
        for it in v["items"].as_array().unwrap() {
            let wf: Workflow = serde_json::from_value(it["workflow"].clone()).unwrap_or_else(|e| panic!("{}: {e}", it["id"]));
            assert!(wf.nodes.iter().any(|n| n.is_trigger()), "{} has no trigger", it["id"]);
            for n in &wf.nodes { assert!(kinds.contains(&n.kind), "{}: unknown kind {}", it["id"], n.kind); }
            for e in &wf.edges {
                assert!(wf.nodes.iter().any(|n| n.id == e.source) && wf.nodes.iter().any(|n| n.id == e.target), "{}: dangling edge", it["id"]);
            }
            assert!(matches!(it["price"].as_str(), Some("free") | Some("pro")));
        }
    }
}
