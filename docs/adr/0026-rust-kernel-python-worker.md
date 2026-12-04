# ADR-0026: Rust kernel (HTTP/MCP)

- **Status:** Superseded in part by [ADR-0033](./0033-system-status-rust-next.md)
  (no Python process) and [ADR-0034](./0034-axum-seaorm-substrate.md)
  (Axum + SeaORM). **Kernel-in-Rust still stands.**
- **Date:** 2026-11-29
- **Deciders:** Engineering on `orbiteus-2.0`
- **Context tags:** backend, rust, 2.0
- **Supersedes (2.0 line):** ADR-0011 (Gunicorn as public server),
  ADR-0013 (Celery as the default async fabric)

> **Implementers:** do not add a Python worker. Follow ADR-0033, ADR-0034,
> ADR-0035 (Vite SPA), ADR-0036 (white-label).

## Context

2.0 public HTTP and MCP must be Rust (`orbiteusd`). Celery is not the
async fabric. An earlier draft kept an optional Python worker; that is
void.

## Decision (binding)

1. Public API and MCP run in **`orbiteusd` (Rust)**. No PyO3.
2. **No Python process** in 2.0 (ADR-0033).
3. Celery is not used. Outbox + `orbiteusd worker` + `orbiteusd scheduler`.
4. Substrate: Axum + SeaORM (ADR-0034).

## Historical (void)

Optional `runtime = python` worker; default compose without Python as a
marketing bar rather than a product ban.

## References

- [04-kernel-rust.md](../04-kernel-rust.md)
- [ADR-0033](./0033-system-status-rust-next.md)
- [ADR-0034](./0034-axum-seaorm-substrate.md)
