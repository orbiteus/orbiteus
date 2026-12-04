# 26 — Python worker protocol — **removed**

[ADR-0033](./adr/0033-system-status-rust-next.md) and
[ADR-0034](./adr/0034-axum-seaorm-substrate.md) removed the Python worker.

Custom logic is a Rust `module:` handler compiled into `orbiteusd`
([24-actions-runtime.md](./24-actions-runtime.md)). Background work is
`orbiteusd worker` draining the outbox. There is no `/v1/execute`, no
delegated worker JWT, and no `ORB_WORKER_URL`.
