# Security policy

Please do **not** report security problems in public issues.

Use GitHub's private reporting instead: open the **Security** tab of this repository and click **Report a vulnerability**. Include what you found, how to reproduce it, and the version (`/api/health`).

You will get a reply as soon as possible; fixes are released as a new version and credited to you unless you prefer otherwise.

## Running Ferroflow safely

- Serve Ferroflow over HTTPS (for example behind a reverse proxy) and set `FERRO_SECURE_COOKIE=1`. Prefer keeping the editor on an internal network or VPN; only the `/webhook/...` paths need to be public.
- Use strong passwords, give people the lowest role they need (viewer, editor), and deactivate accounts of people who leave.
- Back up the database together with its encryption key (`<db>.key` or `FERRO_ENCRYPTION_KEY`); without the key, saved credentials cannot be decrypted.
- Treat SQL in the Postgres step and URLs in the HTTP step as code: do not insert untrusted input into them directly.
