#![recursion_limit = "512"]
mod ai;
mod api;
mod auth;
mod marketplace;
mod pro;
mod apps;
mod vault;
mod catalog;
mod db;
mod engine;
mod expr;
mod model;
mod nodes;
mod templates;

use chrono::{DateTime, Utc};
use std::{collections::HashMap, str::FromStr, sync::Arc, time::Duration};

fn load_dotenv() {
    if let Ok(text) = std::fs::read_to_string(".env") {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                if std::env::var(k).is_err() {
                    // SAFETY: called once at startup before any other thread is spawned.
                    unsafe { std::env::set_var(k, v.trim().trim_matches('"')) };
                }
            }
        }
    }
}

/// Accept the familiar 5-field cron and convert it to the 6-field (seconds first) form.
fn parse_cron(expr: &str) -> Option<cron::Schedule> {
    let fields = expr.split_whitespace().count();
    let full = if fields == 5 { format!("0 {}", expr.trim()) } else { expr.trim().to_string() };
    cron::Schedule::from_str(&full).ok()
}

async fn scheduler(state: api::AppState) {
    let mut last: HashMap<String, DateTime<Utc>> = HashMap::new();
    let mut tick = tokio::time::interval(Duration::from_secs(10));
    loop {
        tick.tick().await;
        let now = Utc::now();
        let Ok(workflows) = state.db.list_workflows() else { continue };
        for wf in workflows.into_iter().filter(|w| w.active) {
            for node in wf.nodes.iter().filter(|n| n.kind == "trigger.schedule") {
                let key = format!("{}:{}", wf.id, node.id);
                let since = *last.get(&key).unwrap_or(&(now - chrono::Duration::seconds(10)));
                last.insert(key, now);
                let Some(sched) = parse_cron(node.param_str("cron").unwrap_or("")) else { continue };
                if sched.after(&since).next().map(|t| t <= now).unwrap_or(false) {
                    let (st, wf, start) = (state.clone(), wf.clone(), node.id.clone());
                    tokio::spawn(async move {
                        let item = serde_json::json!({ "firedAt": Utc::now().to_rfc3339() });
                        let ex = engine::execute(&wf, Some(&start), vec![item], "schedule", st.deps()).await;
                        if let Err(e) = st.db.insert_execution(&ex) {
                            tracing::error!("saving execution: {}", e);
                        }
                    });
                }
            }
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    load_dotenv();
    tracing_subscriber::fmt().with_target(false).init();

    let db_path = std::env::var("FERRO_DB").unwrap_or_else(|_| "ferroflow.db".into());
    let db = Arc::new(db::Db::open(&db_path)?);
    if db.list_workflows()?.is_empty() {
        for mut wf in templates::examples() {
            db.save_workflow(&mut wf)?;
        }
    }
    let http = reqwest::Client::builder().user_agent("Ferroflow/0.1").build()?;
    let vault = Arc::new(vault::Vault::load(&db_path)?);
    let state = api::AppState { db, http, vault };
    tokio::spawn(scheduler(state.clone()));

    let port = std::env::var("PORT").unwrap_or_else(|_| "7878".into());
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("Ferroflow running on http://localhost:{}", port);
    axum::serve(listener, api::router(state).into_make_service_with_connect_info::<std::net::SocketAddr>()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cron_five_fields() {
        assert!(parse_cron("0 9 * * Mon-Fri").is_some());
        assert!(parse_cron("*/5 * * * *").is_some());
        assert!(parse_cron("not a cron").is_none());
    }
}
