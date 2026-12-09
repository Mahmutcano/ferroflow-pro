//! Community edition. Ferroflow Pro adds building and fixing workflows from a prompt and
//! importing n8n workflows; those features are not part of this AGPL-licensed edition.

use crate::api::AppState;
use axum::Router;

pub const EDITION: &str = "community";

/// The audit log is a Pro feature; the community edition does not record events.
pub fn audit(_db: &crate::db::Db, _user: Option<&crate::auth::User>, _action: &str, _target: Option<&str>, _detail: Option<&str>, _ip: Option<&str>) {}

pub fn routes() -> Router<AppState> {
    Router::new()
}
