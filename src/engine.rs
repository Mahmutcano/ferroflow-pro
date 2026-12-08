//! Workflow executor: walks the graph from the trigger, passing item lists along edges.

use crate::db::Db;
use crate::expr;
use crate::model::{Execution, NodeRun, Workflow};
use crate::nodes::{self, RunCtx};
use crate::vault::Vault;
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Deps {
    pub http: reqwest::Client,
    pub db: Option<Arc<Db>>,
    pub vault: Option<Arc<Vault>>,
}

const MAX_STEPS: usize = 2_000;
const PREVIEW_ITEMS: usize = 50;

pub fn env_snapshot() -> Value {
    let m: Map<String, Value> = std::env::vars()
        .filter(|(k, _)| k.starts_with("FERRO_"))
        .map(|(k, v)| (k, Value::String(v)))
        .collect();
    Value::Object(m)
}

fn preview(items: &[Value]) -> Value {
    Value::Array(items.iter().take(PREVIEW_ITEMS).cloned().collect())
}

pub async fn execute(
    wf: &Workflow,
    start_node: Option<&str>,
    input: Vec<Value>,
    mode: &str,
    deps: Deps,
) -> Execution {
    let started = Instant::now();
    let started_at = chrono::Utc::now().to_rfc3339();
    let mut rc = RunCtx {
        engine: expr::make_engine(),
        http: deps.http,
        nodes: Map::new(),
        env: env_snapshot(),
        response: None,
        wf: Arc::new(wf.clone()),
        db: deps.db,
        vault: deps.vault,
    };
    let mut runs: Vec<NodeRun> = vec![];
    let mut error: Option<String> = None;

    let start = match start_node {
        Some(id) => wf.nodes.iter().find(|n| n.id == id),
        None => wf
            .nodes
            .iter()
            .find(|n| n.is_trigger())
            .or_else(|| wf.nodes.iter().find(|n| !wf.edges.iter().any(|e| e.target == n.id))),
    };

    let mut queue: VecDeque<(String, Vec<Value>)> = VecDeque::new();
    match start {
        Some(n) => queue.push_back((n.id.clone(), input)),
        None => error = Some("workflow has no start node".into()),
    }

    let mut steps = 0;
    while let Some((node_id, items)) = queue.pop_front() {
        steps += 1;
        if steps > MAX_STEPS {
            error = Some(format!("stopped after {} steps (possible loop)", MAX_STEPS));
            break;
        }
        let Some(node) = wf.nodes.iter().find(|n| n.id == node_id) else { continue };
        let node_started = Instant::now();
        let node_started_at = chrono::Utc::now().to_rfc3339();
        let input_count = items.len();

        let retries = node.params.get("retries").and_then(|v| v.as_u64()).unwrap_or(0).min(5) as u32;
        let retry_wait = node.params.get("retryDelayMs").and_then(|v| v.as_u64()).unwrap_or(1000).min(30_000);

        let mut attempts = 0;
        let result = if node.disabled {
            Ok(vec![("main".to_string(), items.clone())])
        } else {
            loop {
                attempts += 1;
                match nodes::run(node, items.clone(), &mut rc).await {
                    Ok(o) => break Ok(o),
                    Err(e) if attempts <= retries => {
                        tracing::warn!("{} failed (attempt {}): {}", node.name, attempts, e);
                        tokio::time::sleep(Duration::from_millis(retry_wait)).await;
                    }
                    Err(e) => break Err(e),
                }
            }
        };

        match result {
            Ok(outputs) => {
                let all: Vec<Value> = outputs.iter().flat_map(|(_, v)| v.clone()).collect();
                let out_preview = if outputs.len() > 1 {
                    Value::Object(outputs.iter().map(|(h, v)| (h.clone(), preview(v))).collect())
                } else {
                    preview(&all)
                };
                rc.nodes.insert(
                    node.name.clone(),
                    json!({ "json": all.first().cloned().unwrap_or(json!({})), "items": all }),
                );
                runs.push(NodeRun {
                    node_id: node.id.clone(),
                    name: node.name.clone(),
                    kind: node.kind.clone(),
                    status: "success".into(),
                    started_at: node_started_at,
                    duration_ms: node_started.elapsed().as_millis(),
                    input_count,
                    output_count: all.len(),
                    attempts,
                    output: out_preview,
                    error: None,
                });
                for (handle, out_items) in outputs {
                    if out_items.is_empty() {
                        continue;
                    }
                    for e in wf.edges.iter().filter(|e| e.source == node.id && e.source_handle == handle) {
                        queue.push_back((e.target.clone(), out_items.clone()));
                    }
                }
            }
            Err(e) => {
                let msg = e.to_string();
                let error_edges: Vec<_> = wf
                    .edges
                    .iter()
                    .filter(|x| x.source == node.id && x.source_handle == "error")
                    .collect();
                let cont = node.params.get("continueOnFail").and_then(|v| v.as_bool()).unwrap_or(false);
                runs.push(NodeRun {
                    node_id: node.id.clone(),
                    name: node.name.clone(),
                    kind: node.kind.clone(),
                    status: "error".into(),
                    started_at: node_started_at,
                    duration_ms: node_started.elapsed().as_millis(),
                    input_count,
                    output_count: 0,
                    attempts,
                    output: Value::Null,
                    error: Some(msg.clone()),
                });
                if !error_edges.is_empty() || cont {
                    let err_item = json!({ "error": msg, "node": node.name, "input": items.first().cloned().unwrap_or(Value::Null) });
                    for e in &error_edges {
                        queue.push_back((e.target.clone(), vec![err_item.clone()]));
                    }
                    if cont && error_edges.is_empty() {
                        for e in wf.edges.iter().filter(|x| x.source == node.id && x.source_handle == "main") {
                            queue.push_back((e.target.clone(), items.clone()));
                        }
                    }
                } else {
                    error = Some(format!("{}: {}", node.name, msg));
                    break;
                }
            }
        }
    }

    Execution {
        id: uuid::Uuid::new_v4().to_string(),
        workflow_id: wf.id.clone(),
        workflow_name: wf.name.clone(),
        status: if error.is_some() { "error".into() } else { "success".into() },
        mode: mode.into(),
        started_at,
        finished_at: chrono::Utc::now().to_rfc3339(),
        duration_ms: started.elapsed().as_millis(),
        node_runs: runs,
        error,
        response: rc.response,
    }
}
