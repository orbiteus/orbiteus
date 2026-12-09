# 32 — Implementation plan (task cards)

**Method:** greenfield assembly, not a 1.x port
([41-build-methodology.md](./41-build-methodology.md), [ADR-0037](./adr/0037-greenfield-not-a-port.md)).
Each card **stitches substrate** or **writes core**. None of them mean
“translate this FastAPI / Mantine file.”

Rules for every task:

- One task = one merge request into `orbiteus-2.0` (split by numbered steps
  if > ~800 changed lines).
- Do the steps in order. Do not start a task before its `Depends on` are merged.
- "Done" = all **Acceptance** items pass in CI ([30-testing.md](./30-testing.md)).
- Update the task's docs if behaviour differs from them (and say why in the MR).
- Do not copy `backend/` or `admin-ui/` into the deliverables.
- Tick the matching IDs in [44-implementation-tracker.md](./44-implementation-tracker.md)
  in the same MR (`- [x]` + MR iid).
- Run dependencies with **Docker Compose** ([11](./11-deployment.md)). Do not
  make host-installed Postgres the documented happy path.

## Phase map

```mermaid
flowchart LR
  T00 --> T01 --> T02 --> T03
  T03 --> T04 --> T05 --> T06
  T04 --> T07
  T03 --> T08 --> T09 --> T10 --> T11
  T10 --> T12
  T10 --> T13 --> T14
  T13 --> T15
  T13 --> T16
  T13 --> T17 --> T18
  T10 --> T19
  T11 --> T20 --> T21 --> T22 --> T23
  T16 --> T23
  T15 --> T23
  T14 --> T27
  T17 --> T27
  T21 --> T28
  T08 --> T29
  T10 --> T30
  T10 --> T31
  T27 --> T32
  T14 --> T33
  T14 --> T34
  T09 --> T35
  T14 --> T36
  T15 --> T37
  T19 --> T37
  T32 --> T38
  T21 --> T38
  T27 --> T39
  T22 --> T40
  T37 --> T40
  T37 --> T41
  T40 --> T41
  T41 --> T42 --> T43 --> T44 --> T45
  T41 --> T46
  T46 --> T47
  T45 --> T47
  T46 --> T48
  T47 --> T49
  T48 --> T49
  T43 --> T49
  T23 --> T24
  T27 --> T24
  T28 --> T24
  T40 --> T24
  T24 --> T25 --> T26
```

Tasks T29–T40 implement full parity with 1.x
([ADR-0031](./adr/0031-full-parity-with-1x.md), [37](./37-parity-with-1x.md)).

---

## Phase 0 — Foundation

### T00 — Workspace and CI skeleton
**Depends on:** —  **Read:** 14, 15, 30
**Deliverables:** `Cargo.toml` (workspace, edition 2024, `[workspace.dependencies]` from 03),
`rust-toolchain.toml`, empty crates from 14 with `lib.rs` + `#![forbid(unsafe_code)]`,
`crates/test-support`, `deny.toml`, `docker-compose.v2.test.yml`, `.gitlab-ci.yml` jobs
`rust-fmt-clippy`, `rust-test`, `rust-deny`, `docs`.
**Steps:** 1) workspace + crates 2) compose test file (pg 5433, redis 6380) 3) CI file.
**Acceptance:** `cargo build --workspace`, `cargo clippy … -D warnings`, `cargo deny check` green in CI;
`cargo tree -d -e normal` shows **one** `axum` version (proves `rmcp`, `utoipa-axum`, `axum-extra`
are compatible — if not, pin per [03](./03-stack-and-versions.md) and record it there).

### T01 — `orbiteus-core`
**Depends on:** T00  **Read:** 13, 16, 29, 40
**Deliverables:** `config.rs` (`Config::from_env()`, all `ORB_*` vars, `app.toml` identity),
`ids.rs` (`new_id() -> Uuid` v7), `principal.rs` (`Principal`, `Actor`, `AuthMethod`),
`time.rs` (RFC 3339 helpers), `problem.rs` (`Problem` struct serializing RFC 9457).
**Acceptance:** unit tests: missing required var ⇒ error naming the var; `ORB_SECRETS_KEY`
not 32 bytes ⇒ error; `Problem` JSON matches 29 example; `ORB_APP_NAME` overrides
`app.toml` `name`; production without toml and without `ORB_APP_NAME` ⇒ error.

### T02 — `orbiteus-store`: pool, migrations, kernel schema
**Depends on:** T01  **Read:** 17, 22
**Deliverables:** `db.rs` (pool), `migrate.rs` (runner: sources, checksum, advisory lock,
one tx per file), `migrations/0001_kernel.sql` (exact DDL from 17), `audit.rs`
(`record`, `record_standalone`), `outbox.rs` (`enqueue`), `idempotency.rs` (repo functions).
**Acceptance:** integration tests: fresh DB migrates; second run no-op; edited applied file ⇒
checksum error; two concurrent runners ⇒ one applies; audit row inserted inside a tx is rolled
back with the tx.

### T03 — `orbiteusd` binary + HTTP skeleton
**Depends on:** T02  **Read:** 04, 19, 29, 40
**Deliverables:** `orbiteusd` CLI (`init`, `serve`, `migrate`, `check` stub, `create-tenant`,
`list-tenants`, `create-admin`), `orbiteus-http`: router builder, `AppState`, request-id + trace
middleware, `ApiError` → problem+json, `/health/live`, `/health/ready`, `/metrics`,
`/api/v2/system/status`; bootstrap tenant + admin from `ORB_BOOTSTRAP_*`.
**Acceptance:** `serve` refuses pending migrations; `/health/ready` 503 when Redis down;
every response has `X-Request-Id`; unknown route ⇒ problem+json 404; `create-tenant` rejects
an invalid or duplicate slug; `init --name "Acme Ops"` writes `app.toml` and refuses a second
run without `--force`.

---

## Phase 1 — Identity

### T04 — Login, logout, me, cookies, CSRF
**Depends on:** T03  **Read:** 20, 23 (rate limit)
**Deliverables:** `orbiteus-auth`: `password.rs` (argon2id + bcrypt verify + rehash),
`jwt.rs`, `session.rs`; HTTP: `/auth/login`, `/auth/logout`, `/auth/me`, `/auth/password`,
`Principal` extractor (bearer → cookie), CSRF middleware, rate limits for login,
`ORB_JWT_SECRET_PREVIOUS` verify-only fallback.
**Acceptance:** tests from 30 "Auth" (login ok, wrong password 401 + audit, bcrypt hash
rehashed to argon2id, CSRF missing ⇒ 403, inactive user ⇒ 401, 11th login/min ⇒ 429,
token signed with previous secret accepted only while it is configured).

### T05 — Refresh rotation and reuse detection
**Depends on:** T04  **Read:** 20
**Deliverables:** `/auth/refresh`, family revocation, cookie updates.
**Acceptance:** rotate works; old token reused ⇒ whole family revoked + audit `auth.refresh_reuse`.

### T06 — TOTP and recovery codes
**Depends on:** T05  **Read:** 20
**Deliverables:** `/auth/totp/enroll|confirm|disable`, login second step, AES-GCM secret storage.
**Acceptance:** login returns `requires_totp`; valid code logs in; recovery code works once.

### T07 — Personal access tokens
**Depends on:** T04  **Read:** 20
**Deliverables:** `/auth/tokens` CRUD, PAT resolution in extractor, `last_used_at` update
(at most once per minute per token).
**Acceptance:** token shown once; revoked token ⇒ 401; PAT cannot call `/auth/tokens`.

---

## Phase 2 — Modules, RBAC, objects

### T08 — Module loader and `orbiteusd check`
**Depends on:** T03  **Read:** 18, 17
**Deliverables:** `orbiteus-modules`: serde structs with `deny_unknown_fields` for all four
TOML files + connector mapping, `ModuleRegistry` (topological order), validations 1–6 from 18;
migration runner reads module migrations; `orbiteusd check`.
**Acceptance:** fixture modules under `crates/orbiteus-modules/tests/fixtures/` — valid passes;
each validation rule has a failing fixture with a precise error message.

### T09 — RBAC engine
**Depends on:** T08  **Read:** 21
**Deliverables:** `PolicySet` compile, `can`, `row_filter` → SQL fragment builder with binds
(all operators incl. `overlaps`, variables incl. `$user_roles`), role cache + Redis
invalidation subscriber, `kernel.admin` role, `/admin/users*` (JSON shapes from 19),
`/admin/roles`, `/admin/settings*`; deactivating a user revokes sessions and PATs.
**Acceptance:** the 10 RBAC tests from 21 (some can be completed in T10 when objects exist —
mark which in the MR).
T09 covers 21.2, 21.3, 21.4, 21.5, 21.7 (unit) and 21.10 (role cache).
T10: 21.1 list 403 / get 404, 21.6 cross-tenant 404, 21.8 superadmin tenant isolation.
T13: 21.9 action missing permission.

### T10 — Generic object CRUD
**Depends on:** T09  **Read:** 19, 17, 22
**Deliverables:** `orbiteus-store::objects` (dynamic `QueryBuilder` SQL from registry),
query param parser (all operators of 19), validation of bodies by field type, routes
`/api/v2/objects/{module}/{object}[/{id}]`, `ETag` / `If-Match` (412), audit diffs,
realtime publish hook (no-op until T19), `/schema/objects` (shape from 19).
**Acceptance:** CRUD happy paths; every operator; unknown field ⇒ 400; SQL-injection field
name ⇒ 400; tenant isolation ⇒ 404; audit row per mutation with correct diff; sensitive
redacted; stale `If-Match` ⇒ 412 and row unchanged; remaining RBAC tests from T09 green.

### T11 — OpenAPI document
**Depends on:** T10  **Read:** 19
**Deliverables:** static utoipa spec from `#[utoipa::path]` + `utoipa-axum`
`routes!()` + dynamic per-object and per-action paths, `/api/v2/openapi.json`.
**Acceptance:** document is OpenAPI **3.1.0**; `info.title` = instance name; `info` built
with `utoipa`; object + action paths from the loaded registry (`okmod` in kernel tests).
`openapi-typescript` drift check is **T20.3**. `inbound` paths when that module is enabled
are **T23**.

### T12 — Idempotency and rate limits
**Depends on:** T10  **Read:** 22, 23
**Deliverables:** idempotency middleware; rate-limit middleware (Lua script); cleanup task.
**Acceptance:** replay, conflict, in-progress tests; 429 with `Retry-After`; Redis down ⇒ fail open.

---

## Phase 3 — Actions, connectors

### T13 — Action registry and built-in handlers
**Depends on:** T10  **Read:** 24, 18
**Deliverables:** `orbiteus-actions`: registry from `actions.toml`, `jsonschema` validation,
`$input.x` substitution, built-ins `search|get|create|update`, `kernel_action_runs`,
confirmation flow, `/api/v2/actions`, `/api/v2/action-runs` (list) and `/{id}`, audit rows
per [24](./24-actions-runtime.md#audit-rows-written-by-actions).
**Acceptance:** action tests 1–4 from 24; list returns only own runs unless `all=true` by admin.

### T14 — Outbox drain and mail
**Depends on:** T13  **Read:** 22
**Deliverables:** drain loop, crash recovery reset, `mail.send` via `lettre`,
`builtin:mail_send` (recipients rule from 24), run completion when all outbox rows finish,
daily audit prune job + `orbiteusd audit prune`.
**Acceptance:** retry with backoff; dead after 12; SMTP empty ⇒ logged + done;
two replicas never process the same row (SKIP LOCKED test with two tasks); prune deletes
only rows older than `audit.retention_days` and keeps `auth.*`/`admin.*` < 365 days.

### T15 — Module action handlers (Rust)
**Depends on:** T13  **Read:** 24, 18, ADR-0034
**Deliverables:** `handler = "module:<path>"` dispatch into workspace module crates;
SeaORM access through `orbiteus-store`; effects pipeline (no Python).
**Acceptance:** action tests 5–6 from 24 rewritten as Rust; `orbiteusd check` lists module handlers.

### T16 — Connectors and `http_json`
**Depends on:** T13  **Read:** 27
**Deliverables:** trait, registry, `http_json`, secrets encryption (current + previous key),
`orbiteusd rotate-secrets`, sync scheduler with Redis lock, `refs` and `defaults` resolution,
`/admin/connectors*`, `builtin:connector_call` (sync + async), outbox `connector.call`;
`reqwest` rustls **aws-lc-rs** (hybrid `X25519MLKEM768`, [45](./45-pqc.md)).
**Acceptance:** tests 1–4 from 27; `rotate-secrets` re-encrypts and old key can then be removed;
`cargo tree` shows `aws-lc-rs` under rustls, not the `ring` rustls provider.

---

## Phase 4 — MCP

### T17 — MCP server (PAT auth)
**Depends on:** T13, T07  **Read:** 25, 10
**Deliverables:** `orbiteus-mcp` with rmcp Streamable HTTP mounted at `/mcp`, per-session tool
list, action tools, three read tools, confirmation text, audit `actor = ai`.
**Acceptance:** MCP tests 1–6 from 25.

### T18 — OAuth 2.1 for MCP
**Depends on:** T17, T21  **Read:** 25
**Deliverables:** migration `0002_oauth.sql` (DDL in 25), endpoints from 25, SPA consent route,
"Connected apps" list + revoke (`/auth/oauth-grants`).
**Acceptance:** full PKCE flow test; wrong verifier ⇒ `invalid_grant`; token works on `/mcp`;
revoking the grant kills refresh; reused rotated refresh token revokes the grant.

---

## Phase 5 — Realtime

### T19 — SSE
**Depends on:** T10  **Read:** 23
**Deliverables:** `/api/v2/realtime/sse`, Redis subscriber per replica, topic filter with RBAC
read check, post-commit publish from objects/actions/sync.
**Acceptance:** client receives `object.updated` after PATCH; user without read on object
receives nothing; keep-alive every 20 s.

---

## Phase 6 — Frontend

### T20 — SPA scaffold
**Depends on:** T11  **Read:** 06, 28, 40
**Deliverables:** `orbiteus-web` (Vite, React 19, React Router, Tailwind 4, shadcn init, CalTraining layout),
`lib/*` from 28, branding query wired to title/logo/favicon, codegen script, i18n en/pl, ESLint, Vitest, Playwright config, CI `web` job.
**Acceptance:** `lint`, `typecheck`, `test`, `build` green; `gen:api` drift check works;
login heading uses `GET /branding` `name` (not a hardcoded Orbiteus string).

### T21 — Auth screens and shell
**Depends on:** T20, T06  **Read:** 28, 20, 43
**Deliverables:** Login (+TOTP step), AppShell, Sidebar from `nav.ts` (Dashboard / Settings / Technical / AI), user menu, logout,
401 refresh flow, language switch, password change, TOTP setup page.
**Acceptance:** Playwright: login, TOTP login, logout, expired access token refreshed silently.

### T22 — Admin screens
**Depends on:** T21, T16  **Read:** 19, 28, 43
**Deliverables:** Core ship-set from [43](./43-core-ship-set.md) this card owns:
dashboard (Companies / Users / Modules tiles), `/admin/companies`, `/admin/users`,
module catalog shell, tokens, connectors, audit, system.
Remaining Settings/Technical/AI hrefs: T35 and T40.
**Acceptance:** component tests for forms; Playwright: create PAT and see prefix once; edit form
shows the 412 conflict message when the record changed meanwhile.

### T23 — Module recipe (docs only)
**Depends on:** T22, T15, T16  **Read:** 31
**Deliverables:** recipe 31 as copy-paste for teams adding modules. Do **not**
ship `modules/inbound` or an `/inbound` screen in the product tree.
**Acceptance:** `orbiteusd check` green on `base` + `knowledge`.

---

## Phase 6b — Knowledge and SSO

### T27 — Knowledge layer
**Depends on:** T14, T17  **Read:** 35, 21
**Deliverables:** core module `modules/knowledge` (TOML + migration exactly as in 35), kernel
migration `0003_knowledge.sql`, crate `orbiteus-knowledge` (`LocalFileStore`, extractors for
txt/md/csv/json/html/pdf, deterministic chunker, OpenAI-compatible embeddings client,
vector + full-text search), outbox handler `knowledge.ingest`, visibility copy from collection
to documents, `/api/v2/knowledge/*` endpoints, MCP tool `orbiteus__search_knowledge`,
`orbiteusd knowledge reindex`, SPA page `/knowledge` (collections, upload, status, test search),
mock embeddings server in `test-support`.
**Acceptance:** the 8 tests in 35; upload → `ready` → search hit end-to-end in Playwright
(full-text mode, no provider needed).

### T28 — OIDC single sign-on
**Depends on:** T21  **Read:** 20
**Deliverables:** migration `0004_oidc.sql`, `OidcClient` (discovery at startup, PKCE, nonce,
encrypted `orb_oidc` cookie), `/auth/oidc/config|start|callback`, JIT provisioning, SSO session
TTL, `!sso` accounts, login button and error messages in the SPA.
**Acceptance:** integration test against a mock OIDC provider (axum test server serving
discovery, JWKS, token endpoint): JIT user created with default roles; existing email linked;
domain not allowed ⇒ `auth.oidc_domain`; state mismatch ⇒ 400; `!sso` user cannot log in
with a password; unsafe `next` (`//evil.com`) redirects to `/`.

---

## Phase 6c — Parity with 1.x

### T29 — Model-first migrations
**Depends on:** T08  **Read:** 38 F1, 17
**Deliverables:** `orbiteusd make-migration` (catalog diff, CREATE/ALTER generation, standard
indexes, warnings for drops/type changes, `index_for_grouping`).
**Acceptance:** generated SQL for the `inbound` fixture equals a golden file; adding a field
produces only `ADD COLUMN`; removing a field produces a warning and no SQL; running again prints
"no changes"; generated migration passes `orbiteusd check`.

### T30 — Expand and aggregates
**Depends on:** T10  **Read:** 38 F2, F3, 25
**Deliverables:** `expand` on list/get/built-ins/MCP; `…/aggregate` with buckets; MCP
`orbiteus__aggregate_objects`; `ref = "kernel.user"` support.
**Acceptance:** expand of an unreadable target ⇒ `null`; aggregate respects record rules
(rep sees sums of own leads only); date bucket `:month` in user timezone; unknown field ⇒ 400.

### T31 — Sequences and seeds
**Depends on:** T10  **Read:** 38 F4, F5
**Deliverables:** migration `0005_parity_engine.sql` (all tables of 38), sequence allocation,
seed loader (insert-only, seed refs), `orbiteusd seed [--demo]`, seeding on tenant create and
module enable, `/admin/sequences`.
**Acceptance:** 100 parallel creates ⇒ 100 distinct consecutive numbers; yearly reset; seeds
not recreated after soft delete; edited seed record not overwritten on restart.

### T32 — Record attachments
**Depends on:** T27  **Read:** 38 F8
**Deliverables:** attachment endpoints, `to-knowledge`, `/admin/attachments` API.
**Acceptance:** user without `update` cannot upload (403) but can download with `read`;
cross-tenant download ⇒ 404; `to-knowledge` creates a document reusing the file.

### T33 — Webhooks
**Depends on:** T14  **Read:** 38 F7
**Deliverables:** webhook storage, event matching (wildcards, `fields` filter, `emit_on_sync`),
outbox `webhook.deliver`, HMAC headers, admin endpoints incl. test and delivery log.
**Acceptance:** signature verifies with the documented algorithm; update without watched field
changes ⇒ no delivery; 500 from receiver ⇒ retries ⇒ dead; sync without `emit_on_sync` ⇒ nothing.

### T34 — Scheduled actions
**Depends on:** T14  **Read:** 38 F6
**Deliverables:** `[[schedule]]` parsing, `kernel_schedules`, scheduler loop with slot lock,
`$today`/`$yesterday`, admin endpoints incl. run-now.
**Acceptance:** two replicas ⇒ one run per slot; downtime over 3 slots ⇒ one catch-up run;
disabled per tenant ⇒ no run; run audited as `actor = system`.

### T35 — Per-tenant modules, mail settings, branding, status components
**Depends on:** T09  **Read:** 38 F13, 39 F14, F15, 40
**Deliverables:** `kernel_tenant_modules` behaviour + invalidation, `/admin/modules`, `/admin/mail`
(+ test connection, send test), `/admin/branding` (tenant overlay only), public branding
(instance + overlay), `components` in system status. OpenAPI title and MCP `serverInfo`
from instance identity.
**Acceptance:** disabling a module hides its objects/actions/tools for that tenant only; cannot
disable a dependency (409); SMTP password never returned; tenant SMTP overrides env;
`app.toml` name `Acme Ops` ⇒ public branding and OpenAPI title are Acme Ops, not Orbiteus;
tenant overlay name wins after login for that tenant.

### T36 — Password reset
**Depends on:** T14  **Read:** 39 F12
**Deliverables:** forgot/reset endpoints, table in `0006_parity_product.sql`, mail template,
SPA routes.
**Acceptance:** unknown email ⇒ 202 and no mail; 4th request in an hour ⇒ no mail; token works
once; reset revokes sessions and PATs; SSO-only account gets no mail.

### T37 — BYOK, agents, chat
**Depends on:** T15, T19, T17  **Read:** 39 F9, F10
**Deliverables:** `0006_parity_product.sql` (AI credentials, agents, runs), admin endpoints,
`assistant` seed, run lifecycle with outbox, **kernel** LLM loop (Anthropic, OpenAI,
Gemini, Ollama, OpenAI-compatible), SSE `agent-run:<id>`, delegation, scheduled agents,
token budget, `needs_llm` for actions.
**Acceptance:** agent tool call is audited `actor = ai` with `agent_run_id`; agent cannot call
an action outside `allowed_actions` or the user's RBAC; confirmation actions are not
auto-confirmed; budget exceeded ⇒ `ai.budget_exceeded`; mock LLM server in tests
(no real provider in CI).

### T38 — Portal and share links
**Depends on:** T32, T21  **Read:** 39 F11
**Deliverables:** share links, comments, portal exchange and endpoints, `portal`/`portal_visible`
in models, audit actor `portal`, SPA `/s/:token` and `/portal`.
**Acceptance:** portal sees only `portal_visible` fields; revoked link ⇒ 401 on the next request;
upload without `upload` permission ⇒ 403; internal user sees portal comments on the record.

### T39 — AI visibility and record semantic search
**Depends on:** T27  **Read:** 38 F16, F17
**Deliverables:** `ai_visible` filtering in all AI tools, `embed_fields`, outbox
`knowledge.embed_record` (batched for sync), semantic-search endpoint and MCP tool.
**Acceptance:** `ai_visible = false` object absent from `tools/list` and tool results;
semantic search respects record rules; changing a non-embedded field does not re-embed.

### T40 — SPA parity screens
**Depends on:** T22, T37  **Read:** 39 F10, F18–F20, 06, 28, 43
**Deliverables:** `/assistant` (Agent Console), ⌘K, remaining 43 sidebar routes
(AI Integration, Agents, Agent runs, Roles, Access, Mail, Webhooks, Models,
Rules, Parameters, Attachments, Languages, System), `/welcome`,
`scripts/scaffold.ts` (`list`, `form`, `kanban`) with golden-file tests.
**Acceptance:** Playwright: every 43 sidebar href renders; catalog shows Base,
Locales, Authentication; chat streams; ⌘K runs an action with confirmation;
scaffolded kanban compiles (`typecheck`).

### T41 — AI surface: real loop
**Depends on:** T37, T40  **Read:** 47, 10, 39 F9–F10, 25, 43
**Deliverables:** [47-ai-surface.md](./47-ai-surface.md) as product SSOT;
kernel LLM loop over BYOK (`reqwest`, OpenAI-compatible + Anthropic Messages);
tools = MCP tools ∩ agent allowlist ∩ user RBAC; token accounting +
`ai.monthly_token_budget`; SSE deltas on `agent-run:<id>`; worker
`AgentLoopEnv` + `schedule_cron` ticks; credential `POST …/test` hits the
provider (or mock when no key); SPA Connect (MCP URL + PAT + BYOK), Agents
allowlist/cron fields, Console, Runs with tokens. **No visual workflow canvas.**
**Acceptance:** no-credential run still mock-succeeds in CI; credential + mock
LLM server: tool call audited `actor = ai`; action outside `allowed_actions`
is not invoked; budget exceeded ⇒ `ai.budget_exceeded`; scheduled agent
enqueues `agent.run` with `run_as_user_id`; `/admin/ai` shows `{public}/mcp`.

---

## Phase 8 — Own intelligence and staff agents

Binding: [48](./48-own-intelligence-and-staff-agents.md),
[49](./49-intelligence-implementation.md), ADR-0042–0044.
Same 2.0 line. No visual workflow canvas. No in-kernel trainer.

### T42 — Personal agents (staff builder API)
**Depends on:** T41  **Read:** 48, ADR-0042, 39 F10, 21
**Deliverables:** `visibility`, `owner_user_id`, `shared_roles` on
`kernel_agents`; `POST/GET/PATCH/DELETE /api/v2/agents` for the caller’s
personal agents; list includes personal + usable team/tenant; personal
cron `run_as_user_id` locked to owner; allowlist ∩ owner RBAC (existing
loop); OpenAPI.
**Acceptance:** non-admin creates `visibility=personal`; cannot set
`run_as` to another user (422); cannot see another user’s personal
agent (404); tool outside owner grants is not invoked (reuse T41 deny);
admin tenant agent still works.

### T43 — Team agents + My agents SPA
**Depends on:** T42  **Read:** 48 §5, 06, 28, 43
**Deliverables:** share grant `kernel.agent.share`; team visibility +
`shared_roles`; SPA `/agents` (list + `/new` + `/:id` identity form, not
a canvas); Console picker includes usable agents; i18n en/pl; nav under
AI: “My agents” without dropping 43 labels.
**Acceptance:** Playwright: staff opens `/agents`, creates, runs from
Console; second user without role does not see the team agent; admin
`/admin/agents` still lists tenant agents.

### T44 — My runs + “wrong answer”
**Depends on:** T42  **Read:** 48 §6.4, 23
**Deliverables:** `GET /api/v2/agent-runs?mine=1`; SPA filter; button
on a terminal run “mark as eval” (`from_run`) storing prompt + tool
trace pointer; SSE already workplace-wide.
**Acceptance:** user sees only own runs + runs of agents they may use;
mark-as-eval creates a draft eval case (T45 table may land here as stub
if T45 same PR).

### T45 — Eval suites
**Depends on:** T44  **Read:** 48 §6.2, ADR-0043
**Deliverables:** `kernel_eval_suites`, `kernel_eval_cases`; admin
`/admin/evals`; worker replay with mock tools or read-only live tools;
**never** auto-invoke write actions; pass/fail on expected tool names /
`must_not_call`; rejected confirmations can seed `must_not_call`.
**Acceptance:** fixture suite fails when the mock LLM calls a forbidden
action; passes when it only searches; no `object.create` in DB after a
run.

### T46 — LLM egress policy
**Depends on:** T41  **Read:** 48 §7, ADR-0044, 09, 18
**Deliverables:** `egress_class`, `allow_vendor_train`, `redact_sensitive`,
`max_tool_result_bytes` on credentials; `restricted_egress` on model TOML;
kernel loop + MCP tool results apply redaction; cloud + restricted object
⇒ tool error, no HTTP to lab with that payload; Connect copy states
external clients are outside the kernel.
**Acceptance:** captured outbound LLM body has no `sensitive` field
values; restricted object toward `cloud` credential is denied; Ollama
`local` still receives non-sensitive fields.

### T47 — Intelligence export
**Depends on:** T45, T46  **Read:** 48 §6.3, ADR-0043
**Deliverables:** `POST /api/v2/admin/intelligence/export` JSONL +
manifest; audit row; SPA button on evals/Connect; redaction honouring
T46.
**Acceptance:** export omits keys, PATs, SMTP; includes redacted
messages; second tenant cannot export the first (404).

### T48 — Connect + AI Integration UX for ownership
**Depends on:** T46  **Read:** 48 §8, 47, 06
**Deliverables:** `/admin/ai` shows egress class, vendor-train flag,
MCP snippet, “staff keep their client / My agents for cron”; no canvas;
copy through i18n.
**Acceptance:** Vitest: page shows MCP URL and egress; no node-editor
strings.

### T49 — Restricted objects + docs close-out
**Depends on:** T42–T48  **Read:** 48, 30, 44, 18
**Deliverables:** one product model example with `restricted_egress`
(knowledge or a kernel-documented sample in fixtures, **not** a new
ERP module); 30 tests listed; 44 ticks; 18 field documented.
**Acceptance:** tracker T42–T48 green; `docs/18` has `restricted_egress`
and `sensitive` cross-link.

---

## Phase 7 — Ship

### T24 — Images and compose
**Depends on:** T23, T27, T28, T29–T40  **Read:** 11, 16, 36, 45
**Deliverables:** `crates/orbiteusd/Dockerfile` (multi-stage, distroless, non-root,
cmake/C for **aws-lc-rs**),
`orbiteus-web/Dockerfile` (nginx + Vite `dist/`), `docker-compose.v2.yml`
(nginx, orbiteusd, orbiteusd-worker, web, db, redis),
`deploy/v2/nginx.conf` (SPA fallback, `/api`, `/mcp`, `/health`, SSE no buffering,
`client_max_body_size 26m`, **TLS 1.3 hybrid `X25519MLKEM768`**),
`deploy/v2/env.example`, named volume for `ORB_FILES_PATH`.
**Acceptance:** `docker compose -f docker-compose.v2.yml up` ⇒ login works; no python process
in default profile (`docker compose top`); e2e job green against it; backup + restore procedure
from 36 executed once on this stack and logged in the MR; TLS handshake
negotiates `X25519MLKEM768` against a hybrid client; nginx OpenSSL ≥ 3.5.

### T25 — 1.x → 2.0 data migration
**Depends on:** T24  **Read:** 12
**Deliverables:** `orbiteusd import-v1 --from <1.x DATABASE_URL>`: tenants, users (keeps bcrypt
hashes), role assignments mapped by a TOML map file; dry-run mode; report.
**Acceptance:** test with a 1.x schema fixture: users can log in with old passwords; rerun is idempotent.

### T51 — Cache management (all layers)
**Depends on:** T19, T20, T24  **Read:** 23, 28, 36
**Deliverables:** HTTP `Cache-Control` as in [23](./23-realtime-cache-ratelimit.md);
SPA nginx immutable `/assets/*` + `no-store` `index.html`; SSE `queryKeysForObject`
covers every workplace `queryKey`; status tile `cache` PING Redis; runbook flush
in 36.
**Acceptance:** tests in 30 T51; no object rows in Redis; logout still
`queryClient.clear()`.

### T26 — DoD verification and `v2.0.0-alpha`
**Depends on:** T25  **Read:** 33
**Deliverables:** checklist in 33 ticked with evidence links; "Locked at freeze" table in 03 filled;
CHANGELOG entry; tag on GitLab; publish via `scripts/publish_github.sh` only for GA.
**Acceptance:** every item in 33 checked.
