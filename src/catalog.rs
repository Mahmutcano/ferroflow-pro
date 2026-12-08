//! Node catalog: drives the editor's palette and parameter forms.

use serde_json::{json, Value};

pub fn catalog() -> Value {
    let common = json!([
        { "key": "retries", "label": "Retries on failure", "type": "number", "default": 0, "help": "0–5 extra attempts" },
        { "key": "retryDelayMs", "label": "Wait between retries (ms)", "type": "number", "default": 1000 },
        { "key": "continueOnFail", "label": "Continue on failure", "type": "bool", "default": false,
          "help": "Pass items on even if this step fails. Or connect the red error port." }
    ]);
    json!({
      "common": common,
      "nodes": [
        { "kind": "trigger.manual", "label": "Manual trigger", "category": "Triggers", "color": "#6366F1", "icon": "play",
          "description": "Start the workflow from the editor or the API.", "inputs": 0, "outputs": ["main"],
          "fields": [ { "key": "sample", "label": "Test input (JSON)", "type": "code", "default": "{\n  \"name\": \"Ada\"\n}" } ] },
        { "kind": "trigger.webhook", "label": "Webhook", "category": "Triggers", "color": "#6366F1", "icon": "webhook",
          "description": "Start when an HTTP request hits /webhook/<path>.", "inputs": 0, "outputs": ["main"],
          "fields": [
            { "key": "path", "label": "Path", "type": "text", "default": "my-hook", "placeholder": "new-lead" },
            { "key": "method", "label": "Method", "type": "select", "options": ["ANY","POST","GET","PUT"], "default": "POST" } ] },
        { "kind": "trigger.schedule", "label": "Schedule", "category": "Triggers", "color": "#6366F1", "icon": "clock",
          "description": "Run on a cron schedule (UTC).", "inputs": 0, "outputs": ["main"],
          "fields": [ { "key": "cron", "label": "Cron expression", "type": "text", "default": "0 9 * * Mon-Fri",
                        "help": "5 fields: minute hour day month weekday — e.g. 0 9 * * Mon-Fri = weekdays 09:00 UTC" } ] },

        { "kind": "ai.llm", "label": "AI model", "category": "AI", "color": "#0EA5E9", "icon": "sparkles",
          "description": "Ask an LLM. Works with OpenAI, Anthropic, and any OpenAI-compatible server (Ollama, Groq, OpenRouter).",
          "inputs": 1, "outputs": ["main"],
          "fields": [
            { "key": "provider", "label": "Provider", "type": "select", "options": ["openai","anthropic","openai_compatible"], "default": "openai" },
            { "key": "model", "label": "Model", "type": "text", "default": "gpt-4o-mini", "placeholder": "gpt-4o-mini / claude-haiku-5-5 / llama3.1" },
            { "key": "baseUrl", "label": "Base URL", "type": "text", "placeholder": "http://localhost:11434/v1 (Ollama)", "help": "Leave empty for the provider default." },
            { "key": "apiKeyEnv", "label": "API key env variable", "type": "text", "placeholder": "OPENAI_API_KEY",
              "help": "Keys are read from the server environment and are never stored in workflows." },
            { "key": "system", "label": "System prompt", "type": "textarea", "default": "You are a helpful assistant." },
            { "key": "prompt", "label": "Prompt", "type": "textarea", "default": "Summarize: {{ json.text }}" },
            { "key": "jsonMode", "label": "Return structured JSON", "type": "bool", "default": false, "help": "Parsed result goes to `data`." },
            { "key": "mergeInput", "label": "Keep input fields (result under `ai`)", "type": "bool", "default": false },
            { "key": "temperature", "label": "Temperature", "type": "number", "default": 0.2 },
            { "key": "maxTokens", "label": "Max tokens", "type": "number", "default": 1024 } ] },

        { "kind": "http.request", "label": "HTTP request", "category": "Actions", "color": "#10B981", "icon": "globe",
          "description": "Call any API. Connects to thousands of services without a plugin.", "inputs": 1, "outputs": ["main"],
          "fields": [
            { "key": "method", "label": "Method", "type": "select", "options": ["GET","POST","PUT","PATCH","DELETE"], "default": "GET" },
            { "key": "url", "label": "URL", "type": "text", "default": "https://httpbin.org/get" },
            { "key": "headers", "label": "Headers", "type": "kv", "default": {} },
            { "key": "query", "label": "Query parameters", "type": "kv", "default": {} },
            { "key": "body", "label": "Body (JSON or text)", "type": "code", "default": "" },
            { "key": "timeoutSec", "label": "Timeout (s)", "type": "number", "default": 30 },
            { "key": "failOnError", "label": "Fail on HTTP 4xx/5xx", "type": "bool", "default": true } ] },

        { "kind": "data.set", "label": "Edit fields", "category": "Data", "color": "#F59E0B", "icon": "pencil",
          "description": "Add or change fields. Dotted names create nested objects.", "inputs": 1, "outputs": ["main"],
          "fields": [
            { "key": "fields", "label": "Fields", "type": "fields", "default": [ { "name": "greeting", "value": "Hello {{ json.name }}" } ] },
            { "key": "keepExisting", "label": "Keep existing fields", "type": "bool", "default": true } ] },
        { "kind": "data.split", "label": "Split into items", "category": "Data", "color": "#F59E0B", "icon": "split",
          "description": "Turn a list into separate items, one per element.", "inputs": 1, "outputs": ["main"],
          "fields": [ { "key": "expression", "label": "List expression", "type": "text", "default": "json.body.items" } ] },
        { "kind": "code.script", "label": "Script", "category": "Data", "color": "#F59E0B", "icon": "code",
          "description": "Transform items with a sandboxed script (Rhai). Return an array or an object.", "inputs": 1, "outputs": ["main"],
          "fields": [ { "key": "code", "label": "Script", "type": "code",
            "default": "// `items` is the input list\nitems.map(|it| {\n  it.total = it.price * it.qty;\n  it\n})" } ] },

        { "kind": "logic.if", "label": "If", "category": "Logic", "color": "#EC4899", "icon": "git-branch",
          "description": "Route items to true / false.", "inputs": 1, "outputs": ["true","false"],
          "fields": [ { "key": "condition", "label": "Condition", "type": "text", "default": "json.score > 70",
                        "help": "Any expression, e.g. json.email.contains(\"@\") && json.amount >= 100" } ] },
        { "kind": "flow.delay", "label": "Wait", "category": "Logic", "color": "#EC4899", "icon": "timer",
          "description": "Pause before continuing (max 60s).", "inputs": 1, "outputs": ["main"],
          "fields": [ { "key": "ms", "label": "Milliseconds", "type": "number", "default": 1000 } ] },
        { "kind": "flow.respond", "label": "Respond to webhook", "category": "Logic", "color": "#EC4899", "icon": "reply",
          "description": "Send the HTTP response for a webhook trigger.", "inputs": 1, "outputs": ["main"],
          "fields": [
            { "key": "status", "label": "Status code", "type": "number", "default": 200 },
            { "key": "body", "label": "Body", "type": "code", "default": "{{ json }}" } ] }
      ]
    })
}
