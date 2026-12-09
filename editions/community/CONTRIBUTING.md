# Contributing to Ferroflow

Thanks for helping! Bug reports, ideas, new app steps and documentation fixes are all welcome.

## Getting started

```bash
git clone https://github.com/Mahmutcano/ferroflow.git
cd ferroflow
(cd ui && npm install && npm run build)
cargo run                 # server and embedded editor on http://localhost:7878
(cd ui && npm run dev)    # optional: editor with hot reload on http://localhost:5173
```

Before opening a pull request:

```bash
cargo test
(cd ui && npx tsc -b && npm run build)
```

## Adding an app step

1. Add the request logic to `src/apps.rs` (one function per app; use the `call` helper so non-2xx answers become clear errors).
2. Describe the step and any new credential type in `src/catalog.rs`. Set `"usableAsTool": true` if an AI Agent may call it.
3. Add the logo in `ui/src/icons.tsx` (Simple Icons slug as `si:<slug>`).
4. Mention it in the README's step table.

Please say in the pull request whether you tested the step against the real service.

## Guidelines

- Keep the single-binary promise: no new runtime services.
- Never log or return secrets. Credentials go through the vault.
- Small, focused pull requests are easier to review.
- Be kind and constructive in issues and reviews.

By contributing you agree that your contribution is licensed under the AGPL-3.0, the license of this project.
