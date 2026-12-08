# Ferroflow

**AI workflow automation in a single Rust binary.** A self-hosted alternative to n8n, Make and Zapier: visual editor, webhooks, schedules, LLM steps, branching, retries and full run history. No Node.js, no Redis and no Postgres are needed to get started.

```
┌──────────┐    ┌──────────────┐    ┌────────┐   true  ┌──────────────┐
│ Webhook  │ ─▶ │ AI model     │ ─▶ │  If    │ ──────▶ │ HTTP request │
└──────────┘    │ (JSON mode)  │    └────────┘  false  └──────────────┘
                └──────────────┘         └──────────▶  Respond to webhook
```

## Why Ferroflow

| | Ferroflow |
|---|---|
| Install | One 14 MB file with the editor embedded. No runtime and no external database. |
| Memory | ~8 MB RSS idle, ~12 MB under load (measured) |
| Throughput | ~600 runs/s for a 6-step workflow with every run stored in SQLite (measured) |
| Scripting | Sandboxed Rhai with operation, size and depth limits |
| Secrets | Read from server env vars and never written into workflows or exports |
| AI | OpenAI, Anthropic and any OpenAI-compatible server (Ollama, Groq, OpenRouter, vLLM), with JSON mode |

The figures were measured on the build in this repo (release profile, Linux x86-64, Python client sending 2,000 runs with 32 in parallel). Re-run them on your own hardware before quoting them.

## Quick start

```bash
# 1. Build the editor (once)
cd ui && npm install && npm run build && cd ..
# 2. Build and run
cargo build --release
./target/release/ferroflow            # → http://localhost:7878
```

Or with Docker:

```bash
docker build -t ferroflow .
docker run -p 7878:7878 -v ferroflow-data:/data -e OPENAI_API_KEY=sk-... ferroflow
```

Two example workflows are created on the first start. **Order triage** runs fully offline. **AI lead triage** needs an LLM key.

## Configuration

| Variable | Default | Purpose |
|---|---|---|
| `PORT` | `7878` | HTTP port |
| `FERRO_DB` | `ferroflow.db` | SQLite file |
| `OPENAI_API_KEY`, `ANTHROPIC_API_KEY` | – | Used by the AI model step. A step can point at another env var name. |
| `FERRO_*` | – | Every variable with this prefix is available in expressions as `env.NAME`, e.g. `{{ env.FERRO_SLACK_WEBHOOK }}` |

A `.env` file in the working directory is loaded automatically.

## Steps

| Category | Steps |
|---|---|
| Triggers | Manual, Webhook (`/webhook/<path>`, test URL `/webhook-test/<path>`), Schedule (cron, UTC) |
| AI | AI model: OpenAI, Anthropic, or OpenAI-compatible. JSON mode returns parsed data in `data`. |
| Actions | HTTP request: any REST API, with headers, query, JSON or text body, timeout and fail-on-error |
| Data | Edit fields (dotted paths), Split into items, Script (Rhai) |
| Logic | If (true and false outputs), Wait, Respond to webhook |

Every step supports **retries**, a **retry delay**, **continue on failure**, and a red **error output** you can wire to a fallback path.

## Expressions

Any text field can contain `{{ … }}`:

```text
Hello {{ json.name.to_upper() }}
{{ json.total * 1.2 }}                       ← a single block keeps its type (number, object…)
{{ nodes["Score lead"].json.ai.data.score }}  ← read any earlier step by name
{{ to_json(json.body) }}  {{ slug(json.title) }}  {{ now }}  {{ env.FERRO_REGION }}
```

## API

```
GET    /api/workflows                 POST /api/workflows
GET    /api/workflows/:id             PUT  /api/workflows/:id      DELETE /api/workflows/:id
POST   /api/workflows/:id/run         (body = input items)
POST   /api/run                       { workflow, startNodeId?, input? }  run an unsaved draft
GET    /api/executions?workflowId=…   GET  /api/executions/:id
GET    /api/node-types                GET  /api/stats
ANY    /webhook/:path                 ANY  /webhook-test/:path
```

## Project layout

```
src/engine.rs   graph executor (queue-based, retries, error routing, step limit)
src/nodes.rs    built-in steps (HTTP, LLM, script, if, set…)
src/expr.rs     {{ }} template engine on Rhai
src/api.rs      REST API, webhooks, embedded editor
src/db.rs       SQLite storage with per-workflow retention (last 500 runs)
ui/             React editor (built into the binary via include_dir)
```

## Roadmap

- Credential vault (encrypted at rest) and OAuth connections
- AI agent step with tool calling (other workflows as tools) and MCP client/server
- Queue mode with several workers on Postgres
- Import of n8n workflow JSON
- Sub-workflows, loops, merge step, and a templates gallery
- Users, roles and an audit log
