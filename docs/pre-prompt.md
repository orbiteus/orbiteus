# Orbiteus 2.0 — agent pre-prompt (READ FIRST on `orbiteus-2.0`)

You are implementing **Orbiteus 2.0**. This file replaces `docs/pre-prompt.md`
§0 (identity) and §3 (stack) for every task on branch `orbiteus-2.0`.

If any instruction you receive conflicts with this file or with
[13-implementation-defaults.md](./13-implementation-defaults.md), **stop and
ask** instead of guessing.

## 1. What you are building

An **AI-agents-first operational layer** beside ERP/CRM/WMS, and a full-stack
framework for that layer. It stores canonical objects, enforces RBAC and
audit, exposes **actions** to humans (SPA) and assistants (MCP), and talks
to source systems through **connectors**. Staff should work through **their
own AIs** attached at `/mcp` **and** through **personal built-in agents**
([48](./48-own-intelligence-and-staff-agents.md)). Built-in agents are
prompt + allowlist + trigger — **not** a visual workflow canvas
([47](./47-ai-surface.md)). The tenant owns objects, knowledge, evals,
and where the model runs; the kernel does not train weights.

It is **not** an ERP. Do not add accounting, tax, or generic "enable a module
and a CRUD screen appears" behaviour. Do not add a node/DAG workflow editor.

## 2. Two deployables

| Directory | Language | Role |
|-----------|----------|------|
| `crates/` | Rust (stable 1.100+) | `orbiteusd` — API, MCP, queues, scheduler, LLM loop. Substrate: **Axum + SeaORM** (ADR-0034). Do not invent a web framework or ORM. |
| `orbiteus-web/` | TypeScript | Vite SPA: React Router, shadcn, hand-written feature pages |

Shared product code lives in `modules/<name>/` (TOML + optional Rust action
crate). **No Python runtime, no `runtime = "python"`, no extra Python process**
([ADR-0033](./adr/0033-system-status-rust-next.md)).

## 3. Read order for implementation

1. [41-build-methodology.md](./41-build-methodology.md) — greenfield; assemble substrate, stitch, write core
2. [13-implementation-defaults.md](./13-implementation-defaults.md) — decisions
3. [14-repository-layout.md](./14-repository-layout.md) — where files go
4. [15-coding-rules.md](./15-coding-rules.md) — how code must look
5. The doc for your task (17–28, 35, 38–40, 45, 47–49)
6. [32-implementation-plan.md](./32-implementation-plan.md) — your task card
7. [44-implementation-tracker.md](./44-implementation-tracker.md) — tick your IDs `[x]`
8. [30-testing.md](./30-testing.md) — tests you must add

## 4. Hard rules

1. **No Python in 2.0.** HTTP, MCP, queues, schedules, and the LLM loop are
   `orbiteusd`. Never add CPython, PyO3, FastAPI, or `runtime = "python"`.
2. **Every data access goes through the kernel RBAC.** This includes MCP tools.
3. **Every mutation writes `kernel_audit_log` in the same transaction.**
   Single exception: connector bulk sync writes one aggregated
   `connector.sync` row per run ([27-connectors.md](./27-connectors.md)).
4. **Tenant isolation always.** Every object query has `tenant_id = $principal.tenant_id`.
5. **SQL identifiers only from the module registry.** Never interpolate user
   input into SQL. Values are always bind parameters.
6. **No auto-UI and no ORM forms.** The SPA never reads module manifests
   to build menus. Never render inputs by looping SeaORM / TOML fields.
   A requested view is a hand-written feature page
   ([ADR-0035](./adr/0035-vite-spa-not-mantine.md)).
7. **No `unwrap()` / `expect()` / `panic!`** outside tests and `main` startup.
8. **No new dependency** outside [03-stack-and-versions.md](./03-stack-and-versions.md)
   without an ADR.
9. **No GPL.** MIT, Apache-2.0, BSD, ISC, MPL-2.0 (file-level) only.
10. **Never commit secrets.** Use `.env` (git-ignored); document keys in
    [16-config-and-env.md](./16-config-and-env.md).
11. **Vendor neutrality** (`AGENTS.md`): do not name competing ERP demo products.
12. **English** in code, identifiers, comments, docs. UI text goes through i18n.
13. **White-label.** User-facing chrome (login, shell, welcome, mail, OpenAPI
    title, MCP server name) reads instance identity
    ([40-white-label.md](./40-white-label.md)). Do not hardcode `Orbiteus`
    there. Crate names, `ORB_*`, cookies, `/api/v2` stay engine-named.
14. **Greenfield.** Assemble the substrate, stitch, write core
    ([ADR-0037](./adr/0037-greenfield-not-a-port.md)). Do not transpile other
    trees into `crates/` or `orbiteus-web/`.
15. **One product.** Public Orbiteus is this engine
    ([ADR-0038](./adr/0038-one-orbiteus-rust-public.md)). Do not name a second
    language SKU.
16. **Core workplace.** v2.0.0 ships the workplace in
    [43-core-ship-set.md](./43-core-ship-set.md) (ADR-0039). Do not ship a
    hollow kernel.
17. **Build cache.** Cargo `target/` is capped (`ORB_BUILD_CACHE_MAX_GB`,
    default **3**, `0` disables). `orbiteusd check`/`serve`/`migrate`/`worker`
    prune automatically. Slim debuginfo lives in `.cargo/config.toml`. Do not
    treat Postgres/uploads as this cap. Override via `.env` / compose.
18. **Post-quantum TLS.** Production public HTTPS prefers hybrid
    **`X25519MLKEM768`** (ADR-0040, [45-pqc.md](./45-pqc.md)). rustls
    uses **aws-lc-rs**, not `ring`. Do not invent Kyber/Dilithium. JWT
    stays HS256; secrets at rest stay AES-256-GCM.

## 5. Forbidden on 2.0

Python / CPython / PyO3 / FastAPI / Celery / Gunicorn / SQLAlchemy / Alembic /
Pydantic as runtime, a third-party app shell, a homegrown ORM,
Next.js as the 2.0 UI host, Mantine, Tabler icons, axios, YAML module files,
JSON views, catch-all `[module]/[model]` routes, generic field-loop forms,
`localStorage` tokens, nightly Rust, `sqlx::query!` macros against dynamic
`m_*` tables (use SeaORM entities or quoted identifiers from the registry),
mechanical ports of other codebases into `crates/` or `orbiteus-web/`,
homegrown PQC, liboqs in `orbiteusd`, rustls `ring` provider, engine-issued
RSA/ECDSA JWTs.

## 6. When unsure

| Situation | Do this |
|-----------|---------|
| Doc is silent | Follow the closest existing decision in 13–44, write the choice into the doc in the same MR, flag it in the MR description ([34-scope-and-backlog.md](./34-scope-and-backlog.md)) |
| Feature is out of v2.0.0 scope ([34](./34-scope-and-backlog.md)) | Do not build it, not even placeholders. Incomplete **in-scope** 2.0 work is never deferred. |
| Two docs disagree | Numbered docs ≥ 13 win over 00–12; ADRs win over all docs |
| Test is hard to write | Still write it; mark `#[ignore]` with a reason only for external systems |
| Task is larger than one PR | Split along the task card's numbered steps |
