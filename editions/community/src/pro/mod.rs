//! Community edition. Ferroflow Pro adds building and fixing workflows from a prompt and
//! importing n8n workflows; those features are not part of this AGPL-licensed edition.

use crate::api::AppState;
use axum::Router;

pub const EDITION: &str = "community";

pub fn routes() -> Router<AppState> {
    Router::new()
}
