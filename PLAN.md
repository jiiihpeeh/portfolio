# jiiihpeeh — portfolio plan

A bilingual (Finnish / English) developer portfolio with a built-in CMS, built as a
single Rust project. Leptos renders server-side and hydrates in the browser; Axum
serves the API, pages and WASM assets; SQLite stores the content.

## Decisions

| Area | Choice |
| --- | --- |
| Rendering | Leptos 0.8 SSR + hydration, Trunk for the WASM bundle |
| CMS scope | Projects **and** editorial site copy (hero, about, contact, meta) |
| Default language | Finnish, with `Accept-Language` detection and a remembered cookie |
| Storage | Local SQLite (`data/portfolio.db`) or Turso/libSQL; idempotent schema upgrades |
| Auth | Argon2id password, hashed session tokens, httpOnly cookie (7 days) |
| Project sources | GitHub and GitLab, both first-class with CMS editing, filters and repo metadata import |
| Identity | Handle only (`jiiihpeeh`), GitHub + GitLab links — no invented personal facts |
| Deployment | One Axum binary + `frontend/dist`, local DB or Turso, Dockerfile included |

## Architecture

```
HTTP request
  ├── /api/*   → Axum JSON API ───────────────┐
  ├── /        → SSR home page + bootstrap    │
  ├── /admin   → SSR CMS/login + bootstrap    ├──▶ SQLite (local) / Turso (libSQL)
  └── assets   → dist: WASM, CSS, fonts, img  │
                                             ─┘
                       │ HTML
                       ▼
            Leptos hydrate_body(App)
```

- `frontend` compiles with `ssr` for the server and `hydrate` (via Trunk) for WASM.
- The server embeds a `Bootstrap` JSON payload (page, language, site copy, projects,
  admin session) in the document. Hydration reads the same payload, so markup matches.
- No client router: `/` and `/admin` are real SSR routes; links between them navigate.
- Public content is loaded directly from SQLite/Turso during SSR, not through the public API.
- Admin mutations go through the authenticated JSON API; the public pages re-render from
  SQLite on the next request with `Cache-Control: no-cache`.

## Content model

`Project` — id/slug, name, year, language, localized summary `{en, fi}`, topics, repo
URL, homepage, stars, featured, published, kind (original/fork), source (GitHub/GitLab),
sort order.

`SiteContent` — display name, handle, GitHub/GitLab URLs, repo count, since year,
localized role, headline, intro, about, availability, now, contact, meta title and
description.

Tables: `projects`, `site`, `users`, `sessions` in local SQLite or Turso/libSQL. Seed
content lives in `shared/src/seed.rs` and is inserted only when the database is empty.
v1 databases are migrated by adding the `source` column; missing `gitlab_url`
deserialises to a default. One short-lived libSQL connection is opened per operation so
remote streams cannot go stale.

## Public site

1. Hero — big type, availability, terminal card, stats
2. Language marquee
3. Selected work — six featured cards in a 7/5 bento rhythm
4. Archive — filter by language and platform (GitHub/GitLab)
5. About — duotone avatar, bio, "now"
6. Toolbox — languages / systems / tools
7. Contact — GitHub, GitLab and work links
8. Footer — source links, CMS link, language switch

## CMS

- `/admin` login with username + password
- Projects tab: create, edit, delete, publish/unpublish, feature, reorder, source field
- Repo import: GitHub/GitLab metadata into an unpublished, reviewable draft
- Site copy tab: edit every localized editorial field
- Account tab: change password (invalidates all sessions)
- Bilingual admin UI
- First run prints generated credentials when `ADMIN_PASSWORD` is not set

## API

```
GET    /api/health
GET    /api/projects
GET    /api/site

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
POST   /api/admin/repo-preview
```

## Localization

- Typed Rust string tables; no client-side i18n dependency
- Server language order: `?lang=` → `lang` cookie → `Accept-Language` → Finnish
- Switch writes the cookie and `?lang=` via `history.replaceState`; no reload
- `<html lang>`, title, description and social meta are localised server-side
- Projects and site copy store both languages in SQLite

## Security

- Argon2id password hashing with per-user salts
- 256-bit session tokens stored SHA-256 hashed; 7-day expiry
- httpOnly, SameSite=Strict cookies; `Secure` via `COOKIE_SECURE=1`
- Same-origin JSON API, no CORS, CSP and standard hardening headers
- Repo importer restricted to fixed GitHub/GitLab hosts; provider tokens stay server-side
- Turso auth token comes from env; remote libSQL transport advisories are documented in
  `AUDIT.md`
- Login failure delay; single-editor model by design
- CMS text rendered as text; bootstrap JSON escapes script-terminating sequences

## Verification

- `cargo test --workspace` — seeding, CRUD, reorder, auth, sessions, repo path
  sanitisation, v1 migration, language detection, SSR meta, bootstrap escaping
- Local libSQL plus a Turso-compatible remote endpoint: migrations, seed, login,
  sessions, writes, transaction and idle reconnect
- `trunk build --release` and a production Axum run
- Headless Chrome: hydration, FI→EN persistence, GitLab filter, mobile menu, admin
  login, project create/delete, site copy tab, no console errors
- Screenshots in `docs/`

## Deliverables

`shared/`, `server/`, `frontend/`, `Makefile`, `Dockerfile`, `.env.example`,
`README.md`, screenshots in `docs/`.
