# 03 — Stack and versions

**Policy.** UI is the CalTraining SPA **architecture** (Vite, React Router,
Tailwind, shadcn, TanStack Query) at **current production-stable** versions
([ADR-0035](./adr/0035-caltrain-frontend-not-mantine.md)). Never pin
CalTraining's lockfile. Kernel substrate is Axum + SeaORM (ADR-0034).
No canary, nightly, or beta tags.

**Verified on 2026-11-29** (web/kernel) and **2026-12-04** (SeaORM 2 / CalTraining Vite)
against crates.io, npm, and the Rust stable
channel. Use these as the **minimum** versions in `Cargo.toml` and
`package.json`. At the `v2.0.0-alpha` cut, record the
exact resolved versions in "Locked at freeze" below.

Anything not listed here needs an ADR before it is added.

## Kernel — Rust

| Crate | Version | Use |
|-------|---------|-----|
| Rust toolchain | **1.100.1** stable, edition **2024** | `rust-toolchain.toml` → `channel = "stable"` |
| `tokio` | 1.54 | runtime (`full` features in bin, minimal in libs) |
| `axum` | 0.8.9 | HTTP router |
| `axum-extra` | 0.12 | cookies (`CookieJar`), typed headers |
| `tower` | 0.5 | middleware |
| `tower-http` | 0.7 | trace, request-id, CORS, compression, timeouts |
| `sea-orm` | **2.0** | ORM (SQLAlchemy analogue; Postgres). Entities, relations, ActiveModel. [ADR-0034](./adr/0034-axum-seaorm-substrate.md) |
| `sea-orm-migration` | **2.0** | Alembic analogue; used by `orbiteusd migrate` |
| `sqlx` | 0.9 | Driver under SeaORM; raw SQL / `COPY` / bulk upsert only. Features: `runtime-tokio`, `tls-rustls` (0.9 dropped `runtime-tokio-rustls`). rustls provider = **aws-lc-rs** when TLS to Postgres is used (PQC not required on compose network). |
| `redis` | 1.8 | async + `connection-manager` |
| `serde` / `serde_json` | 1.0 | JSON |
| `toml` | 1.2 | module files |
| `uuid` | 1.29 | features `v7`, `serde` |
| `time` | 0.3 | timestamps (`serde`, `formatting`, `parsing`) |
| `thiserror` | 2.0 | library errors |
| `anyhow` | 1.0 | `orbiteusd` main only |
| `tracing` / `tracing-subscriber` | 0.1 / 0.3 | logs (`json`, `env-filter`) |
| `jsonwebtoken` | 12 | JWT HS256 (`rust_crypto`, no AWS-LC). Symmetric; not a PQC KEM |
| `rustls` | **≥ 0.23.27** | TLS via `reqwest` / `lettre` / sqlx. **aws-lc-rs** provider, `prefer-post-quantum` (hybrid `X25519MLKEM768`). Never rustls `ring` ([45](./45-pqc.md), ADR-0040) |
| `argon2` | 0.6 | password + recovery code hashing |
| `bcrypt` | 0.19 | **verify only** legacy 1.x hashes |
| `totp-rs` | 6 | TOTP |
| `aes-gcm` | 0.11 | secrets at rest |
| `sha2` / `hmac` | 0.11 / 0.13 | token and file hashes; webhook HMAC-SHA256 |
| `rand` | 0.10 | token generation (OS RNG) |
| `base64` | 0.23 | token encoding |
| `secrecy` | 0.10 | secret wrappers |
| `jsonschema` | 0.63 | validate action input/output |
| `schemars` | 1.2 | schemas for static types (optional) |
| `utoipa` / `utoipa-axum` | 6.0 / 0.3 | OpenAPI static part |
| `rmcp` | 3.12 | MCP server (`server`, `transport-streamable-http-server`) |
| `reqwest` | 0.13 | connectors (`rustls` → aws-lc-rs, **not** `ring`; `json`, `query`) |
| `async-trait` | 0.1 | `Connector` trait objects |
| `dashmap` | 6.2 | role cache |
| `lettre` | 0.11 | SMTP (`tokio1-rustls-tls`, `builder`; same aws-lc-rs rustls, not ring) |
| `prometheus` | 0.14 | `/metrics` |
| `opentelemetry` (+ `-otlp`, `tracing-opentelemetry`) | 0.33 | optional tracing export |
| `clap` | 4.6 | CLI (`derive`) |
| `dotenvy` | 0.15 | `.env` in development only |
| `futures` | 0.3 | stream utilities |
| `pgvector` | 0.4 | `vector` type for sqlx (knowledge layer) |
| `pdf-extract` | 0.12 | PDF text extraction (knowledge layer) |
| `html2text` | 0.17 | HTML → text (knowledge layer) |
| `openidconnect` | 4.1 | OIDC single sign-on |
| `croner` | 5.0 | cron expressions for schedules and scheduled agents |

Compatibility check at freeze: `rmcp`, `utoipa-axum`, and `axum-extra` must
resolve to the **same** `axum` major/minor as `orbiteusd`. If they do not,
pin `axum` to the highest version all three support and record it below.

## Web — CalTraining Vite SPA

Host is **Vite + React Router**, not Next.js
([ADR-0035](./adr/0035-caltrain-frontend-not-mantine.md)).
CalTraining lockfile versions are **not** used.

| Package | CalTraining 1.0.173 (do **not** pin) | 2.0 version (lockfile) |
|---------|--------------------------------------|-------------|
| `vite` | 5.4 | **7.2.6** |
| `@vitejs/plugin-react` | 4.3 | **5.1.1** |
| `react` / `react-dom` | 18.3 | **19.2.1** |
| `react-router` | `react-router-dom` 6.26 | **7.12.0** (`react-router` package) |
| `tailwindcss` + `@tailwindcss/vite` | 3.4 | **4.1.17** |
| `shadcn` (CLI) | — | components copied; Radix packages pinned in `package.json` |
| Radix (via shadcn) | 1.x | `@radix-ui/react-dialog` **1.1.15** (and sibling pins) |
| `lucide-react` | 0.451 | **0.562.0** |
| `@tanstack/react-query` | 5.59 | **5.108.0** |
| `@tanstack/react-table` | — | **8.21.3** |
| `@tanstack/react-virtual` | — | not installed (no kanban) |
| `@dnd-kit/core` / `@dnd-kit/sortable` | — | not installed (no kanban) |
| `cmdk` | 1.0 (CalTraining) | Command palette in SPA (no extra cmdk pin) |
| `recharts` | — | **2.15.4** (F10 `orbiteus-chart` fences, [ADR-0041](./adr/0041-recharts-agent-charts.md)) |
| Node.js | — | active LTS |
| `react-hook-form` | 7.53 | **7.71.1** |
| `@hookform/resolvers` | 3.9 | **7.0.0** |
| `zod` | 3.23 | **4.1.13** |
| `openapi-fetch` | 0.12 | **0.17.0** |
| `openapi-typescript` | 7.4 | **7.10.1** |
| `i18next` / `react-i18next` | 23 / 15 | **27.2.0 / 16.5.3** |
| `sonner` | 1.5 | **2.0.7** |
| `typescript` | 5.6 | **5.9.3** |
| `vitest` | 2.1 | **4.0.15** |
| `@testing-library/react` | 16.0 | **16.3.0** |
| `jsdom` | 25 | **27.2.0** |
| `@playwright/test` | — | **1.57.0** |
| `eslint` / `typescript-eslint` / `eslint-plugin-react-hooks` | 9 / 8 / 5 | **9.39.1 / 8.48.1 / 7.0.1** |
| `pnpm` | 9.0 | **9.15.9** |

**Not used on 2.0:** Python, FastAPI, Next.js, `@mantine/*`,
`@tabler/icons-react`, `axios`, JSON views, generic ORM forms.
`zustand` only if a CalTraining-style auth/nav store is needed (ADR).
`workbox`/PWA, SAML, and SCIM are not in v2.0.0. FullCalendar only when a calendar screen is specified.

## Data and infrastructure

| Component | Version |
|-----------|---------|
| PostgreSQL | **16**, image `pgvector/pgvector:pg16` |
| Redis | **7.2** (BSD-3) image `redis:7.2-alpine`, or Valkey — [42](./42-licenses.md). Do not float `redis:7` onto 7.4+ RSALv2 without a legal decision. |
| nginx | `nginx:1.30-alpine` (Alpine 3.24 / OpenSSL ≥ 3.5, hybrid `X25519MLKEM768` — [45](./45-pqc.md)) |
| Base image `orbiteusd` | `gcr.io/distroless/cc-debian12` (non-root) |
| Base image `orbiteus-web` | nginx serving Vite `dist/` |
| Docker Compose | v2 |

## Licenses

MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0; MPL-2.0 only file-level.
No GPL/AGPL/LGPL. Inventory and “sell as ours” rules:
[42-licenses.md](./42-licenses.md). Enforce with `cargo deny check licenses`
and the Node license script. Pin Redis **7.2** or Valkey at T24 unless
legal accepts RSALv2 on `redis:7`.

## Locked at freeze

| Artifact | Version | Date |
|----------|---------|------|
| Rust stable | 1.100.1 | 2026-12-07 |
| Workspace `orbiteusd` | **2.0.0-alpha.1** (`CHANGELOG`) | 2026-12-08 |
| `axum` (one version; `utoipa-axum` 0.3 + `axum-extra` 0.12 + `rmcp` 3.12) | 0.8.9 | 2026-12-07 |
| `sqlx` | 0.9 | 2026-12-07 |
| `sea-orm` | 2.0 | 2026-12-07 |
| `rustls` provider | aws-lc-rs (CI `cargo tree -e features -p rustls` must not list `ring`) | 2026-12-07 |
| Postgres image | `pgvector/pgvector:pg16` | 2026-12-07 |
| Redis image | `redis:7.2-alpine` | 2026-12-07 |
| nginx image | `nginx:1.30-alpine` (OpenSSL ≥ 3.5, TLS 1.3 + `X25519MLKEM768`) | 2026-12-07 |
| `orbiteusd` base | `gcr.io/distroless/cc-debian12:nonroot` | 2026-12-07 |
| pnpm / Vite SPA | pnpm 9.15.9, Vite 7.2.6, React 19.2.1 (matches `orbiteus-web/package.json`) | 2026-12-07 |
| `Cargo.lock` / `orbiteus-web/pnpm-lock.yaml` | committed lockfiles | 2026-12-07 |
