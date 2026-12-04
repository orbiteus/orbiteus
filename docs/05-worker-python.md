# 05 — Python worker / sidecar — **removed**

[ADR-0033](./adr/0033-system-status-rust-next.md) removes Python from the
2.0 product. There is no `orbiteus-worker`, no `orbiteus-sidecar`, and no
`runtime = "python"`.

Queues and schedules: `orbiteusd worker` and `orbiteusd scheduler`.
Actions: Rust `builtin:` and `module:` handlers ([24-actions-runtime.md](./24-actions-runtime.md)).

Historical protocol notes in [26-worker-protocol.md](./26-worker-protocol.md)
are not a 2.0.0 deliverable.
