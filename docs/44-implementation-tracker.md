# 44 — Implementation tracker (100% of 2.0.0)

**This is the board.** Specs stay in 00–45 and ADRs 0025–0040. Cards stay
in [32](./32-implementation-plan.md). **Here** we mark work **done**.

How to tick:

1. Implement on GitLab **`orbiteus-2-0`** (private). One atomic ID ≈ one
   MR unless the ID says otherwise.
2. Change `- [ ]` → `- [x]` in the **same MR** as the code. Add `!N` (MR
   iid) after the item.
3. Do not tick without the card’s **acceptance** in [32](./32-implementation-plan.md)
   and tests in [30](./30-testing.md).
4. Order: dependencies in 32. Do not start a card whose `Depends on` is
   open.
5. **Docker is how we run it.** No “install Postgres on the laptop” as
   the happy path. Compose first; images later (T24).

Greenfield ([41](./41-build-methodology.md)): do not copy `backend/` or
`admin-ui/`. Core workplace ([43](./43-core-ship-set.md)) is required at
GA.

Legend: **D** = Docker/stitch · **K** = kernel core · **W** = SPA ·
**M** = module · **G** = git/CI/docs.

Progress: count `[x]` / total `[ ]` in this file before a release cut.

---

## D0 — Repo and Docker (day 0)

- [x] **D0.1** GitLab project `orbiteus-2-0` private; default branch `main` — https://git.cosmonauts.dev/pyerp/orbiteus-2-0
- [x] **D0.2** `README.md` + `AGENTS.md` → `docs/pre-prompt.md`
- [x] **D0.3** `docker-compose.yml`: `db` (`pgvector/pgvector:pg16`) + `redis` (`redis:7.2-alpine`), healthchecks, named volume `pgdata`; host ports **55432** / **56379** (avoid clash with 1.x)
- [x] **D0.4** `docker-compose.test.yml`: Postgres **5433**, Redis **6380** (CI / `cargo test`)
- [x] **D0.5** `.env.example` (`ORB_*` keys from [16](./16-config-and-env.md), fake secrets)
- [x] **D0.6** `app.toml` demo identity (`name = "Orbiteus"`, `show_engine_badge = true`)
- [x] **D0.7** `.gitignore` (`.env`, `target/`, `node_modules/`, volumes)
- [x] **D0.8** `docker compose up -d` brings db+redis healthy (verified: `pgvector/pgvector:pg16` + `redis:7.2-alpine`)

---

## T00 — Workspace and CI  · spec 14, 15, 30, 42

- [x] **T00.1** `rust-toolchain.toml` channel `stable` (min 1.100) — rustc 1.100.1
- [x] **T00.2** Cargo workspace + `[workspace.dependencies]` from [03](./03-stack-and-versions.md)
- [x] **T00.3** Empty crates from 14 (`lib.rs`, `#![forbid(unsafe_code)]`)
- [x] **T00.4** `crates/test-support`
- [x] **T00.5** `deny.toml` licenses = [42](./42-licenses.md)
- [x] **T00.6** `.gitlab-ci.yml`: `rust-fmt-clippy`, `rust-test` (compose test services), `rust-deny`, `docs`
- [x] **T00.7** `cargo build --workspace` and `cargo clippy -D warnings` in CI
- [x] **T00.8** `cargo tree -e normal -i axum` → one `axum` **0.8.9** (`utoipa-axum` 0.3, `axum-extra` 0.12, `rmcp` 3.12)

---

## T01 — `orbiteus-core`  · spec 13, 16, 29, 40

- [x] **T01.1** `Config::from_env` all `ORB_*`
- [x] **T01.2** Load `app.toml` + env overrides (`ORB_APP_NAME`, slug, badge)
- [x] **T01.3** Production refuses start without identity
- [x] **T01.4** UUIDv7, `Principal`, RFC 3339, RFC 9457 `Problem`
- [x] **T01.5** Unit tests: missing env, bad `ORB_SECRETS_KEY`, identity override

---

## T02 — Store, migrate, kernel DDL  · spec 17, 22

- [x] **T02.1** SeaORM pool from `ORB_DATABASE_URL` (compose `db`)
- [x] **T02.2** Migration runner: checksum, advisory lock, one tx per file
- [x] **T02.3** `0001_kernel.sql` exact [17](./17-data-model.md)
- [x] **T02.4** Audit + outbox + idempotency repos
- [x] **T02.5** Integration tests on compose-test Postgres

---

## T03 — `orbiteusd` binary  · spec 04, 19, 29, 40

- [x] **T03.1** CLI: `init`, `serve`, `migrate`, `check`, `create-tenant`, `list-tenants`, `create-admin`
- [x] **T03.2** `init --name` writes `app.toml`; second run needs `--force`
- [x] **T03.3** Axum: request-id, `/health/live`, `/health/ready`, `/metrics`
- [x] **T03.4** `/api/v2/system/status` engine tiles (no Python, no Next.js)
- [x] **T03.5** Bootstrap tenant/admin from `ORB_BOOTSTRAP_*`
- [x] **T03.6** Compose one-shot `migrate` service (depends_on db healthy)
- [x] **T03.7** Ready 503 if Redis down; 404 problem+json

---

## T04–T07 — Auth  · spec 20, 23

- [x] **T04.1** Login password argon2id; bcrypt verify + rehash
- [x] **T04.2** Cookies `orb_at` / `orb_rt` HttpOnly; `orb_csrf` readable (D23)
- [x] **T04.3** `/auth/me`, logout, change password
- [x] **T04.4** CSRF on cookie mutations
- [x] **T04.5** Login rate limit
- [x] **T05.1** Refresh rotate
- [x] **T05.2** Refresh reuse ⇒ revoke family + audit
- [x] **T06.1** TOTP enroll/confirm/disable
- [x] **T06.2** Login second step; recovery code once
- [x] **T07.1** PAT CRUD; shown once; cannot manage tokens via PAT

---

## T08–T12 — Modules, RBAC, objects  · spec 18, 19, 21, 17, 22, 23

- [x] **T08.1** Parse `module.toml`, `model/*.toml`, `access.toml`, `actions.toml`
- [x] **T08.2** Registry topological order + validations 1–6
- [x] **T08.3** `orbiteusd check`
- [x] **T09.1** `PolicySet`, `can`, `row_filter` SQL
- [x] **T09.2** Role cache + Redis invalidation
- [x] **T09.3** `kernel.admin`; deactivate user revokes sessions/PATs
- [x] **T10.1** Generic CRUD `/api/v2/objects/{m}/{o}`
- [x] **T10.2** All query operators from 19
- [x] **T10.3** ETag / If-Match 412
- [x] **T10.4** Tenant isolation 404; audit per mutation
- [x] **T10.5** `/schema/objects`
- [x] **T10.6** Ten RBAC tests from 21 green
- [x] **T11.1** `/api/v2/openapi.json` 3.1; `info.title` = instance name; static paths from `#[utoipa::path]` + `routes!()`
- [x] **T12.1** Idempotency-Key
- [x] **T12.2** Rate limits; Redis down fail-open

---

## T13–T16 — Actions, outbox, connectors  · spec 24, 22, 27

- [x] **T13.1** Action registry + jsonschema
- [x] **T13.2** Built-ins search/get/create/update
- [x] **T13.3** Confirmation flow
- [x] **T13.4** `/api/v2/actions` + action-runs
- [x] **T14.1** Outbox drain `SKIP LOCKED` (compose worker process)
- [x] **T14.2** `mail.send` lettre; empty SMTP ⇒ log
- [x] **T14.3** Audit prune CLI + daily job
- [x] **T15.1** `module:` Rust handlers; no Python
- [x] **T16.1** `http_json` connector + secrets AES-GCM; outbound rustls hybrid KEM (aws-lc-rs, not ring)
- [x] **T16.2** Sync scheduler Redis lock
- [x] **T16.3** `/admin/connectors*` API
- [x] **T16.4** `rotate-secrets`

---

## T17–T19 — MCP and SSE  · spec 25, 10, 23

- [x] **T17.1** `/mcp` Streamable HTTP, PAT
- [x] **T17.2** Action tools + `orbiteus__*` read tools
- [x] **T17.3** `serverInfo.name` = instance slug
- [x] **T17.4** MCP tests 1–6 from 25
- [x] **T18.1** OAuth 2.1 + PKCE + consent
- [x] **T18.2** Connected apps revoke
- [x] **T19.1** SSE `/api/v2/realtime/sse`
- [x] **T19.2** RBAC on topics; keep-alive 20s
- [x] **T19.3** Workplace SPA `object:*` EventSource invalidates lists (no F5)

---

## T20–T23 — SPA + module recipe  · spec 06, 28, 40, 43, 31

- [x] **T20.1** Vite + React Router + Tailwind + shadcn (CalTraining layout)
- [x] **T20.2** Dev: Vite in Docker **or** host with proxy to `orbiteusd`; documented in README
- [x] **T20.3** `openapi-fetch` + `gen:api` CI drift
- [x] **T20.4** Branding query → title/logo/favicon
- [x] **T20.5** i18n en/pl (de/fr files in T40)
- [x] **T21.1** Login + TOTP
- [x] **T21.2** AppShell + **SYSTEM** nav (AI / Settings / Technical) per [43](./43-core-ship-set.md)
- [x] **T21.3** Logout, silent refresh, language switch
- [x] **T22.1** Dashboard: Companies, Users, Modules tiles + AI strip + quick links
- [x] **T22.2** `/admin/companies` list+form
- [x] **T22.3** `/admin/users`
- [x] **T22.4** `/admin/modules` catalog shell (Base, Locales, Authentication cards)
- [x] **T22.5** `/admin/tokens`, `/admin/connectors`, `/admin/audit`, `/admin/system`
- [x] **T23.1** Recipe 31 is documentation only — no shipped `inbound` module
- [x] **T23.2** `orbiteusd check` on product modules (`base`, `knowledge`)

---

## T27–T28 — Knowledge and OIDC  · spec 35, 20

- [x] **T27.1** `modules/knowledge` + files volume in compose
- [x] **T27.2** Ingest txt/md/csv/json/html/pdf
- [x] **T27.3** Search full-text without embeddings provider
- [x] **T27.4** Vector search when provider set
- [x] **T27.5** SPA `/knowledge`
- [x] **T28.1** OIDC login + JIT
- [x] **T28.2** SPA SSO button

---

## T29–T39 — Parity engine/product  · spec 38, 39

- [x] **T29.1** `orbiteusd make-migration`
- [x] **T30.1** `?expand=`
- [x] **T30.2** `…/aggregate` + MCP aggregate tool
- [x] **T31.1** Sequences
- [x] **T31.2** Seeds + `orbiteusd seed [--demo]`
- [x] **T32.1** Attachments API + `/admin/attachments`
- [x] **T32.2** `to-knowledge`
- [x] **T33.1** Webhooks HMAC + `/admin/webhooks`
- [x] **T34.1** Schedules + `/admin/schedules`
- [x] **T35.1** Per-tenant module enable (core cannot disable)
- [x] **T35.2** `/admin/mail` test connection / send test
- [x] **T35.3** Public branding + tenant overlay `/admin/branding`
- [x] **T36.1** Password forgot/reset + SPA
- [x] **T37.1** BYOK `/admin/ai`
- [x] **T37.2** Agents + runs + kernel LLM loop (mock in CI)
- [x] **T38.1** Share links + portal `/s/:token` `/portal`
- [x] **T39.1** `ai_visible` + record embeddings search

---

## T40 — Remaining 43 screens + scaffold  · spec 43, 39 F18–F20

- [x] **T40.1** `/admin/ai` (AI Integration)
- [x] **T40.2** `/assistant` (Agent Console)
- [x] **T40.3** `/admin/agents`
- [x] **T40.4** `/admin/agent-runs`
- [x] **T40.5** `/admin/roles`
- [x] **T40.6** `/admin/access`
- [x] **T40.7** `/admin/mail`
- [x] **T40.8** `/admin/webhooks` UI
- [x] **T40.9** `/admin/objects` (Models)
- [x] **T40.10** `/admin/rules`
- [x] **T40.11** `/admin/parameters`
- [x] **T40.12** `/admin/attachments` UI
- [x] **T40.13** `/settings/languages` (en/pl/de/fr)
- [x] **T40.14** `/admin/system` UI
- [x] **T40.15** `/welcome`
- [x] **T40.16** `/admin/sequences` UI
- [x] **T40.17** ⌘K + action dialogs
- [x] **T40.18** `pnpm scaffold` list/form/kanban + golden files
- [x] **T40.19** Playwright: every 43 sidebar href renders; catalog three core cards

---

## T24 — Full Docker stack (copy anywhere)  · spec 11, 16, 36, 42

This is how customers and we **run Orbiteus**. Same compose on a laptop
and on a server.

- [x] **T24.1** `crates/orbiteusd/Dockerfile` multi-stage, distroless, non-root
- [x] **T24.2** `orbiteus-web/Dockerfile` nginx + Vite `dist/`
- [x] **T24.3** `docker-compose.yml` (or `docker-compose.v2.yml`): `nginx`, `orbiteusd`, `orbiteusd-worker`, `web`, `db`, `redis` — **no Python**
- [x] **T24.4** `deploy/nginx.conf` SPA fallback, `/api` `/mcp` `/health`, SSE no buffer
- [x] **T24.5** Mount `app.toml` + `files` volume
- [x] **T24.6** `docker compose up --build` → login works
- [x] **T24.7** `docker compose top` has no python
- [x] **T24.8** E2E job against this compose
- [x] **T24.9** Backup/restore drill of Postgres **and** files volume (36)
- [x] **T24.10** nginx TLS 1.3 hybrid `X25519MLKEM768` (OpenSSL ≥ 3.5); handshake test
- [x] **T24.11** `orbiteusd` image builds aws-lc-rs; `cargo tree` has no rustls `ring` provider

---

## T25–T26 — Import and GA  · spec 12, 33

- [x] **T25.1** `orbiteusd import-v1` tenants/users/roles
- [x] **T25.2** Idempotent rerun; old bcrypt login
- [x] **T26.1** Every box in [33](./33-definition-of-done.md) with evidence
- [x] **T26.2** [03](./03-stack-and-versions.md) “Locked at freeze” filled
- [x] **T26.3** CHANGELOG `2.0.0`; GitLab tag `v2.0.0-alpha`
- [x] **T26.4** This tracker: all items `[x]`

---

## T41 — AI surface (agents-first)  · spec 47, 39 F9/F10

- [x] **T41.1** [47](./47-ai-surface.md) + index + 10/39/43/06/01/pre-prompt
- [x] **T41.2** LLM adapters (`reqwest`; OpenAI-compatible + Anthropic)
- [x] **T41.3** `execute_run` real loop, allowlists, tokens, mock fallback
- [x] **T41.4** Worker `AgentLoopEnv`; `schedule_cron` tick
- [x] **T41.5** Credential test hits provider; `ai.monthly_token_budget`
- [x] **T41.6** Agent CRUD: credential, tools, actions, cron, run-as
- [x] **T41.7** SPA Connect / Agents / Console / Runs (no canvas)
- [x] **T41.8** Tests: mock LLM tool call, allowlist deny, budget, mock fallback
- [x] **T41.9** F10 close-out: SSE deltas, conversations, Recharts, `actor=ai`, cron, `needs_llm`

---

## T42–T49 — Own intelligence + staff agents  · spec 48, ADR-0042–0044

Same 2.0 line after T41. Not a deferred T41 bug list.

- [x] **T42.1** `visibility` / `owner_user_id` / `shared_roles` migration
- [x] **T42.2** Staff `/api/v2/agents` CRUD; personal `run_as` = owner
- [x] **T42.3** Isolation tests: 404 other user’s personal agent; 422 impersonation
- [x] **T43.1** Team share grant + `shared_roles`
- [x] **T43.2** SPA `/agents` list + `/new` + `/:id` (no canvas)
- [x] **T43.3** Console agent picker = usable set
- [x] **T44.1** Mine filter on runs
- [x] **T44.2** Mark run as eval draft
- [x] **T45.1** Eval suite/case tables + admin API
- [x] **T45.2** Worker replay; writes never auto-invoked
- [x] **T45.3** Rejected confirm → `must_not_call` seed
- [x] **T46.1** Credential egress columns + model `restricted_egress`
- [x] **T46.2** Loop + MCP redaction; cloud deny test
- [x] **T47.1** JSONL export + audit; cross-tenant 404
- [x] **T48.1** Connect UX: egress, vendor-train, MCP vs My agents
- [x] **T49.1** Fixture `restricted_egress`; 18 + 30 + 44 close-out

---

## T51 — Cache management (all layers)  · spec 23

Specified in [23](./23-realtime-cache-ratelimit.md). Open until tests exist.

- [x] **T51.1** Inventory in 23 matches code (roles, PAT, Query, nginx, ETag)
- [ ] **T51.2** `Cache-Control: no-store` on `/api/v2`, `/mcp`, `/oauth`
- [ ] **T51.3** Public branding `max-age=60`; SPA hashed assets immutable; `index.html` `no-store`
- [ ] **T51.4** SSE query keys match workplace screens (agents, runs, evals)
- [ ] **T51.5** Status tile `cache` probes Redis; `degraded` on PING fail
- [x] **T51.6** Runbook: what a restart vs Redis flush actually clears

---

## Out of 2.0.0 (do not tick here)

Not in the v2.0.0 spec — [34](./34-scope-and-backlog.md): SAML, SCIM, PWA, S3, OCR, …
CRM/HR product modules (not 1.x core in this repo). Do **not** park incomplete 2.0 work there.
