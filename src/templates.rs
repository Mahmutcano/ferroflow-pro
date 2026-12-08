//! Example workflows created on first start.

use crate::model::Workflow;
use serde_json::json;

pub fn examples() -> Vec<Workflow> {
    let order = json!({
      "name": "Order triage (offline demo)",
      "active": false,
      "nodes": [
        { "id": "t1", "kind": "trigger.manual", "name": "Start", "position": { "x": 0, "y": 100 },
          "params": { "sample": "{\n  \"orders\": [\n    { \"customer\": \"Ada\", \"price\": 40, \"qty\": 4 },\n    { \"customer\": \"Linus\", \"price\": 12, \"qty\": 2 },\n    { \"customer\": \"Grace\", \"price\": 99, \"qty\": 3 }\n  ]\n}" } },
        { "id": "s1", "kind": "data.split", "name": "One item per order", "position": { "x": 220, "y": 100 },
          "params": { "expression": "json.orders" } },
        { "id": "c1", "kind": "code.script", "name": "Compute total", "position": { "x": 440, "y": 100 },
          "params": { "code": "items.map(|it| {\n  it.total = it.price * it.qty;\n  it\n})" } },
        { "id": "i1", "kind": "logic.if", "name": "Big order?", "position": { "x": 660, "y": 100 },
          "params": { "condition": "json.total >= 100" } },
        { "id": "v1", "kind": "data.set", "name": "Mark VIP", "position": { "x": 900, "y": 0 },
          "params": { "fields": [ { "name": "tier", "value": "vip" }, { "name": "message", "value": "Thanks {{ $json.customer }}, your ${{ $json.total }} order ships first." } ], "keepExisting": true } },
        { "id": "n1", "kind": "data.set", "name": "Mark standard", "position": { "x": 900, "y": 200 },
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
        { "id": "w1", "kind": "trigger.webhook", "name": "New lead", "position": { "x": 0, "y": 100 },
          "params": { "path": "new-lead", "method": "POST" } },
        { "id": "a1", "kind": "ai.llm", "name": "Score lead", "position": { "x": 220, "y": 100 },
          "params": { "provider": "openai", "model": "gpt-4o-mini", "jsonMode": true, "mergeInput": true,
            "system": "You qualify B2B sales leads. Return JSON: {\"score\": 0-100, \"reason\": string, \"reply\": string}.",
            "prompt": "Lead: {{ to_json(json.body) }}", "temperature": 0.1, "retries": 2 } },
        { "id": "i1", "kind": "logic.if", "name": "Hot lead?", "position": { "x": 440, "y": 100 },
          "params": { "condition": "json.ai.data.score >= 70" } },
        { "id": "h1", "kind": "http.request", "name": "Alert sales channel", "position": { "x": 680, "y": 0 },
          "params": { "method": "POST", "url": "{{ env.FERRO_SLACK_WEBHOOK }}",
            "body": "{ \"text\": \"🔥 {{ $json.body.name }} scored {{ $json.ai.data.score }}: {{ $json.ai.data.reason }}\" }" } },
        { "id": "r1", "kind": "flow.respond", "name": "Reply to form", "position": { "x": 900, "y": 200 },
          "params": { "status": 200, "body": "{ \"message\": \"{{ $json.ai.data.reply }}\" }" } }
      ],
      "edges": [
        { "id": "e1", "source": "w1", "sourceHandle": "main", "target": "a1" },
        { "id": "e2", "source": "a1", "sourceHandle": "main", "target": "i1" },
        { "id": "e3", "source": "i1", "sourceHandle": "true", "target": "h1" },
        { "id": "e4", "source": "i1", "sourceHandle": "true", "target": "r1" },
        { "id": "e5", "source": "i1", "sourceHandle": "false", "target": "r1" }
      ]
    });

    let agent = json!({
      "name": "AI support agent (chat + tools)",
      "active": false,
      "nodes": [
        { "id": "c1", "kind": "trigger.chat", "name": "When chat message received", "position": { "x": 0, "y": 100 }, "params": {} },
        { "id": "a1", "kind": "ai.agent", "name": "Support agent", "position": { "x": 240, "y": 100 },
          "params": { "provider": "openai", "model": "gpt-4o-mini",
                      "system": "You are the support assistant of an online shop. Use the tools to look up orders. Be brief and friendly.",
                      "prompt": "{{ $json.chatInput }}", "memory": true, "sessionKey": "{{ $json.sessionId }}", "memoryWindow": 10, "maxIterations": 6, "temperature": 0.3 } },
        { "id": "t1", "kind": "code.script", "name": "Look up order", "position": { "x": 200, "y": 340 },
          "params": { "toolDescription": "Look up an order by its id (e.g. A-1001). Returns status and ETA.", "toolInputs": "query",
                      "code": "// Demo data — replace with an HTTP Request or Postgres step\nlet db = #{ \"A-1001\": #{ status: \"shipped\", eta: \"2 days\" }, \"A-1002\": #{ status: \"preparing\", eta: \"4 days\" } };\nitems.map(|it| {\n  let o = db.get(it.query);\n  if o == () { #{ found: false, id: it.query } } else { o.found = true; o.id = it.query; o }\n})" } },
        { "id": "t2", "kind": "http.request", "name": "Get weather", "position": { "x": 360, "y": 340 },
          "params": { "toolDescription": "Current weather for a city, for delivery questions.", "toolInputs": "query",
                      "method": "GET", "url": "https://wttr.in/{{ $json.query }}?format=j1", "headers": {}, "query": {}, "timeoutSec": 20, "failOnError": true } }
      ],
      "edges": [
        { "id": "e1", "source": "c1", "sourceHandle": "main", "target": "a1" },
        { "id": "e2", "source": "a1", "sourceHandle": "tool", "target": "t1" },
        { "id": "e3", "source": "a1", "sourceHandle": "tool", "target": "t2" }
      ]
    });

    vec![agent, order, leads]
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}
