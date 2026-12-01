# Security and style audit

Date: 2026-12-01 · Scope: `jiiihpeeh/portfolio` (Axum SSR server, Leptos/WASM frontend,
local SQLite or Turso/libSQL CMS, GitHub/GitLab repo importer, Docker image).

## Method

- Manual threat-model and code review of auth, sessions, cookies, admin API, static
  serving, SSR escaping, CSP, input validation, Docker and database permissions.
- Runtime probes against a release build (headers, traversal, XSS, SQLi, CORS, cookies,
  logout, short-password startup).
- `cargo audit` (RustSec advisory database, 392 dependencies).
- axe-core WCAG 2.1 A/AA scans on FI/EN home, mobile home, admin login and dashboard.
- Responsive layout/focus checks at 320–1440 px and the admin editor at 390 px.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  wasm32 clippy, `cargo test --workspace`, `trunk build --release`, Docker build/run.

## Security findings

| ID | Severity | Finding | Status |
| --- | --- | --- | --- |
| SEC-01 | Medium | CSP allowed `script-src 'unsafe-inline'` for the inline Trunk hydration loader. | **Fixed** — exact SHA-256 hash of the inline module instead. `unsafe-inline` remains only for styles (many inline style attributes). |
| SEC-02 | Medium | First-run `ADMIN_PASSWORD` accepted any length, including very weak values. | **Fixed** — requires 12–1024 characters; generated password is 24 chars. Change-password uses the same 12-char minimum. |
| SEC-03 | Medium | Unbounded concurrent Argon2 login attempts could exhaust CPU. | **Mitigated** — login/password-change work is bounded by a 2–4 permit semaphore plus existing failure delay. **Residual:** add per-IP rate limiting at a reverse proxy for an internet-facing deployment. |
| SEC-04 | Low | Local libSQL/SQLite files use default umask permissions; they contain password/session hashes. | **Fixed** — database directory created by the app is `0700`; DB/WAL/SHM files are `0600`. Existing shared parent directories are never chmodded. Remote Turso mode does not touch local files. |
| SEC-05 | Low | No HSTS header. | **Fixed** — `Strict-Transport-Security: max-age=31536000` when `COOKIE_SECURE=1`. |
| SEC-06 | Low | `ServeDir` fallback could expose dotfiles (e.g. `.trunk-lock`) or encoded traversal attempts. | **Fixed** — dot segments, `%2e`, `%2f`, `%5c` and `/index.html` are rejected before serving. `ServeDir` remains the second layer. |
| SEC-07 | Low | Container ran as root. | **Fixed** — runtime runs as UID 10001 with `/data` owned by the app user. Bind mounts need matching ownership. |
| SEC-08 | Low | Missing some modern isolation headers. | **Fixed** — added COOP, CORP and `X-Permitted-Cross-Domain-Policies`. |
| SEC-09 | Low | Login username had no length cap; over-long usernames reached the DB lookup. | **Fixed** — 200-char login cap; first-run username capped at 80. |
| SEC-10 | Info | `cargo audit`: 392 dependencies, 8 upstream advisories and 2 unmaintained warnings. All 8 vulnerabilities are confined to the libSQL remote transport (SEC-11); the 2 warnings are `paste 1.0.15` (Leptos) and `rustls-pemfile 2.2.0`. | Accepted/monitor — no request-path use; local database mode does not exercise the libSQL HTTP/TLS code, but the crates are linked. |
| SEC-11 | Medium | Turso remote mode adds libSQL 0.10's legacy HTTP/TLS stack: 8 upstream advisories (h2 0.3, rustls 0.22, rustls-webpki 0.102). | **Accepted with mitigation** — only exercised when `TURSO_DATABASE_URL` is set; connects to an operator-configured Turso endpoint over TLS, no TLS session debug logging. The crates are linked in local builds but the transport is unused. Upgrade blocked until libSQL updates its HTTP stack; `turso_serverless` is the clean long-term driver. |
| SEC-12 | Medium | CMS repo importer could be abused for SSRF or token leakage if it accepted arbitrary URLs. | **Fixed/verified** — admin-only, fixed `api.github.com`/`gitlab.com` hosts, strict owner/repo path allow-list, server-side tokens, no redirects to arbitrary hosts. |
| SEC-13 | Low | Turso remote path was validated against an open-source libSQL server, not a live Turso Cloud database. | **Documented** — protocol/client path, migrations, seed, login, transactions and reconnect were exercised locally; Turso Cloud should be smoke-tested with the deployment credentials. |

### Verified controls

- Argon2id password hashing; 256-bit random session tokens stored only as SHA-256 hashes.
- Session cookie `HttpOnly; SameSite=Strict; Path=/; Max-Age=604800` (+ `Secure` with
  `COOKIE_SECURE=1`). Logout invalidates the server-side session (verified 401 after).
- Admin API requires the session cookie; no CORS headers; JSON-only mutations plus
  `SameSite=Strict` provide CSRF protection for this same-origin single-editor app.
- XSS payload in CMS copy was escaped in visible body text, meta description and the
  bootstrap JSON (`&lt;`, `\u003c`) — no raw `<img>`/`</script>` was present. CSP hash
  also blocked the audit's own inline axe injection.
- SQL injection attempt in a project id returned 404; all queries are parameterized.
- Literal and encoded path traversal attempts (`..`, `%2e%2e`, `%2f`, dotfiles) returned 404.
- Local mode and a remote libSQL server were exercised end-to-end: migrations, seed,
  admin login, sessions, create/delete, reorder transaction and reconnect after stream
  expiry.
- Repo importer previews were exercised for both `tokio-rs/axum` (GitHub) and
  `jiiihpeeh/svgoo` (GitLab). Path allow-listing rejects unknown hosts, traversal,
  query strings and malformed GitHub paths.
- No secrets, `.env`, database or real credentials in the repository. Test passwords are
  synthetic fixtures. Commits use the GitHub noreply identity.

### Residual security risks

- No built-in per-IP login rate limiting or account lockout; put the app behind a reverse
  proxy with request limits/fail2ban, or add a distributed limiter for multi-instance use.
- Single admin account, no MFA. Adding WebAuthn/TOTP would be the next hardening step.
- `COOKIE_SECURE` defaults to `0` for localhost development and the server logs a warning
  at startup. Production deployments must set `COOKIE_SECURE=1` behind HTTPS.
- CSRF protection relies on `SameSite=Strict` plus a JSON-only same-origin API rather than
  a synchronizer token. Add a CSRF token for defense-in-depth if the admin origin ever
  expands or the cookie policy changes.
- Sessions use a fixed seven-day lifetime with no idle timeout; consider a shorter idle
  window or re-authentication for sensitive CMS actions.
- Style-src still allows inline styles; moving dynamic colors to classes would allow a
  stricter style CSP.
- No admin audit log. A `last_login`/action log would help incident response.
- Docker base images are tag-pinned, not digest-pinned; Trunk downloads its tools during
  build. Pin digests and vendor tool checksums for a hardened supply chain.
- The generated first-run password is printed to stdout once; protect/rotate log access.
- Turso remote depends on libSQL 0.10's legacy TLS/H2 stack (SEC-11). The vulnerable
  crates are not on the local-mode request path, but they are linked into the binary.
  Plan a migration to `turso_serverless` when it fits your Turso database engine, or
  accept the remote-only risk with a trusted endpoint.
- The repo importer relies on provider rate limits; configure `GITHUB_TOKEN` /
  `GITLAB_TOKEN` for private repositories or higher quotas. There is no bulk sync.

## Style and accessibility findings

Axe-core (WCAG 2.1 A/AA) before fixes:

| Page | Color-contrast nodes | Accessible-name mismatches |
| --- | --- | --- |
| Home FI desktop | 58 | 31 |
| Home EN desktop | 58 | 31 |
| Home mobile | 58 | 31 |
| Admin login | 0 | 1 |
| Admin dashboard | 94 | 1 |

Root causes and fixes:

- `--faint` (`#646b77`) measured 3.34–3.73:1 on several backgrounds. Changed to
  `#7a828f`, which measures 4.63–5.17:1 across the used surfaces; small labels were also
  raised from 8–9 px to 9–10 px.
- Redundant `aria-label` values overrode visible brand/project text, causing
  label-in-name mismatches. Removed; accessible names now come from visible content.
- Added localized skip links and a visible-on-focus skip target; added a single admin
  `<h1>`; localised Primary/Footer navigation labels; added `role="alert"` to form errors;
  named login/password fields; added the 12-character password hint; localised the notice
  dismiss label.
- Collapsed mobile navigation is now `visibility: hidden` (not just clipped) so its links
  are not keyboard-focusable. The mobile nav is a `<nav>` landmark.
- Added `:focus-visible` styling and localized landmarks.

After the fixes, axe-core reports **0 violations** on all five scans. The remaining
“incomplete” items are manual-review cases: 1–2 color-contrast nodes over gradients and
the icon-only admin reorder/star buttons (glyphs are `aria-hidden`; each button has a
localized `aria-label`). The admin dashboard and open repo-import dialog were also
scanned with 0 violations. Responsive checks at 320/360/390/768/1024/1440 px show no
horizontal overflow; the 390 px admin modal fits with a single h1 and 29 rows.

### Residual style/accessibility notes

- The admin project modal does not trap focus or close on Escape. It is a low-traffic,
  authenticated surface; adding a focus trap is a worthwhile follow-up.
- Project-card links intentionally expose a long accessible name (name, summary, tags);
  this is descriptive rather than a violation.
- External links open in a new tab without an explicit “opens in a new tab” announcement.
- Motion respects `prefers-reduced-motion`; the marquee pauses on hover and is decorative.

## Verification snapshot

- `cargo test --workspace`: **20 passed**.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- wasm32 hydrate clippy: clean.
- `trunk build --release`: success (1.8 MB WASM, served Brotli-compressed).
- Release server: secure headers, CSP hash, 700/600 local DB permissions, HSTS and Secure
  cookie when configured, short-password startup rejected.
- Docker build/run: validated in local-volume mode and Turso-compatible remote mode;
  runtime UID 10001, `/data` `0700` and DB files `0600`; `/` + `/api/health` returned 200
  in both modes.
- Turso-compatible remote endpoint: schema/seed/login/session/create/delete/reorder and
  idle-stream reconnect all verified.
- `cargo audit`: 392 dependencies scanned; 8 advisories, all in the libSQL remote
  transport (SEC-11), plus 2 unmaintained-crate warnings (`paste`, `rustls-pemfile`).
  Local database mode does not exercise the affected remote code, but the crates are
  linked. This is the main security tradeoff of direct Turso support.
