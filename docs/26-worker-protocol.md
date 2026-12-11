# 26 — Background work protocol

Custom logic is a Rust `module:` handler compiled into `orbiteusd`
([24-actions-runtime.md](./24-actions-runtime.md)). Background work is
`orbiteusd worker` draining the outbox. There is no delegated worker JWT
and no `ORB_WORKER_URL`.
