# 41 — Build methodology (greenfield)

**Binding:** [ADR-0037](./adr/0037-greenfield-not-a-port.md).

This product is a greenfield engine on a bought stack:
**assemble → stitch → write our core**. Task cards in
[32-implementation-plan.md](./32-implementation-plan.md) are the execution
order. This chapter is *how* to work.

## Three layers

```
┌─────────────────────────────────────────────────────────┐
│  CORE (we write)                                        │
│  module TOML → SeaORM + REST + OpenAPI + MCP + RBAC     │
│  audit, outbox, actions, connectors, knowledge, agents  │
│  white-label, Vite SPA feature pages                 │
├─────────────────────────────────────────────────────────┤
│  STITCH (glue we write once)                            │
│  compose, nginx, cookies/CSRF, vite proxy, codegen,     │
│  distroless image, app.toml load, health                │
├─────────────────────────────────────────────────────────┤
│  SUBSTRATE (bought — ADR-0034 / 0035)                   │
│  Axum, Tokio, SeaORM, sqlx, Redis, Postgres+pgvector    │
│  Vite, React, React Router, Tailwind, shadcn, Query,    │
│  RHF, Zod, openapi-fetch, i18next, lettre, rmcp         │
└─────────────────────────────────────────────────────────┘
```

| Layer | Rule |
|-------|------|
| Substrate | Use versions in [03](./03-stack-and-versions.md). Do not invent a web framework, ORM, or design system. Do not adopt another product as the app shell. |
| Stitch | Thin. If glue looks like a framework, stop. |
| Core | This **is** Orbiteus. Specs 17–28, 35, 38–40. Tests in [30](./30-testing.md). |

There is no fourth layer of another product tree in this repository.

## Behaviour catalogue

Specs [37](./37-parity-map.md), [38](./38-parity-features.md), and
[39](./39-parity-features-product.md) list required behaviour. Implement
from those docs, not by transcribing another codebase.

If a spec is silent on a behaviour still required: **document it in
`docs/` in the same MR**, then implement from that doc.

## How a change is done

1. Read [pre-prompt.md](./pre-prompt.md) and this chapter.
2. Open the **task card** in 32 (or the module spec for a later feature).
3. Implement in `crates/` and/or `orbiteus-web/` and `modules/`.
4. Match Vite SPA **page shape** (one feature file, named fields,
   Query + openapi-fetch). Do not loop SeaORM/TOML fields into inputs
   ([ADR-0035](./adr/0035-vite-spa-not-mantine.md)).
5. Add the tests the card names. Update the numbered `docs/2.0` file if
   behaviour moved.
6. One card ≈ one MR.

## Order (maps to T00–T40)

| Phase | Layer | What you actually do |
|-------|--------|----------------------|
| 0 Foundation (T00–T03) | Stitch | Workspace, `orbiteusd` binary, migrate, health, `init` / `app.toml`. Empty crates, not renamed FastAPI packages. |
| 1 Identity (T04–T07) | Core | Sessions, CSRF, TOTP, PAT, OAuth — against Axum extractors. |
| 2 Objects (T08–T12) | Core | TOML loader, SeaORM tables, generic REST, OpenAPI. |
| 3 Governance (T13–T16) | Core | RBAC, audit, outbox, connectors. |
| 4 Actions + MCP (T17–T19) | Core | Action runtime, MCP tools, SSE. |
| 5 Web (T20–T23) | Stitch + core | Scaffold Vite SPA ; **write** login/shell/admin pages. |
| 6 Parity (T27–T40) | Core | Knowledge, SSO, F-features, white-label chrome. Capability list from 37–40, implementations new. |
| 7 Ship (T24–T26) | Stitch | Images, compose, `import-v1` **data**, not code. |

## SPA specifically

- New app under `orbiteus-web/` (Vite + `src/app/App.tsx`).
- Copy **conventions** from the local Vite SPA app (folders, Query,
  shadcn). Do not copy that product’s domain screens or auth-in-localStorage.
- Cookies stay httpOnly ([20](./20-auth-sessions.md)).
- Instance name/logo from [40](./40-white-label.md), not hardcoded Orbiteus.

## Anti-patterns (stop)

- “Translate this FastAPI router to Axum.”
- “Replace Mantine `Table` with shadcn `Table` over the same field list.”
- “Keep JSON views for admin, Vite SPA for the rest.”
- “Python worker until the Rust actions exist.”
- New crates or npm packages not in 03 without an ADR.
- Starting a feature from `backend/orbiteus_core/` or `admin-ui/src`.

## Done when

The card’s acceptance is green. `v2.0.0` additionally requires
[33-definition-of-done.md](./33-definition-of-done.md).
