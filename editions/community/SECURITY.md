# Security policy

Please do **not** report security problems in public issues.

Use GitHub's private reporting instead: open the **Security** tab of this repository and click **Report a vulnerability**. Include what you found, how to reproduce it, and the version (`/api/health`).

You will get a reply as soon as possible; fixes are released as a new version and credited to you unless you prefer otherwise.

## Running Ferroflow safely

- Ferroflow has no user accounts yet. Do not expose the editor (port 7878) to the internet without a reverse proxy with authentication, a VPN, or a firewall. Only the `/webhook/...` paths need to be public.
- Back up the database together with its encryption key (`<db>.key` or `FERRO_ENCRYPTION_KEY`); without the key, saved credentials cannot be decrypted.
- Treat SQL in the Postgres step and URLs in the HTTP step as code: do not insert untrusted input into them directly.
