//! Ferroflow Pro: build and fix workflows from a prompt, import n8n workflows.
//! Proprietary — not part of the AGPL community edition (which ships a stub of this module).

pub mod builder;
pub mod n8n;

use crate::api::{ApiErr, AppState, R};
use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

pub const EDITION: &str = "pro";

/// Record a security-relevant event (Pro: audit log). Failures to write are logged, never fatal.
pub fn audit(db: &crate::db::Db, user: Option<&crate::auth::User>, action: &str, target: Option<&str>, detail: Option<&str>, ip: Option<&str>) {
    if let Err(e) = db.audit_insert(user.map(|u| u.id.as_str()), user.map(|u| u.email.as_str()), action, target, detail, ip) {
        tracing::error!("audit write failed: {e}");
    }
}

#[derive(Deserialize)]
struct AuditQuery { limit: Option<i64>, before: Option<i64> }

async fn audit_list(State(s): State<AppState>, axum::extract::Query(q): axum::extract::Query<AuditQuery>) -> R<Json<Vec<Value>>> {
    Ok(Json(s.db.audit_list(q.limit.unwrap_or(100).clamp(1, 500), q.before)?))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/audit", axum::routing::get(audit_list))
        .route("/api/ai/build", post(ai_build))
        .route("/api/import/n8n", post(import_n8n))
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
    let b = builder::build(&s.http, &s.db, &s.vault, &r.prompt, r.workflow.as_ref(), r.error.as_deref())
        .await
        .map_err(|e| ApiErr(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
    Ok(Json(json!({ "workflow": b.workflow, "summary": b.summary, "warnings": b.warnings })))
}

async fn import_n8n(Json(src): Json<Value>) -> R<Json<Value>> {
    let (wf, warnings) = n8n::import(&src).map_err(|e| ApiErr(StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(Json(json!({ "workflow": wf, "warnings": warnings })))
}

