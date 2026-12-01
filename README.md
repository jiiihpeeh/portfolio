# jiiihpeeh — portfolio

A bilingual (Finnish / English) developer portfolio with a built-in CMS, built as a
single Rust project. Server-rendered Leptos pages are hydrated in the browser, and
projects are pulled from both [GitHub](https://github.com/jiiihpeeh) and
[GitLab](https://gitlab.com/jiiihpeeh).

![Finnish home page](docs/screenshot-hero-fi.png)

## Features

- **SSR + hydration** — every page is rendered on the server for fast first paint and
  SEO, then hydrated with Leptos/WASM for filters and the CMS.
- **Finnish and English** — full UI and content localisation, `Accept-Language`
  detection, a remembered cookie, and `?lang=fi|en` overrides.
- **Built-in CMS** at `/admin` — create, edit, delete, publish, feature and reorder
  projects; edit hero/about/contact/meta copy; change the password.
- **Two platforms** — GitHub and GitLab are first-class project sources with their own
  labels and filters.
- **SQLite** storage with a schema migration for older databases.
- **Argon2id password hashing** and hashed, httpOnly session cookies.
- **One process, no CDN** — Axum serves the API, SSR pages, WASM, CSS, self-hosted
  fonts and the avatar. No third-party runtime requests.
- Responsive dark design with scroll-reveal, marquee, reduced-motion support and
  keyboard focus styles.
- Security headers, input validation, escaped CMS content, and SPA-free cache rules.

## Stack

| Layer | Technology |
| --- | --- |
| Frontend | [Leptos](https://leptos.dev) 0.8 (SSR + hydrate), Rust → WASM |
| Build | [Trunk](https://trunkrs.dev) 0.22 |
| Backend | [Axum](https://github.com/tokio-rs/axum) 0.8, Tokio |
| Data | SQLite via `rusqlite` (WAL mode), JSON copy for site content |
| Auth | Argon2id, SHA-256-hashed session tokens, httpOnly cookies |
| Styling | Hand-written CSS, self-hosted Space Grotesk / Inter / JetBrains Mono |

## Quick start

Requirements: Rust (stable), the `wasm32-unknown-unknown` target, and Trunk.

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked

cp .env.example .env   # optional: set ADMIN_PASSWORD here
make build-web
cargo run -p portfolio-server
```

Open <http://localhost:3000>. The admin is at <http://localhost:3000/admin>.
The server loads `.env` automatically if present; exported environment variables take
precedence in your shell.

If `ADMIN_PASSWORD` is omitted on the **first run**, a random 24-character password is
generated and printed to the server log. A supplied password must be 12–1024 characters.
The account is only created once; use the Account tab in `/admin` to change the password
later.

### Development

```bash
# terminal 1 — rebuilds the WASM/CSS bundle on change
make dev-web

# terminal 2 — serves SSR pages and the API
ADMIN_PASSWORD=dev-password-123 make dev-server
```

`trunk watch` writes to `frontend/dist`; the Axum server serves that directory. Restart
the server after changing Rust code that runs on the server (including the frontend's
SSR build). Refresh the browser after frontend changes.

### Production build

```bash
make build
STATIC_DIR=frontend/dist ADMIN_PASSWORD='a-long-password' ./target/release/portfolio-server
```

`make build` runs `trunk build --release` and `cargo build --release -p portfolio-server`.

## Configuration

| Variable | Default | Description |
| --- | --- | --- |
| `PORT` | `3000` | HTTP port |
| `DATABASE_PATH` | `data/portfolio.db` | SQLite file; the parent directory is created |
| `STATIC_DIR` | `frontend/dist` | Trunk output served by Axum |
| `ADMIN_USERNAME` | `admin` | Used only when creating the first account |
| `ADMIN_PASSWORD` | generated | Used only when creating the first account; 12–1024 characters |
| `COOKIE_SECURE` | `0` | Set to `1` when the site is served over HTTPS |
| `RUST_LOG` | `info,tower_http=info` | Tracing filter |

## The CMS

Sign in at `/admin`.

- **Projects** — all fields are editable in both languages: name, year, language,
  summary (EN/FI), topics, repository URL, homepage, stars, source (GitHub/GitLab),
  kind (original/fork), published and featured. Reorder with the arrow buttons.
- **Site copy** — display name, handle, GitHub/GitLab URLs, repository count, start
  year, role, headline, intro, about, availability, now, contact and meta title/description.
- **Account** — change the password (all sessions are invalidated and a fresh one is
  issued).

Public pages are rendered per request with `Cache-Control: no-cache`, so CMS changes
appear on the next reload. Admin HTML is `no-store` and `noindex,nofollow`.

The seed content lives in [`shared/src/seed.rs`](shared/src/seed.rs). It is inserted
only when the database is empty; after that, the database is the source of truth.

### API

Public:

```
GET  /api/health
GET  /api/projects
GET  /api/site
```

Authenticated (session cookie from `POST /api/admin/login`):

```
POST   /api/admin/login
POST   /api/admin/logout
GET    /api/admin/session
PUT    /api/admin/password
GET    /api/admin/projects
POST   /api/admin/projects
PUT    /api/admin/projects/{id}
DELETE /api/admin/projects/{id}
PUT    /api/admin/order
GET    /api/admin/site
PUT    /api/admin/site
```

## Localisation

- Finnish is the fallback. An English `Accept-Language` preference switches to English.
- The manual `FI`/`EN` switch writes a `lang` cookie and updates `?lang=` without a reload.
- Server rendering resolves language in this order: query parameter → cookie →
  `Accept-Language` → Finnish.
- `<html lang>`, `<title>`, description, Open Graph and Twitter meta are localised
  on the server.
- UI strings live in [`frontend/src/i18n.rs`](frontend/src/i18n.rs); editorial copy
  and project summaries are stored in both languages in SQLite.

## Architecture

```
                 ┌──────────────────────────────┐
HTTP request ───▶│ Axum                          │
                 │  /api/*  → JSON + SQLite      │
                 │  /       → SSR shell + page   │──▶ SQLite (WAL)
                 │  /admin  → SSR CMS/login      │
                 │  assets  → dist (WASM, CSS…)  │
                 └───────────────┬──────────────┘
                                 │ HTML + bootstrap JSON
                                 ▼
                    Leptos hydrate_body(App)
```

- The `frontend` crate is compiled twice: with `ssr` for the server and with `hydrate`
  for WASM via Trunk. `Trunk.toml` disables default features and enables `hydrate`.
- The server embeds a `Bootstrap` payload (page, language, site copy, projects, admin
  session) in a JSON script tag; the hydration entry reads exactly the same payload so
  the first client render matches the server markup.
- There is no client router. `/` and `/admin` are real server routes; links between
  them are normal navigations.
- Server-side mutations use the JSON API; public content is read directly from
  SQLite during SSR.

## Project layout

```
Cargo.toml             workspace (default member: server)
shared/                models, validation, seed content
server/                Axum app, SSR handlers, SQLite, auth, API
frontend/              Leptos components, i18n, admin UI, CSS, assets
  src/app.rs           root, contexts, bootstrap
  src/ssr.rs           server shell + document meta
  src/hydrate.rs       WASM entry point
  src/home.rs          public site
  src/admin.rs         built-in CMS
  style/main.css       design system
  assets/              fonts, avatar, favicon
docs/                  screenshots
data/                  runtime SQLite database (gitignored)
Makefile, Dockerfile
```

## Security notes

- Passwords are hashed with **Argon2id** (default parameters). Sessions are 256-bit
  random tokens stored as SHA-256 hashes; the raw token only exists in the cookie.
- Session cookie: `HttpOnly; SameSite=Strict; Path=/; Max-Age=604800`, plus `Secure`
  when `COOKIE_SECURE=1`.
- Login failures are delayed and login/password-change Argon2 work is bounded to a small
  concurrency window. There is a single editor account by design.
- Admin mutations require the session cookie. The API is same-origin and sends no
  CORS headers; JSON-only requests plus `SameSite=Strict` mitigate CSRF.
- CMS content is rendered as text by Leptos, and bootstrap JSON escapes `<`, `>`, `&`,
  U+2028 and U+2029 so it cannot terminate the script tag. A runtime probe with an XSS
  payload confirmed escaping in body text, meta tags and bootstrap data.
- CSP hashes the inline hydration module (`'sha256-…'`) instead of allowing
  `script-src 'unsafe-inline'`. `style-src` still needs inline styles for dynamic color
  dots. COOP, CORP, HSTS (when secure) and standard hardening headers are set.
- The SQLite directory is created `0700` and the DB/WAL/SHM files are `0600` on Unix.
- The Docker runtime uses an unprivileged UID; bind-mounted `/data` must be writable by
  that user (named volumes inherit the image ownership).
- `cargo audit`: **no known vulnerabilities**; one unmaintained transitive `paste`
  warning via Leptos. See [AUDIT.md](AUDIT.md) for the full security and accessibility
  report, including residual risks.

For production: serve behind HTTPS, set `COOKIE_SECURE=1`, use a strong
`ADMIN_PASSWORD` on first boot, add per-IP rate limiting at the reverse proxy, and back
up the SQLite file.

## Docker

```bash
docker build -t jiiihpeeh-portfolio .

docker run --rm -p 3000:3000 \
  -v portfolio-data:/data \
  -e ADMIN_PASSWORD='a-long-password' \
  -e COOKIE_SECURE=1 \
  jiiihpeeh-portfolio
```

The image builds the WASM bundle with Trunk (which downloads wasm-bindgen and wasm-opt
during the build), compiles the server, and serves everything from one process. The
runtime image uses an unprivileged user (UID 10001); the SQLite database lives in the
`/data` volume.

For a bind mount, ensure the container user can write to the directory
(`chown -R 10001:10001 ./data`). Named volumes inherit the correct ownership from the
image. If you do not terminate TLS at a reverse proxy, leave `COOKIE_SECURE=0` for local
HTTP.

## Tests

```bash
cargo test --workspace
```

Covers seeding, project CRUD/reordering, Argon2 login, session invalidation, password
changes, language detection, API authentication, the SSR document and bootstrap
escaping. The UI has been exercised with headless Chrome for hydration, language
persistence, GitLab filtering, mobile navigation and a create/edit/delete CMS flow.

See [AUDIT.md](AUDIT.md) for the security/accessibility findings, fixes and residual
risks.

## Screenshots

| English home | CMS editor |
| --- | --- |
| ![English home](docs/screenshot-hero-en.png) | ![CMS editor](docs/screenshot-admin-editor.png) |

| Mobile | GitLab archive |
| --- | --- |
| ![Mobile](docs/screenshot-mobile-hero.png) | ![GitLab archive](docs/screenshot-archive-gitlab.png) |

Full-page captures: [Finnish](docs/screenshot-home-fi.png) ·
[English](docs/screenshot-home-en.png) · [Mobile](docs/screenshot-mobile-fi.png).

## Notes and limitations

- Site copy is stored as one JSON document; projects use relational columns.
- No image uploads: the avatar is a local asset and project cards are text-first.
- No automatic GitHub/GitLab synchronisation; the seed is curated and the CMS is the
  editing surface. Adding a sync job would be a natural next step.
- The project is intentionally a one-editor CMS. Multi-user roles would need another
  table and permission checks.
