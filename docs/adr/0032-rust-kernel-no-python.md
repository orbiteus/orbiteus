# ADR-0032: Rust kernel + SPA (no Python process)

- **Status:** Accepted; **no-Python process superseded by
  [ADR-0033](./0033-system-status-rust-next.md)**; **UI host is
  [ADR-0035](./0035-vite-spa-not-mantine.md)** (Vite SPA,
  not Next.js). Kernel-in-Rust and generated APIs from model TOML still stand.
- **Date:** 2026-12-03
- **Deciders:** Product owner; engineering on `orbiteus-2.0`
- **Context tags:** stack, rust, python, frontend, 2.0
- **Supersedes (2.0 line):** the “Python for business logic” identity in
  ADR-0026 and ADR-0031 §3; default `runtime = "python"` actions; the
  statement that the built-in agent/chat LLM loop lives in Python.
- **Does not supersede:** ADR-0025, ADR-0028, ADR-0031 functional parity.
  UI host and “no Python at all” are ADR-0033. ORM is ADR-0034.

> **Implementers:** there is **no** Python worker process. Follow ADR-0033, ADR-0034, ADR-0035.

## Context

ADR-0026 kept an optional Python worker so messy domain rules, vendor SDKs,
and LLM glue could ship without waiting on Rust. That was a delivery hedge.
It is the wrong product identity: two languages on the happy path, two
deploys, two failure modes.

A generic Axum full-stack web framework is **not** our app shell. Orbiteus
is an engine: TOML objects → generated API + hand-built screens.

Orbiteus already is batteries-included **operational** software
(registry, AutoRouter, YAML RBAC, audit, SSE, MCP/AI, outbox).
This engine keeps that surface on a compiled kernel plus a Vite SPA. An
opt-in Python process was considered and **rejected** (ADR-0033).

## Decision (binding — as amended by 0033 / 0034)

1. **Product stack is Rust kernel + Vite SPA.** HTTP, MCP, queues,
   schedules, outbox, SSE, RBAC, audit, auth, mail, embeddings, LLM loop,
   and connectors run in **`orbiteusd`**. UI is Vite + React Router + shadcn
   (ADR-0035).
2. **Action runtime is `rust` only.** Custom logic is `module:` handlers.
3. **No Python process, no `runtime = python`.**
4. **Persistence is SeaORM** on sqlx (ADR-0034), not sqlx-only.
5. **Do not copy another framework’s app shape.** Orbiteus is
   an engine: TOML objects → generated API + hand-built screens.

System status tiles: [ADR-0033](./0033-system-status-rust-next.md) (amended
by [ADR-0034](./0034-axum-seaorm-substrate.md)).

## Historical mapping (void)

The original tile table in this ADR listed a Python worker,
sqlx-without-ORM, and Vite. **Do not implement it.** Use ADR-0033 tiles.

## Consequences

- Default deploy: `orbiteusd`, `orbiteusd worker`, Vite SPA, Postgres, Redis.
  No CPython.
- DX: objects declared in TOML; APIs generated; extra behaviour is Rust
  `module:` actions.

## Alternatives considered

- Python as domain language — rejected (half-measure).
- Opt-in Python worker — rejected by product owner (ADR-0033).
- SSR app-shell from a generic web framework — rejected (ADR-0028 workplace routes).
- Homegrown ORM / sqlx-only — rejected (ADR-0034 SeaORM).
- PyO3 in-process — rejected.

## References

- [04-kernel-rust.md](../04-kernel-rust.md)
- [05-worker-python.md](../05-worker-python.md)
- [24-actions-runtime.md](../24-actions-runtime.md)
- [10-mcp-and-ai.md](../10-mcp-and-ai.md)
