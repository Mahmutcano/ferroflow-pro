use crate::{catalog, db::Db, engine, model::*, vault::Vault};
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{any, get, post},
    Json, Router,
};
use include_dir::{include_dir, Dir};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Arc};
use tower_http::cors::CorsLayer;

static UI: Dir = include_dir!("$CARGO_MANIFEST_DIR/ui/dist");

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub http: reqwest::Client,
    pub vault: Arc<Vault>,
}

impl AppState {
    pub fn deps(&self) -> engine::Deps {
        engine::Deps { http: self.http.clone(), db: Some(self.db.clone()), vault: Some(self.vault.clone()) }
    }
}

pub struct ApiErr(StatusCode, String);
impl IntoResponse for ApiErr {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}
impl From<anyhow::Error> for ApiErr {
    fn from(e: anyhow::Error) -> Self {
        ApiErr(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}
type R<T> = Result<T, ApiErr>;

fn not_found(what: &str) -> ApiErr {
    ApiErr(StatusCode::NOT_FOUND, format!("{} not found", what))
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") })) }))
        .route("/api/node-types", get(|| async { Json(catalog::catalog()) }))
        .route("/api/stats", get(stats))
        .route("/api/workflows", get(list_wf).post(create_wf))
        .route("/api/workflows/:id", get(get_wf).put(update_wf).delete(delete_wf))
        .route("/api/workflows/:id/run", post(run_saved))
        .route("/api/run", post(run_draft))
        .route("/api/executions", get(list_ex))
        .route("/api/executions/:id", get(get_ex))
        .route("/api/credentials", get(list_creds).post(create_cred))
        .route("/api/credentials/:id", axum::routing::put(update_cred).delete(delete_cred))
        .route("/api/ai", get(ai_status).put(ai_save).delete(ai_clear))
        .route("/api/ai/test", post(ai_test))
        .route("/api/ai/build", post(ai_build))
        .route("/api/import/n8n", post(import_n8n))
        .route("/api/chat", post(chat_draft))
        .route("/api/workflows/:id/chat", post(chat_saved))
        .route("/webhook/*path", any(webhook_live))
        .route("/webhook-test/*path", any(webhook_test))
        .fallback(static_ui)
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn stats(State(s): State<AppState>) -> R<Json<Value>> {
    Ok(Json(s.db.stats()?))
}

async fn list_wf(State(s): State<AppState>) -> R<Json<Vec<Workflow>>> {
    Ok(Json(s.db.list_workflows()?))
}

async fn create_wf(State(s): State<AppState>, Json(mut wf): Json<Workflow>) -> R<Json<Workflow>> {
    wf.id = String::new();
    validate(&wf)?;
    s.db.save_workflow(&mut wf)?;
    Ok(Json(wf))
}

async fn get_wf(State(s): State<AppState>, Path(id): Path<String>) -> R<Json<Workflow>> {
    s.db.get_workflow(&id)?.map(Json).ok_or_else(|| not_found("workflow"))
}

async fn update_wf(State(s): State<AppState>, Path(id): Path<String>, Json(mut wf): Json<Workflow>) -> R<Json<Workflow>> {
    let existing = s.db.get_workflow(&id)?.ok_or_else(|| not_found("workflow"))?;
    wf.id = id;
    wf.created_at = existing.created_at;
    validate(&wf)?;
    s.db.save_workflow(&mut wf)?;
    Ok(Json(wf))
}

async fn delete_wf(State(s): State<AppState>, Path(id): Path<String>) -> R<Json<Value>> {
    s.db.delete_workflow(&id)?;
    Ok(Json(json!({ "deleted": id })))
}

fn validate(wf: &Workflow) -> R<()> {
    if wf.name.trim().is_empty() {
        return Err(ApiErr(StatusCode::BAD_REQUEST, "name is required".into()));
    }
    let mut paths = std::collections::HashSet::new();
    for n in wf.nodes.iter().filter(|n| n.kind == "trigger.webhook") {
        let p = n.param_str("path").unwrap_or("").trim_matches('/').to_string();
        if p.is_empty() || !paths.insert(p) {
            return Err(ApiErr(StatusCode::BAD_REQUEST, "each webhook needs a unique, non-empty path".into()));
        }
    }
    Ok(())
}

/// Input for a manual run: explicit input, else the trigger's sample JSON, else one empty item.
fn manual_input(wf: &Workflow, start: Option<&str>, input: Option<Value>) -> Vec<Value> {
    let to_items = |v: Value| match v {
        Value::Array(a) => a,
        Value::Null => vec![json!({})],
        other => vec![other],
    };
    if let Some(v) = input {
        return to_items(v);
    }
    let node = match start {
        Some(id) => wf.nodes.iter().find(|n| n.id == id),
        None => wf.nodes.iter().find(|n| n.is_trigger()),
    };
    node.and_then(|n| n.param_str("sample"))
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .map(to_items)
        .unwrap_or_else(|| vec![json!({})])
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunReq {
    workflow: Workflow,
    start_node_id: Option<String>,
    input: Option<Value>,
}

async fn run_draft(State(s): State<AppState>, Json(req): Json<RunReq>) -> R<Json<Execution>> {
    let input = manual_input(&req.workflow, req.start_node_id.as_deref(), req.input);
    let ex = engine::execute(&req.workflow, req.start_node_id.as_deref(), input, "manual", s.deps()).await;
    if !req.workflow.id.is_empty() {
        s.db.insert_execution(&ex)?;
    }
    Ok(Json(ex))
}

async fn run_saved(State(s): State<AppState>, Path(id): Path<String>, body: Option<Json<Value>>) -> R<Json<Execution>> {
    let wf = s.db.get_workflow(&id)?.ok_or_else(|| not_found("workflow"))?;
    let input = manual_input(&wf, None, body.map(|b| b.0));
    let ex = engine::execute(&wf, None, input, "api", s.deps()).await;
    s.db.insert_execution(&ex)?;
    Ok(Json(ex))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExQuery {
    workflow_id: Option<String>,
    limit: Option<i64>,
}

async fn list_ex(State(s): State<AppState>, Query(q): Query<ExQuery>) -> R<Json<Vec<Value>>> {
    Ok(Json(s.db.list_executions(q.workflow_id.as_deref(), q.limit.unwrap_or(50).min(500))?))
}

async fn get_ex(State(s): State<AppState>, Path(id): Path<String>) -> R<Json<Execution>> {
    s.db.get_execution(&id)?.map(Json).ok_or_else(|| not_found("execution"))
}

async fn webhook_live(st: State<AppState>, m: Method, p: Path<String>, q: Query<HashMap<String, String>>, h: HeaderMap, b: Bytes) -> R<Response> {
    webhook(st, m, p, q, h, b, true).await
}
async fn webhook_test(st: State<AppState>, m: Method, p: Path<String>, q: Query<HashMap<String, String>>, h: HeaderMap, b: Bytes) -> R<Response> {
    webhook(st, m, p, q, h, b, false).await
}

async fn webhook(
    State(s): State<AppState>,
    method: Method,
    Path(path): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
    live: bool,
) -> R<Response> {
    let path = path.trim_matches('/').to_string();
    let found = s.db.list_workflows()?.into_iter().find_map(|wf| {
        if live && !wf.active {
            return None;
        }
        let node = wf.nodes.iter().find(|n| {
            n.kind == "trigger.webhook"
                && n.param_str("path").unwrap_or("").trim_matches('/') == path
                && matches!(n.param_str("method").unwrap_or("ANY"), m if m == "ANY" || m.eq_ignore_ascii_case(method.as_str()))
        })?;
        let id = node.id.clone();
        Some((wf, id))
    });
    let Some((wf, start)) = found else {
        let hint = if live { " (is the workflow active?)" } else { "" };
        return Err(ApiErr(StatusCode::NOT_FOUND, format!("no webhook for {} /{}{}", method, path, hint)));
    };
    let text = String::from_utf8_lossy(&body).to_string();
    let body_json = if text.is_empty() { Value::Null } else { serde_json::from_str(&text).unwrap_or(Value::String(text)) };
    let hdrs: serde_json::Map<String, Value> = headers
        .iter()
        .filter(|(k, _)| k.as_str() != "authorization" && k.as_str() != "cookie")
        .filter_map(|(k, v)| v.to_str().ok().map(|v| (k.to_string(), json!(v))))
        .collect();
    let item = json!({ "body": body_json, "query": query, "headers": hdrs, "method": method.as_str() });
    let ex = engine::execute(&wf, Some(&start), vec![item], if live { "webhook" } else { "webhook-test" }, s.deps()).await;
    s.db.insert_execution(&ex)?;
    if let Some(r) = &ex.response {
        let code = r["status"].as_u64().and_then(|c| StatusCode::from_u16(c as u16).ok()).unwrap_or(StatusCode::OK);
        return Ok((code, Json(r["body"].clone())).into_response());
    }
    let code = if ex.status == "error" { StatusCode::INTERNAL_SERVER_ERROR } else { StatusCode::OK };
    Ok((code, Json(json!({ "executionId": ex.id, "status": ex.status, "error": ex.error }))).into_response())
}

async fn static_ui(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let file = if path.is_empty() { None } else { UI.get_file(path) };
    let file = file.or_else(|| UI.get_file("index.html"));
    match file {
        Some(f) => {
            let mime = match f.path().extension().and_then(|e| e.to_str()).unwrap_or("") {
                "html" => "text/html; charset=utf-8",
                "js" => "application/javascript",
                "css" => "text/css",
                "svg" => "image/svg+xml",
                "png" => "image/png",
                "woff2" => "font/woff2",
                "json" => "application/json",
                _ => "application/octet-stream",
            };
            ([(header::CONTENT_TYPE, mime)], f.contents()).into_response()
        }
        None => (StatusCode::NOT_FOUND, "UI not built").into_response(),
    }
}

// ---------- credentials
#[derive(Deserialize)]
struct CredReq {
    name: String,
    #[serde(rename = "type", default)]
    ctype: String,
    #[serde(default)]
    data: Value,
}

async fn ai_status(State(s): State<AppState>) -> R<Json<Value>> {
    Ok(Json(crate::ai::status(&s.db, &s.vault)?))
}

async fn ai_save(State(s): State<AppState>, Json(r): Json<crate::ai::AiSettings>) -> R<Json<Value>> {
    crate::ai::save(&s.db, &s.vault, r).map_err(|e| ApiErr(StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(Json(crate::ai::status(&s.db, &s.vault)?))
}

async fn ai_clear(State(s): State<AppState>) -> R<Json<Value>> {
    crate::ai::clear(&s.db)?;
    Ok(Json(crate::ai::status(&s.db, &s.vault)?))
}

/// Test a connection before saving. A blank key reuses the saved key for the same provider.
async fn ai_test(State(s): State<AppState>, Json(mut r): Json<crate::ai::AiSettings>) -> R<Json<Value>> {
    if r.api_key.trim().is_empty() {
        if let Some(old) = crate::ai::load(&s.db, &s.vault)? {
            if old.provider == r.provider { r.api_key = old.api_key; }
        }
    }
    if crate::ai::needs_key(&r.provider) && r.api_key.trim().is_empty() {
        return Ok(Json(json!({ "ok": false, "message": "Enter an API key first." })));
    }
    Ok(Json(match crate::ai::test(&s.http, &r).await {
        Ok(models) => json!({ "ok": true, "models": models, "message": format!("Connected. {} model(s) available.", models.len()) }),
        Err(e) => json!({ "ok": false, "message": e.to_string() }),
    }))
}

#[derive(Deserialize)]
struct BuildReq {
    #[serde(default)]
    prompt: String,
    workflow: Option<Value>,
    error: Option<String>,
}

/// Propose a workflow (new, edited or fixed). Nothing is saved: the editor shows it as a preview.
async fn ai_build(State(s): State<AppState>, Json(r): Json<BuildReq>) -> R<Json<Value>> {
    if r.prompt.trim().is_empty() && r.error.is_none() {
        return Err(ApiErr(StatusCode::BAD_REQUEST, "Describe what the workflow should do.".into()));
    }
    let b = crate::builder::build(&s.http, &s.db, &s.vault, &r.prompt, r.workflow.as_ref(), r.error.as_deref())
        .await
        .map_err(|e| ApiErr(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
    Ok(Json(json!({ "workflow": b.workflow, "summary": b.summary, "warnings": b.warnings })))
}

async fn import_n8n(Json(src): Json<Value>) -> R<Json<Value>> {
    let (wf, warnings) = crate::n8n::import(&src).map_err(|e| ApiErr(StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(Json(json!({ "workflow": wf, "warnings": warnings })))
}

async fn list_creds(State(s): State<AppState>) -> R<Json<Vec<Value>>> {
    Ok(Json(s.db.list_credentials()?))
}

async fn create_cred(State(s): State<AppState>, Json(r): Json<CredReq>) -> R<Json<Value>> {
    if r.name.trim().is_empty() || r.ctype.is_empty() {
        return Err(ApiErr(StatusCode::BAD_REQUEST, "name and type are required".into()));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let enc = s.vault.encrypt(&r.data)?;
    s.db.save_credential(&id, r.name.trim(), &r.ctype, &enc)?;
    Ok(Json(json!({ "id": id, "name": r.name.trim(), "type": r.ctype })))
}

/// Blank fields keep their stored value, so secrets never need to be sent back to the browser.
async fn update_cred(State(s): State<AppState>, Path(id): Path<String>, Json(r): Json<CredReq>) -> R<Json<Value>> {
    let (_, ctype, enc) = s.db.get_credential(&id)?.ok_or_else(|| not_found("credential"))?;
    let mut data = s.vault.decrypt(&enc)?;
    if let (Some(old), Some(new)) = (data.as_object_mut(), r.data.as_object()) {
        for (k, v) in new {
            if !(v.is_null() || v.as_str() == Some("")) {
                old.insert(k.clone(), v.clone());
            }
        }
    }
    s.db.save_credential(&id, r.name.trim(), &ctype, &s.vault.encrypt(&data)?)?;
    Ok(Json(json!({ "id": id, "name": r.name.trim(), "type": ctype })))
}

async fn delete_cred(State(s): State<AppState>, Path(id): Path<String>) -> R<Json<Value>> {
    s.db.delete_credential(&id)?;
    Ok(Json(json!({ "deleted": id })))
}

// ---------- chat
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChatReq {
    workflow: Option<Workflow>,
    message: String,
    session_id: Option<String>,
}

async fn chat_draft(State(s): State<AppState>, Json(r): Json<ChatReq>) -> R<Json<Value>> {
    let wf = r.workflow.clone().ok_or_else(|| ApiErr(StatusCode::BAD_REQUEST, "workflow is required".into()))?;
    chat(&s, wf, r, "chat-test").await
}

async fn chat_saved(State(s): State<AppState>, Path(id): Path<String>, Json(r): Json<ChatReq>) -> R<Json<Value>> {
    let wf = s.db.get_workflow(&id)?.ok_or_else(|| not_found("workflow"))?;
    chat(&s, wf, r, "chat").await
}

async fn chat(s: &AppState, wf: Workflow, r: ChatReq, mode: &str) -> R<Json<Value>> {
    let start = wf.nodes.iter().find(|n| n.kind == "trigger.chat")
        .ok_or_else(|| ApiErr(StatusCode::BAD_REQUEST, "add a Chat trigger to this workflow first".into()))?
        .id.clone();
    let session = r.session_id.unwrap_or_else(|| "default".into());
    let item = json!({ "chatInput": r.message, "sessionId": session });
    let ex = engine::execute(&wf, Some(&start), vec![item], mode, s.deps()).await;
    if !wf.id.is_empty() {
        s.db.insert_execution(&ex)?;
    }
    // Reply = webhook-style response if present, else the last step's `output`/`text`.
    let reply = ex.response.as_ref().map(|r| match &r["body"] {
        Value::String(t) => t.clone(),
        v => v.get("output").and_then(|o| o.as_str()).map(|x| x.to_string()).unwrap_or_else(|| v.to_string()),
    }).or_else(|| ex.node_runs.iter().rev().find(|n| n.status == "success").and_then(|n| {
        let first = n.output.as_array().and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
        first.get("output").or_else(|| first.get("text")).and_then(|v| v.as_str()).map(|x| x.to_string())
    })).unwrap_or_default();
    Ok(Json(json!({ "reply": reply, "execution": ex })))
}
