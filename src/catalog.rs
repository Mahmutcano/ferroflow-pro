//! Node and credential catalog: drives the editor's node picker, forms and credential screens.

use serde_json::{json, Value};

fn cred(t: &str) -> Value {
    json!({ "key": "credential", "label": "Credential", "type": "credential", "credentialType": t })
}

fn model_fields(default_prompt: &str) -> Vec<Value> {
    vec![
        json!({ "key": "provider", "label": "Model provider", "type": "select", "options": ["default","openai","anthropic","ollama","openai_compatible"], "default": "default",
                "help": "“default” uses the model from AI settings (sidebar)." }),
        json!({ "key": "model", "label": "Model", "type": "text", "default": "", "placeholder": "Leave empty for the AI settings model" }),
        json!({ "key": "credential", "label": "Use a different key (optional)", "type": "credential", "credentialType": "llmApi",
                "showIf": { "provider": ["openai","anthropic","openai_compatible"] } }),
        json!({ "key": "baseUrl", "label": "Base URL", "type": "text", "placeholder": "http://localhost:11434/v1", "showIf": { "provider": ["ollama","openai_compatible"] } }),
        json!({ "key": "system", "label": "System message", "type": "textarea", "default": "You are a helpful assistant." }),
        json!({ "key": "prompt", "label": "Prompt (user message)", "type": "textarea", "default": default_prompt }),
    ]
}

pub fn catalog() -> Value {
    let common = json!([
        { "key": "retries", "label": "Retry on fail", "type": "number", "default": 0, "help": "0–5 extra attempts" },
        { "key": "retryDelayMs", "label": "Wait between tries (ms)", "type": "number", "default": 1000 },
        { "key": "continueOnFail", "label": "Continue on fail", "type": "bool", "default": false,
          "help": "Pass items on even if this step fails, or wire the red error output." },
        { "key": "notes", "label": "Notes", "type": "textarea", "default": "" }
    ]);
    let tool_fields = json!([
        { "key": "toolDescription", "label": "Tool description", "type": "textarea",
          "help": "Tells the AI Agent when to use this step. Example: “Look up an order by its id.”" },
        { "key": "toolInputs", "label": "Tool inputs", "type": "text", "default": "query",
          "help": "Comma-separated names the agent fills in. Use them as {{ $json.name }} in this step's fields." }
    ]);

    let mut agent = vec![];
    agent.extend(model_fields("{{ $json.chatInput }}"));
    agent.extend(vec![
        json!({ "key": "memory", "label": "Remember conversation", "type": "bool", "default": true }),
        json!({ "key": "sessionKey", "label": "Session key", "type": "text", "default": "{{ $json.sessionId }}", "showIf": { "memory": [true] } }),
        json!({ "key": "memoryWindow", "label": "Messages to remember", "type": "number", "default": 10, "showIf": { "memory": [true] } }),
        json!({ "key": "maxIterations", "label": "Max tool calls", "type": "number", "default": 6 }),
        json!({ "key": "temperature", "label": "Temperature", "type": "number", "default": 0.3 }),
    ]);
    let mut llm = vec![];
    llm.extend(model_fields("Summarize: {{ $json.text }}"));
    llm.extend(vec![
        json!({ "key": "jsonMode", "label": "Return structured JSON", "type": "bool", "default": false, "help": "Parsed result goes to `data`." }),
        json!({ "key": "mergeInput", "label": "Keep input fields (result under `ai`)", "type": "bool", "default": false }),
        json!({ "key": "temperature", "label": "Temperature", "type": "number", "default": 0.2 }),
        json!({ "key": "maxTokens", "label": "Max tokens", "type": "number", "default": 1024 }),
    ]);

    json!({
      "common": common,
      "toolFields": tool_fields,
      "credentialTypes": [
        { "type": "llmApi", "label": "AI model API", "fields": [
          { "key": "apiKey", "label": "API key", "type": "password" },
          { "key": "baseUrl", "label": "Base URL (optional)", "type": "text", "placeholder": "https://api.groq.com/openai/v1" } ] },
        { "type": "slackApi", "label": "Slack", "fields": [ { "key": "token", "label": "Bot token (xoxb-…)", "type": "password" } ],
          "help": "Create a Slack app, add the chat:write scope, install it and copy the Bot User OAuth Token." },
        { "type": "telegramApi", "label": "Telegram", "fields": [ { "key": "botToken", "label": "Bot token", "type": "password" } ], "help": "Get it from @BotFather." },
        { "type": "discordWebhook", "label": "Discord", "fields": [ { "key": "webhookUrl", "label": "Webhook URL", "type": "password" } ] },
        { "type": "whatsappApi", "label": "WhatsApp Cloud API", "fields": [
          { "key": "accessToken", "label": "Access token", "type": "password" },
          { "key": "phoneNumberId", "label": "Phone number ID", "type": "text" } ] },
        { "type": "smtp", "label": "Email (SMTP / Gmail)", "fields": [
          { "key": "host", "label": "Host", "type": "text", "placeholder": "smtp.gmail.com" },
          { "key": "port", "label": "Port", "type": "text", "placeholder": "587" },
          { "key": "user", "label": "User", "type": "text" },
          { "key": "password", "label": "Password / app password", "type": "password" },
          { "key": "from", "label": "Default sender", "type": "text", "placeholder": "Ada <ada@example.com>" } ],
          "help": "For Gmail, turn on 2-step verification and create an app password." },
        { "type": "notionApi", "label": "Notion", "fields": [ { "key": "token", "label": "Integration token", "type": "password" } ], "help": "Share the database with your integration." },
        { "type": "airtableApi", "label": "Airtable", "fields": [ { "key": "token", "label": "Personal access token", "type": "password" } ] },
        { "type": "githubApi", "label": "GitHub", "fields": [ { "key": "token", "label": "Personal access token", "type": "password" } ] },
        { "type": "hubspotApi", "label": "HubSpot", "fields": [ { "key": "token", "label": "Private app token", "type": "password" } ] },
        { "type": "googleServiceAccount", "label": "Google (service account)", "fields": [
          { "key": "serviceAccountJson", "label": "Service account JSON", "type": "textarea" } ],
          "help": "Share the spreadsheet with the service account's email address." },
        { "type": "postgres", "label": "Postgres", "fields": [
          { "key": "connectionString", "label": "Connection string", "type": "password", "placeholder": "postgres://user:pass@host:5432/db?sslmode=require" } ] }
      ],
      "nodes": [
        { "kind": "trigger.manual", "label": "Manual trigger", "category": "Triggers", "color": "#6366F1", "icon": "mouse-pointer",
          "description": "Runs when you click Test workflow.", "inputs": 0, "outputs": ["main"],
          "fields": [ { "key": "sample", "label": "Test data (JSON)", "type": "code", "default": "{\n  \"name\": \"Ada\"\n}" } ] },
        { "kind": "trigger.chat", "label": "Chat message", "category": "Triggers", "color": "#6366F1", "icon": "message-square",
          "description": "Runs when a chat message arrives. Outputs chatInput and sessionId.", "inputs": 0, "outputs": ["main"], "fields": [] },
        { "kind": "trigger.webhook", "label": "Webhook", "category": "Triggers", "color": "#6366F1", "icon": "webhook",
          "description": "Runs when an HTTP request hits /webhook/<path>.", "inputs": 0, "outputs": ["main"],
          "fields": [
            { "key": "path", "label": "Path", "type": "text", "default": "my-hook" },
            { "key": "method", "label": "HTTP method", "type": "select", "options": ["ANY","POST","GET","PUT"], "default": "POST" },
            { "key": "sample", "label": "Test data (used by Test workflow)", "type": "code",
              "default": "{\n  \"body\": { \"name\": \"Ada\", \"email\": \"ada@example.com\", \"message\": \"Hi, I'd like a demo\" }\n}" } ] },
        { "kind": "trigger.schedule", "label": "Schedule", "category": "Triggers", "color": "#6366F1", "icon": "clock",
          "description": "Runs on a cron schedule (UTC).", "inputs": 0, "outputs": ["main"],
          "fields": [ { "key": "cron", "label": "Cron expression", "type": "text", "default": "0 9 * * Mon-Fri",
                        "help": "minute hour day month weekday — 0 9 * * Mon-Fri = weekdays 09:00 UTC" } ] },

        { "kind": "ai.agent", "label": "AI Agent", "category": "AI", "color": "#0EA5E9", "icon": "bot", "shape": "wide",
          "description": "An AI that reasons, remembers the conversation and calls tools. Connect steps to its Tool port.",
          "inputs": 1, "outputs": ["main"], "toolPort": true, "fields": agent },
        { "kind": "ai.llm", "label": "Basic LLM", "category": "AI", "color": "#0EA5E9", "icon": "sparkles",
          "description": "One prompt in, one answer out. Supports JSON mode.", "inputs": 1, "outputs": ["main"], "fields": llm },

        { "kind": "app.slack", "label": "Slack", "category": "Apps", "color": "#4A154B", "icon": "si:slack", "usableAsTool": true,
          "description": "Send a message to a channel.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("slackApi"),
            { "key": "channel", "label": "Channel", "type": "text", "placeholder": "#sales or C0123456" },
            { "key": "text", "label": "Message", "type": "textarea", "default": "New lead: {{ $json.name }}" } ] },
        { "kind": "app.telegram", "label": "Telegram", "category": "Apps", "color": "#229ED9", "icon": "si:telegram", "usableAsTool": true,
          "description": "Send a message from your bot.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("telegramApi"),
            { "key": "chatId", "label": "Chat ID", "type": "text" },
            { "key": "text", "label": "Text", "type": "textarea", "default": "" },
            { "key": "parseMode", "label": "Formatting", "type": "select", "options": ["none","HTML","MarkdownV2"], "default": "none" } ] },
        { "kind": "app.discord", "label": "Discord", "category": "Apps", "color": "#5865F2", "icon": "si:discord", "usableAsTool": true,
          "description": "Post to a channel through a webhook.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("discordWebhook"),
            { "key": "content", "label": "Message", "type": "textarea", "default": "" },
            { "key": "username", "label": "Display name", "type": "text" } ] },
        { "kind": "app.whatsapp", "label": "WhatsApp", "category": "Apps", "color": "#25D366", "icon": "si:whatsapp", "usableAsTool": true,
          "description": "Send a text with the WhatsApp Cloud API.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("whatsappApi"),
            { "key": "to", "label": "To (phone, international format)", "type": "text", "placeholder": "905xxxxxxxxx" },
            { "key": "text", "label": "Message", "type": "textarea" } ] },
        { "kind": "app.email", "label": "Send Email", "category": "Apps", "color": "#EA4335", "icon": "mail", "usableAsTool": true,
          "description": "Send email over SMTP (works with Gmail, Outlook, Yandex…).", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("smtp"),
            { "key": "to", "label": "To", "type": "text", "placeholder": "a@x.com, b@y.com" },
            { "key": "subject", "label": "Subject", "type": "text" },
            { "key": "text", "label": "Text", "type": "textarea" },
            { "key": "html", "label": "HTML (optional)", "type": "code" },
            { "key": "from", "label": "From (optional)", "type": "text" } ] },
        { "kind": "app.sheets", "label": "Google Sheets", "category": "Apps", "color": "#0F9D58", "icon": "si:googlesheets", "usableAsTool": true,
          "description": "Append a row or read rows.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("googleServiceAccount"),
            { "key": "operation", "label": "Operation", "type": "select", "options": ["append","read"], "default": "append" },
            { "key": "spreadsheetId", "label": "Spreadsheet ID", "type": "text", "help": "The long id in the sheet's URL." },
            { "key": "range", "label": "Sheet / range", "type": "text", "default": "Sheet1" },
            { "key": "row", "label": "Row values", "type": "text", "default": "{{ [$json.name, $json.email] }}", "showIf": { "operation": ["append"] } } ] },
        { "kind": "app.notion", "label": "Notion", "category": "Apps", "color": "#111111", "icon": "si:notion", "usableAsTool": true,
          "description": "Create a page in a database or query it.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("notionApi"),
            { "key": "operation", "label": "Operation", "type": "select", "options": ["create","query"], "default": "create" },
            { "key": "databaseId", "label": "Database ID", "type": "text" },
            { "key": "title", "label": "Title", "type": "text", "showIf": { "operation": ["create"] } },
            { "key": "titleProperty", "label": "Title property", "type": "text", "default": "Name", "showIf": { "operation": ["create"] } },
            { "key": "properties", "label": "Other properties (Notion JSON)", "type": "code", "default": "", "showIf": { "operation": ["create"] } },
            { "key": "filter", "label": "Filter (Notion JSON)", "type": "code", "default": "", "showIf": { "operation": ["query"] } } ] },
        { "kind": "app.airtable", "label": "Airtable", "category": "Apps", "color": "#FCB400", "icon": "si:airtable", "usableAsTool": true,
          "description": "Create or list records.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("airtableApi"),
            { "key": "operation", "label": "Operation", "type": "select", "options": ["create","list"], "default": "create" },
            { "key": "baseId", "label": "Base ID", "type": "text", "placeholder": "appXXXXXXXX" },
            { "key": "table", "label": "Table", "type": "text" },
            { "key": "fields", "label": "Fields (JSON)", "type": "code", "default": "{ \"Name\": \"{{ $json.name }}\" }", "showIf": { "operation": ["create"] } },
            { "key": "filterFormula", "label": "Filter formula", "type": "text", "showIf": { "operation": ["list"] } } ] },
        { "kind": "app.github", "label": "GitHub", "category": "Apps", "color": "#24292F", "icon": "si:github", "usableAsTool": true,
          "description": "Create an issue or read a repository.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("githubApi"),
            { "key": "operation", "label": "Operation", "type": "select", "options": ["createIssue","getRepo"], "default": "createIssue" },
            { "key": "owner", "label": "Owner", "type": "text" },
            { "key": "repo", "label": "Repository", "type": "text" },
            { "key": "title", "label": "Title", "type": "text", "showIf": { "operation": ["createIssue"] } },
            { "key": "body", "label": "Body", "type": "textarea", "showIf": { "operation": ["createIssue"] } },
            { "key": "labels", "label": "Labels (comma-separated)", "type": "text", "showIf": { "operation": ["createIssue"] } } ] },
        { "kind": "app.hubspot", "label": "HubSpot", "category": "Apps", "color": "#FF7A59", "icon": "si:hubspot", "usableAsTool": true,
          "description": "Create a contact.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("hubspotApi"),
            { "key": "email", "label": "Email", "type": "text", "default": "{{ $json.email }}" },
            { "key": "firstname", "label": "First name", "type": "text" },
            { "key": "lastname", "label": "Last name", "type": "text" },
            { "key": "company", "label": "Company", "type": "text" },
            { "key": "extra", "label": "Other properties (JSON)", "type": "code", "default": "" } ] },
        { "kind": "app.postgres", "label": "Postgres", "category": "Apps", "color": "#336791", "icon": "si:postgresql", "usableAsTool": true,
          "description": "Run SQL and get rows back.", "inputs": 1, "outputs": ["main"],
          "fields": [ cred("postgres"),
            { "key": "operation", "label": "Operation", "type": "select", "options": ["select","execute"], "default": "select" },
            { "key": "query", "label": "SQL", "type": "code", "default": "SELECT * FROM orders LIMIT 10",
              "help": "Expressions are inserted as text. Never put untrusted input directly into SQL." } ] },
        { "kind": "app.rss", "label": "RSS Read", "category": "Apps", "color": "#F26522", "icon": "si:rss", "usableAsTool": true,
          "description": "Read the latest items of an RSS or Atom feed.", "inputs": 1, "outputs": ["main"],
          "fields": [
            { "key": "url", "label": "Feed URL", "type": "text" },
            { "key": "limit", "label": "Max items", "type": "number", "default": 20 } ] },

        { "kind": "http.request", "label": "HTTP Request", "category": "Core", "color": "#10B981", "icon": "globe", "usableAsTool": true,
          "description": "Call any API.", "inputs": 1, "outputs": ["main"],
          "fields": [
            { "key": "method", "label": "Method", "type": "select", "options": ["GET","POST","PUT","PATCH","DELETE"], "default": "GET" },
            { "key": "url", "label": "URL", "type": "text", "default": "https://httpbin.org/get" },
            { "key": "headers", "label": "Headers", "type": "kv", "default": {} },
            { "key": "query", "label": "Query parameters", "type": "kv", "default": {} },
            { "key": "body", "label": "Body (JSON or text)", "type": "code", "default": "", "showIf": { "method": ["POST","PUT","PATCH","DELETE"] } },
            { "key": "timeoutSec", "label": "Timeout (s)", "type": "number", "default": 30 },
            { "key": "failOnError", "label": "Fail on 4xx/5xx", "type": "bool", "default": true } ] },
        { "kind": "code.script", "label": "Code", "category": "Core", "color": "#F59E0B", "icon": "code", "usableAsTool": true,
          "description": "Transform items with a sandboxed script (Rhai).", "inputs": 1, "outputs": ["main"],
          "fields": [ { "key": "code", "label": "Script", "type": "code",
            "default": "// `items` is the input list\nitems.map(|it| {\n  it.total = it.price * it.qty;\n  it\n})" } ] },
        { "kind": "data.set", "label": "Edit Fields", "category": "Core", "color": "#F59E0B", "icon": "pencil",
          "description": "Add or change fields. Dotted names create nested objects.", "inputs": 1, "outputs": ["main"],
          "fields": [
            { "key": "fields", "label": "Fields to set", "type": "fields", "default": [ { "name": "greeting", "value": "Hello {{ $json.name }}" } ] },
            { "key": "keepExisting", "label": "Include other input fields", "type": "bool", "default": true } ] },
        { "kind": "data.split", "label": "Split Out", "category": "Core", "color": "#F59E0B", "icon": "split",
          "description": "Turn a list into separate items.", "inputs": 1, "outputs": ["main"],
          "fields": [ { "key": "expression", "label": "List to split", "type": "text", "default": "$json.items" } ] },

        { "kind": "logic.if", "label": "If", "category": "Flow", "color": "#EC4899", "icon": "git-branch",
          "description": "Route items to true or false.", "inputs": 1, "outputs": ["true","false"],
          "fields": [ { "key": "condition", "label": "Condition", "type": "text", "default": "$json.score > 70",
                        "help": "e.g. $json.email.contains(\"@\") && $json.amount >= 100" } ] },
        { "kind": "flow.delay", "label": "Wait", "category": "Flow", "color": "#EC4899", "icon": "timer",
          "description": "Pause before continuing (max 60s).", "inputs": 1, "outputs": ["main"],
          "fields": [ { "key": "ms", "label": "Milliseconds", "type": "number", "default": 1000 } ] },
        { "kind": "flow.respond", "label": "Respond to Webhook", "category": "Flow", "color": "#EC4899", "icon": "reply",
          "description": "Send the HTTP response for a Webhook trigger.", "inputs": 1, "outputs": ["main"],
          "fields": [
            { "key": "status", "label": "Status code", "type": "number", "default": 200 },
            { "key": "body", "label": "Body", "type": "code", "default": "{{ $json }}" } ] }
      ]
    })
}
