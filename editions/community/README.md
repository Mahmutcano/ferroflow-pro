<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/ferroflow-wordmark-light.svg">
    <img src="brand/ferroflow-wordmark.svg" alt="Ferroflow" width="300">
  </picture>
</p>

<p align="center">
  <b>AI workflow automation in a single Rust binary.</b><br>
  An open-source, self-hosted alternative to n8n, Make and Zapier.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License: AGPL-3.0"></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-b7410e" alt="Built with Rust">
  <a href="https://github.com/Mahmutcano/ferroflow/actions/workflows/ci.yml"><img src="https://github.com/Mahmutcano/ferroflow/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/hero-dark.png">
    <img src="docs/hero-light.png" alt="The Ferroflow editor: a webhook triggers an AI agent with HubSpot and Postgres tools, which notifies Slack and Telegram, logs to Google Sheets and creates a Notion page." width="900">
  </picture>
</p>

Ferroflow connects your apps, APIs and AI models into workflows you draw on a canvas. It ships as **one file**: the engine, the database and the editor are all inside it. Download it, run it, open your browser.

- **One binary, no stack.** No Node.js, Redis or Postgres to run. Data lives in an embedded SQLite file.
- **AI agents that use tools.** Give an agent your HTTP APIs, databases and apps as tools; it decides when to call them and remembers the conversation.
- **Feels like n8n.** Left-to-right canvas, a three-panel step editor with drag-and-drop expressions, and `{{ $json.field }}` expressions that work the way n8n users expect.
- **Bring any model.** OpenAI, Anthropic, any OpenAI-compatible API, or a free local model through Ollama.
- **Your data stays yours.** Self-hosted, credentials encrypted at rest, AGPL-licensed.

## Contents

- [Quick start](#quick-start)
- [Connect an AI model](#connect-an-ai-model)
- [Your first workflow](#your-first-workflow)
- [Steps](#steps)
- [Expressions](#expressions)
- [Configuration](#configuration)
- [API](#api)
- [How it compares](#how-it-compares)
- [Development](#development)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [License](#license)

## Quick start

### Download a release

Download the archive for your system from the [Releases](https://github.com/Mahmutcano/ferroflow/releases) page (`linux-x86_64`, `macos-arm64` or `windows-x86_64`), unpack it and run:

```bash
./ferroflow          # Windows: ferroflow.exe
```

Then open **http://localhost:7878**. On macOS, if the system blocks the unsigned binary, run `xattr -d com.apple.quarantine ferroflow` once.

### Docker

```bash
docker build -t ferroflow .
docker run -d --name ferroflow -p 7878:7878 -v ferroflow-data:/data ferroflow
```

The volume keeps your workflows, run history and the credential encryption key.

### Build from source

You need [Rust](https://rustup.rs) (1.85 or newer) and [Node.js](https://nodejs.org) 20 or newer.

```bash
git clone https://github.com/Mahmutcano/ferroflow.git
cd ferroflow
(cd ui && npm install && npm run build)   # the editor is embedded into the binary
cargo run --release
```

> [!IMPORTANT]
> Ferroflow has no login yet. Keep port 7878 private (localhost, VPN, firewall, or a reverse proxy with authentication); only `/webhook/...` paths need to be reachable from outside. See [SECURITY.md](SECURITY.md).

On the first start Ferroflow creates `ferroflow.db` and adds three example workflows so you can try it right away.

## Connect an AI model

The first time the editor opens, it asks which model to use. You can change it later under **AI settings** at the bottom of the sidebar. A green dot means AI steps are ready.

<p align="center"><img src="docs/ai-setup.png" alt="The Connect an AI model dialog with OpenAI, Anthropic, Ollama and OpenAI-compatible options." width="720"></p>

| Option | What you enter | Cost |
|---|---|---|
| OpenAI | An API key from platform.openai.com | Pay per use |
| Anthropic (Claude) | An API key from console.anthropic.com | Pay per use |
| Ollama | Nothing. Install [Ollama](https://ollama.com/download) on the same machine and run `ollama pull llama3.2` | Free |
| OpenAI-compatible | A server address, plus a key if needed: Groq, OpenRouter, LM Studio, vLLM… | Varies |

**Test connection** lists the models your key can use, so a wrong key or a stopped Ollama shows up before you save. Keys are encrypted with AES-256-GCM and never sent back to the browser.

## Your first workflow

1. Click **Create workflow**, then **Add first step…** and pick a trigger, for example **Webhook**.
2. Click the **+** after it and add steps: **AI Agent**, **If**, **Slack**…
3. Double-click a step to open it. The left panel shows the data coming in; **drag a field** onto a parameter to insert `{{ $json.field }}`.
4. Press **Test workflow** to run it with the test data. Each step shows a green check and how many items passed through.
5. Turn the workflow **Active** to put its webhook, schedule or chat trigger live.

<p align="center"><img src="docs/step-editor.png" alt="The step editor: input data on the left, parameters in the middle, output table on the right." width="900"></p>

### AI agents with tools

Add an **AI Agent** step and drag from its **Tool** port to any step marked as usable as a tool (HTTP Request, Code, Postgres, Slack, Sheets…). Give each tool a one-line description and the inputs the agent should fill in. Start the workflow with a **Chat message** trigger and press **Open chat** to talk to it; every tool call is shown on the reply.

## Steps

| Category | Steps |
|---|---|
| Triggers | Manual, Chat message, Webhook (`/webhook/<path>`, test URL `/webhook-test/<path>`), Schedule (cron, UTC) |
| AI | **AI Agent** (tool calling, conversation memory, max iterations), Basic LLM (with JSON mode) |
| Apps | Slack, Telegram, Discord, WhatsApp Cloud API, Send Email (SMTP/Gmail), Google Sheets, Notion, Airtable, GitHub, HubSpot, Postgres, RSS |
| Core | HTTP Request, Code (sandboxed [Rhai](https://rhai.rs) script), Edit Fields, Split Out |
| Flow | If (true / false outputs), Wait, Respond to Webhook |

<p align="center"><img src="docs/node-panel.png" alt="The node panel listing app steps with their logos." width="900"></p>

Every step can **retry** on failure, wait between retries, **continue on failure**, or send failed items to a red **error output** you can wire to a fallback.

## Expressions

Any text field can contain `{{ … }}`. n8n syntax works:

```text
Hello {{ $json.name.toUpperCase() }}
{{ $json.total * 1.2 }}                          ← a single block keeps its type (number, object…)
{{ $('Score lead').item.json.score }}            ← read an earlier step by name
{{ $('Orders').all().length }}  {{ $now }}  {{ $env.FERRO_REGION }}
```

The native form also works: `{{ json.name.to_upper() }}`, `{{ nodes["Score lead"].json.score }}`. Expressions run in a sandbox with limits on operations, string size and depth.

## Configuration

| Variable | Default | Purpose |
|---|---|---|
| `PORT` | `7878` | HTTP port |
| `FERRO_DB` | `ferroflow.db` | SQLite file |
| `FERRO_ENCRYPTION_KEY` | generated | 32-byte key (base64) for the credential vault. If unset, a key is created next to the database as `<db>.key`. **Back it up together with the database.** |
| `OPENAI_API_KEY`, `ANTHROPIC_API_KEY` | – | Used when no model is connected in AI settings |
| `FERRO_*` | – | Every variable with this prefix is available in expressions as `$env.NAME` |

A `.env` file in the working directory is loaded automatically. See [.env.example](.env.example).

## API

```
GET    /api/workflows                 POST /api/workflows
GET    /api/workflows/:id             PUT  /api/workflows/:id      DELETE /api/workflows/:id
POST   /api/workflows/:id/run         (body = input items)
POST   /api/run                       { workflow, startNodeId?, input? }  run an unsaved draft
POST   /api/workflows/:id/chat        { message, sessionId }
GET    /api/executions?workflowId=…   GET  /api/executions/:id
GET    /api/credentials               POST /api/credentials   PUT/DELETE /api/credentials/:id
GET    /api/ai                        PUT  /api/ai   DELETE /api/ai   POST /api/ai/test
GET    /api/node-types                GET  /api/stats            GET /api/health
ANY    /webhook/:path                 ANY  /webhook-test/:path
```

Webhooks of active workflows answer on `/webhook/<path>`; `/webhook-test/<path>` runs the saved version even when it is inactive.

## How it compares

|  | Ferroflow Community | n8n (self-hosted) |
|---|---|---|
| License | AGPL-3.0 (OSI-approved open source) | Sustainable Use License (source-available) |
| What you run | One binary with embedded SQLite | Node.js app; Postgres and Redis recommended for production |
| Integrations | 12 app steps + HTTP Request | Hundreds of nodes |
| AI agents with tools and memory | ✓ | ✓ |
| Code step | Rhai (sandboxed) | JavaScript, Python |

n8n has a far larger integration library and ecosystem. Ferroflow aims to be the lightest way to run AI automations on your own server.

## Development

```
src/engine.rs   graph executor (queue-based, retries, error routing, step limit)
src/nodes.rs    built-in steps, AI Agent tool-calling loop
src/apps.rs     app steps (Slack, Telegram, Sheets, Notion, Postgres…)
src/expr.rs     {{ }} expressions on Rhai, with n8n syntax support
src/api.rs      REST API, webhooks, chat, embedded editor
src/ai.rs       AI model settings and connection test
src/vault.rs    AES-256-GCM credential encryption
src/db.rs       SQLite storage with per-workflow retention (last 500 runs)
ui/             React + TypeScript editor (Vite), embedded at compile time
```

```bash
cargo test                       # engine and expression tests
(cd ui && npm run dev)           # editor with hot reload on :5173, proxied to :7878
cargo run                        # server on :7878
```

## Roadmap

- OAuth connections (Google, Slack, HubSpot) in addition to tokens
- Switch, Merge and Loop steps; sub-workflows as agent tools
- MCP client and server
- More app steps and a template gallery
- Users, roles and an audit log
- Queue mode with several workers

Ideas and votes are welcome in [Issues](https://github.com/Mahmutcano/ferroflow/issues).

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md). For security issues, follow [SECURITY.md](SECURITY.md) instead of opening a public issue.

## Ferroflow Pro

A commercial edition adds building and changing workflows from a plain-language prompt, **Fix with AI** after a failed run, and importing n8n workflows. The community edition stays fully usable on its own.

## License

Ferroflow Community is licensed under the [GNU Affero General Public License v3.0](LICENSE). If you run a modified version as a network service, you must offer its source code to its users.

Brand logos shown for app steps are trademarks of their owners and are used only to identify the services Ferroflow connects to.
