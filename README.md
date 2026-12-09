> **Ferroflow Pro (private repository).** This is the commercial edition. The public AGPL edition is generated from it with `scripts/export-community.sh` and published at [Mahmutcano/ferroflow](https://github.com/Mahmutcano/ferroflow); its README lives in `editions/community/README.md`.

# Ferroflow

**AI workflow automation in a single Rust binary.** A self-hosted alternative to n8n, Make and Zapier with an n8n-style editor: left-to-right canvas, a three-panel step editor with drag-and-drop expressions, AI agents with tools and memory, encrypted credentials and ready-made app steps. No Node.js, no Redis and no Postgres are needed to get started.

```
┌──────────────┐     ┌────────────────────┐
│ Chat message │ ──▶ │ AI Agent (memory)  │ ──▶ Slack / Sheets / Respond …
└──────────────┘     └─────────◇──────────┘
                        tools ╎      ╎
                   ┌──────────┘      └──────────┐
                 ( Look up order )      ( HTTP Request )
```

## Why Ferroflow

| | Ferroflow |
|---|---|
| Install | One ~16 MB file with the editor embedded. No runtime and no external database. |
| Memory | ~13 MB RSS after an editor session with agent runs (measured) |
| Throughput | ~600 runs/s for a 6-step workflow with every run stored in SQLite (measured) |
| Scripting | Sandboxed Rhai with operation, size and depth limits |
| Secrets | Credentials encrypted at rest (AES-256-GCM), never sent back to the browser; env vars also supported |
| n8n habits | `{{ $json.x }}`, `$('Step').item.json`, `.all()`, `$now`, `$env`, `={{ }}` work as in n8n |
| AI | OpenAI, Anthropic and any OpenAI-compatible server (Ollama, Groq, OpenRouter, vLLM), with JSON mode |

The throughput figure was measured on the first release (Linux x86-64, Python client sending 2,000 runs with 32 in parallel); size and memory on the current build. Re-run them on your own hardware before quoting them.

<!-- pro:start -->
## Build with a prompt

Describe the automation in plain words — in any language — and Ferroflow's AI proposes the steps on the canvas:

> *“When a form is submitted, score the lead with AI, post hot leads to Slack and add every lead to Google Sheets.”*

- **Nothing is applied blindly.** The proposal appears on the canvas with a short summary and any warnings; you press **Keep** or **Discard**.
- **Change it the same way:** “after Slack, also notify Telegram”. Steps you keep retain their position and credentials.
- **Fix with AI:** when a test run fails, one click sends the error to the AI, which proposes a corrected workflow.
- **Safe by construction:** the proposal is checked against the step catalog — unknown step types and impossible connections are dropped and listed, and the AI can never fill in credentials or secrets.
- **Undo/redo** for every change (`Ctrl/⌘+Z`, `Ctrl/⌘+Shift+Z`).

Uses the model connected in AI settings; a local Ollama model works too.

## Import from n8n

Copy a workflow in n8n (`Ctrl+A`, `Ctrl+C`) and paste it onto the Ferroflow canvas, or use **Import from n8n** in the sidebar (paste or upload the `.json`). Triggers, HTTP Request, Edit Fields, If/Filter, Wait, Split Out, Respond to Webhook, AI Agent (with its model, memory and tools), Basic LLM and the app nodes are converted with their settings. n8n JavaScript Code nodes are kept as comments, and unknown nodes become deactivated placeholders, each listed in a warning so nothing is lost silently. Credentials must be chosen again (n8n does not export them).

<!-- pro:end -->
## The editor

- **Canvas:** left-to-right flow, square steps with real app logos (Slack, Telegram, Sheets, Notion…) and the name underneath, trigger steps with a rounded left edge, `+` on every free output, hover an edge to insert a step or delete the connection, item counts on edges after a run.
- **Node panel:** press `Tab` or click `+` to search steps by category (AI, apps, data, flow, triggers).
- **Step editor (double-click):** Input | Parameters | Output. Input and output show Schema, Table or JSON. Drag any field from the input onto a parameter to insert `{{ $json.field }}`; a live preview shows the value for the first item.
- **AI Agent:** a wide step with a *Tool* port underneath. Connect HTTP Request, Code, Slack, Sheets, Postgres and other steps as tools; the agent decides when to call them. Conversation memory is kept per session.
- **Chat:** workflows that start with *Chat message* get an *Open chat* button to talk to the agent; each tool call is shown on the reply.
- **Executions tab:** every saved run, replayed on a read-only canvas.
- **Credentials:** created from inside a step ("+ Create new credential") or from the sidebar.

Shortcuts: `Ctrl/⌘+S` save · `Ctrl/⌘+Enter` test workflow · `Tab` add step · `Enter` open step · `Delete` remove step · `1` zoom to fit · `Ctrl/⌘+wheel` zoom.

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

## Sign in, roles and audit log

The first visit creates the owner account; after that everyone signs in. Roles: **owner**, **admin**, **editor**, **viewer** (read-only). Passwords use Argon2id, sessions are HttpOnly cookies stored only as SHA-256 hashes, state-changing calls need the `x-ferro-csrf` header, failed sign-ins are throttled (8 per 15 minutes per email). **Pro** records every sign-in and change (workflows, credentials, AI settings, users, marketplace installs) with user and IP in the **Audit log** (account menu, owners and admins).

## Marketplace

Built-in catalog of ready-made automations in `marketplace/catalog.json` (13 items; free and Pro). `FERRO_MARKETPLACE_URL` adds a remote catalog in the same format — the basis for selling automations later. Installing copies the workflow inactive, with unique names and webhook paths. Pro items return 402 on the community edition.

## Connecting an AI model

The first time the editor opens it asks which model to use; later you change it from **AI settings** at the bottom of the sidebar. The dot there is green when AI steps can run.

| Option | What the user enters | Cost |
|---|---|---|
| OpenAI | API key from platform.openai.com | Paid per use |
| Anthropic (Claude) | API key from console.anthropic.com | Paid per use |
| Ollama | Nothing — install Ollama on the same machine and run `ollama pull llama3.2` | Free |
| Other OpenAI-compatible | Server address (+ key if needed): Groq, OpenRouter, LM Studio, vLLM… | Varies |

**Test connection** lists the models the key can use, so a wrong key or a stopped Ollama shows up before saving. The key is stored encrypted and never sent back to the browser.

AI steps resolve their model in this order: the step's own credential → AI settings → `OPENAI_API_KEY` / `ANTHROPIC_API_KEY` on the server. A step left on provider **default** with an empty model uses the AI settings model.

## Configuration

| Variable | Default | Purpose |
|---|---|---|
| `PORT` | `7878` | HTTP port |
| `FERRO_DB` | `ferroflow.db` | SQLite file |
| `FERRO_SECURE_COOKIE` | off | `1` behind HTTPS: marks the session cookie Secure |
| `FERRO_TRUST_PROXY` | off | `1` behind a reverse proxy: take the client IP from X-Forwarded-For |
| `FERRO_MARKETPLACE_URL` | – | Remote marketplace catalog (JSON) |
| `FERRO_ENCRYPTION_KEY` | generated | 32-byte key (base64) for the credential vault. If unset, a key is created next to the database as `<db>.key`; back it up together with the database. |
| `OPENAI_API_KEY`, `ANTHROPIC_API_KEY` | – | Fallback when no model is connected in AI settings. |
| `FERRO_*` | – | Every variable with this prefix is available in expressions as `env.NAME`, e.g. `{{ env.FERRO_SLACK_WEBHOOK }}` |

A `.env` file in the working directory is loaded automatically.

## Steps

| Category | Steps |
|---|---|
| Triggers | Manual, Chat message, Webhook (`/webhook/<path>`, test URL `/webhook-test/<path>`), Schedule (cron, UTC) |
| AI | **AI Agent** (tool calling, memory, max iterations) and Basic LLM (JSON mode). OpenAI, Anthropic, or any OpenAI-compatible server. |
| Apps | Slack, Telegram, Discord, WhatsApp Cloud API, Send Email (SMTP/Gmail), Google Sheets (service account), Notion, Airtable, GitHub, HubSpot, Postgres, RSS |
| Actions | HTTP Request: any REST API, with headers, query, JSON or text body, timeout and fail-on-error |
| Data | Edit fields (dotted paths), Split into items, Script (Rhai) |
| Logic | If (true and false outputs), Wait, Respond to webhook |

Every step supports **retries**, a **retry delay**, **continue on failure**, and a red **error output** you can wire to a fallback path.

## Expressions

Any text field can contain `{{ … }}`. n8n syntax works, and so does the native Rhai form:

```text
Hello {{ $json.name.toUpperCase() }}           ← n8n style
{{ $('Score lead').item.json.ai.data.score }}   ← another step, n8n style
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
GET    /api/ai                        PUT /api/ai   DELETE /api/ai   (workspace AI model)
POST   /api/ai/test                   { provider, apiKey?, baseUrl?, model? } → models
POST   /api/chat                      { workflow, message, sessionId }  chat with a draft
POST   /api/workflows/:id/chat        { message, sessionId }
GET    /api/credentials               POST /api/credentials   PUT/DELETE /api/credentials/:id
GET    /api/node-types                GET  /api/stats
ANY    /webhook/:path                 ANY  /webhook-test/:path
```

## Project layout

```
src/engine.rs   graph executor (queue-based, retries, error routing, step limit)
src/nodes.rs    built-in steps (HTTP, LLM, AI Agent, script, if, set…)
src/apps.rs     app steps (Slack, Telegram, Sheets, Notion, Postgres…)
src/vault.rs    AES-256-GCM credential encryption
src/ai.rs       workspace AI model settings and connection test
src/auth.rs     sign-in, sessions, users, roles, CSRF, audit hook
src/marketplace.rs  ready-made automations
src/pro/        edition hook (Pro: prompt builder, n8n importer; community: stub)
src/expr.rs     {{ }} template engine on Rhai
src/api.rs      REST API, webhooks, embedded editor
src/db.rs       SQLite storage with per-workflow retention (last 500 runs)
ui/             React editor (built into the binary via include_dir)
```

## Roadmap

- OAuth connections (Google, Slack, HubSpot) in addition to tokens
- Sub-workflows as agent tools, MCP client/server, pinned test data
- Switch, Merge and Loop steps
- Live-service test suite for every app step
- Queue mode with several workers on Postgres
- Sub-workflows, loops, merge step, and a templates gallery
- Users, roles and an audit log

## Testing status

The engine, expressions, AI Agent loop (tool calls and memory, against a mock OpenAI-compatible server), credential encryption, the Discord step (against a local mock) and the editor flows (add steps, drag a field into a parameter, execute, chat, executions) are tested. The other app steps build their requests from each service's public API documentation but **have not yet been run against the live services**; try each with your own account before relying on it.

## Editions

| | Community (this repo, AGPL-3.0) | Pro |
|---|---|---|
| Editor, engine, webhooks, schedules, run history | ✓ | ✓ |
| AI Agent with tools and memory, Basic LLM, AI settings | ✓ | ✓ |
| App steps, encrypted credentials, undo/redo | ✓ | ✓ |
| Build and change workflows from a prompt | | ✓ |
| Fix with AI after a failed run | | ✓ |
| Import n8n workflows | | ✓ |

## License

<!-- community:license -->
