//! Example workflows created on first start.

use crate::model::Workflow;
use serde_json::json;

pub fn examples() -> Vec<Workflow> {
    let order = json!({
      "name": "Order triage (offline demo)",
      "active": false,
      "nodes": [
        { "id": "t1", "kind": "trigger.manual", "name": "Start", "position": { "x": 260, "y": 40 },
          "params": { "sample": "{\n  \"orders\": [\n    { \"customer\": \"Ada\", \"price\": 40, \"qty\": 4 },\n    { \"customer\": \"Linus\", \"price\": 12, \"qty\": 2 },\n    { \"customer\": \"Grace\", \"price\": 99, \"qty\": 3 }\n  ]\n}" } },
        { "id": "s1", "kind": "data.split", "name": "One item per order", "position": { "x": 260, "y": 170 },
          "params": { "expression": "json.orders" } },
        { "id": "c1", "kind": "code.script", "name": "Compute total", "position": { "x": 260, "y": 300 },
          "params": { "code": "items.map(|it| {\n  it.total = it.price * it.qty;\n  it\n})" } },
        { "id": "i1", "kind": "logic.if", "name": "Big order?", "position": { "x": 260, "y": 430 },
          "params": { "condition": "json.total >= 100" } },
        { "id": "v1", "kind": "data.set", "name": "Mark VIP", "position": { "x": 60, "y": 580 },
          "params": { "fields": [ { "name": "tier", "value": "vip" }, { "name": "message", "value": "Thanks {{ json.customer }}, your ${{ json.total }} order ships first." } ], "keepExisting": true } },
        { "id": "n1", "kind": "data.set", "name": "Mark standard", "position": { "x": 470, "y": 580 },
          "params": { "fields": [ { "name": "tier", "value": "standard" } ], "keepExisting": true } }
      ],
      "edges": [
        { "id": "e1", "source": "t1", "sourceHandle": "main", "target": "s1" },
        { "id": "e2", "source": "s1", "sourceHandle": "main", "target": "c1" },
        { "id": "e3", "source": "c1", "sourceHandle": "main", "target": "i1" },
        { "id": "e4", "source": "i1", "sourceHandle": "true", "target": "v1" },
        { "id": "e5", "source": "i1", "sourceHandle": "false", "target": "n1" }
      ]
    });

    let leads = json!({
      "name": "AI lead triage",
      "active": false,
      "nodes": [
        { "id": "w1", "kind": "trigger.webhook", "name": "New lead", "position": { "x": 260, "y": 40 },
          "params": { "path": "new-lead", "method": "POST" } },
        { "id": "a1", "kind": "ai.llm", "name": "Score lead", "position": { "x": 260, "y": 170 },
          "params": { "provider": "openai", "model": "gpt-4o-mini", "jsonMode": true, "mergeInput": true,
            "system": "You qualify B2B sales leads. Return JSON: {\"score\": 0-100, \"reason\": string, \"reply\": string}.",
            "prompt": "Lead: {{ to_json(json.body) }}", "temperature": 0.1, "retries": 2 } },
        { "id": "i1", "kind": "logic.if", "name": "Hot lead?", "position": { "x": 260, "y": 320 },
          "params": { "condition": "json.ai.data.score >= 70" } },
        { "id": "h1", "kind": "http.request", "name": "Alert sales channel", "position": { "x": 40, "y": 470 },
          "params": { "method": "POST", "url": "{{ env.FERRO_SLACK_WEBHOOK }}",
            "body": "{ \"text\": \"🔥 {{ json.body.name }} scored {{ json.ai.data.score }}: {{ json.ai.data.reason }}\" }" } },
        { "id": "r1", "kind": "flow.respond", "name": "Reply to form", "position": { "x": 470, "y": 470 },
          "params": { "status": 200, "body": "{ \"message\": \"{{ json.ai.data.reply }}\" }" } }
      ],
      "edges": [
        { "id": "e1", "source": "w1", "sourceHandle": "main", "target": "a1" },
        { "id": "e2", "source": "a1", "sourceHandle": "main", "target": "i1" },
        { "id": "e3", "source": "i1", "sourceHandle": "true", "target": "h1" },
        { "id": "e4", "source": "i1", "sourceHandle": "true", "target": "r1" },
        { "id": "e5", "source": "i1", "sourceHandle": "false", "target": "r1" }
      ]
    });

    vec![order, leads]
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}
