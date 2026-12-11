# 05 — Background work

There is **no extra Python process**. Queues and schedules run as
`orbiteusd worker` / `orbiteusd scheduler` in the same image
([ADR-0033](./adr/0033-system-status-rust-next.md)).

Actions are Rust `builtin:` and `module:` handlers
([24-actions-runtime.md](./24-actions-runtime.md)).
