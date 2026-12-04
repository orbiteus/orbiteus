# ADR-0032: Rust kernel + SPA (Python sidecar rejected)

- **Status:** Accepted; **Python sidecar superseded by
  [ADR-0033](./0033-system-status-rust-next.md)**; **UI host is
  [ADR-0035](./0035-caltrain-frontend-not-mantine.md)** (CalTraining Vite SPA,
  not Next.js). Kernel-in-Rust and generated APIs from model TOML still stand.
- **Date:** 2026-12-03
- **Deciders:** Product owner; engineering on `orbiteus-2.0`
- **Context tags:** stack, rust, python, frontend, 2.0
- **Supersedes (2.0 line):** the “Python for business logic” identity in
  ADR-0026 and ADR-0031 §3; default `runtime = "python"` actions; the
  statement that the built-in agent/chat LLM loop lives in Python.
- **Does not supersede:** ADR-0025, ADR-0028, ADR-0031 functional parity.
  UI host and “no Python at all” are ADR-0033. ORM is ADR-0034.

> **Implementers:** there is **no** Python sidecar. Follow ADR-0033, ADR-0034, ADR-0035.

## Context

ADR-0026 kept an optional Python worker so messy domain rules, vendor SDKs,
and LLM glue could ship without waiting on Rust. That was a delivery hedge.
It is the wrong product identity for a killer framework: two languages on
the happy path, two deploys, two failure modes, and a story that sounds
like “Rust HTTP in front of FastAPI.”

On 2026-12-01 Laravel published **Laravel Rust** (beta): a *new* Axum +
Tokio full-stack framework with routing, typed models, queues, workflows,
auth, mail, broadcasting, and Inertia — **not** an automatic rewrite of
existing Laravel PHP apps. Laravel PHP remains supported. Their public
claim is ~18× vs Laravel PHP on Laravel Cloud. That is a generic web
framework reimagined in Rust. It is not a reason to copy Inertia or to
write every Orbiteus route by hand.

Orbiteus 1.x already is batteries-included **operational** software
(registry, AutoRouter, YAML RBAC, audit, SSE, MCP/AI, Celery, outbox).
2.0 must keep that surface on a compiled kernel plus a CalTraining SPA. An opt-in
Python sidecar was considered and **rejected** (ADR-0033).

## Decision (binding — as amended by 0033 / 0034)

1. **Product stack is Rust kernel + CalTraining Vite SPA.** HTTP, MCP, queues,
   schedules, outbox, SSE, RBAC, audit, auth, mail, embeddings, LLM loop,
   and connectors run in **`orbiteusd`**. UI is Vite + React Router + shadcn
   (ADR-0035).
2. **Action runtime is `rust` only.** Custom logic is `module:` handlers.
3. **No Python process, no sidecar, no `runtime = python`.**
4. **Persistence is SeaORM** on sqlx (ADR-0034), not sqlx-only.
5. **Do not copy Laravel’s app shape** (handlers + Inertia). Orbiteus is
   an engine: TOML objects → generated API + hand-built screens.

System status tiles: [ADR-0033](./0033-system-status-rust-next.md) (amended
by [ADR-0034](./0034-axum-seaorm-substrate.md)).

## Historical mapping (void)

The original 1.x → 2.0 tile table in this ADR listed a Python sidecar,
sqlx-without-ORM, and Vite. **Do not implement it.** Use ADR-0033 tiles.

## Consequences

- Default deploy: `orbiteusd`, `orbiteusd worker`, Vite SPA, Postgres, Redis.
  No CPython.
- DX: objects declared in TOML; APIs generated; extra behaviour is Rust
  `module:` actions.
- Laravel Rust is a peer in the Axum performance class, not a template.

## Alternatives considered

- Python as domain language — rejected (half-measure).
- Opt-in Python sidecar — rejected by product owner (ADR-0033).
- Inertia / Laravel-style SSR — rejected (ADR-0028 workplace routes).
- Homegrown ORM / sqlx-only — rejected (ADR-0034 SeaORM).
- PyO3 in-process — rejected.

## References

- Laravel Rust announcement (2026-12-01): framework *addition*, PHP line continues.
- [04-kernel-rust.md](../04-kernel-rust.md)
- [05-worker-python.md](../05-worker-python.md)
- [24-actions-runtime.md](../24-actions-runtime.md)
- [10-mcp-and-ai.md](../10-mcp-and-ai.md)
