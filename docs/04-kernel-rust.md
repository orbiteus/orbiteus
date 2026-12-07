# 04 — Kernel (`orbiteusd`) — Rust

The kernel **is the engine**, sitting on **Axum + SeaORM** (ADR-0034). It is
not a competitor to those libraries. Public copy “written in Rust” is true
because this process serves **all** MCP, REST, queues, and the LLM loop.

## Responsibilities

| Area | Behaviour |
|------|-----------|
| HTTP | REST `/api/v2` + OpenAPI 3.1 built at boot — [19](./19-api-contract.md) |
| MCP | Tools = **actions** + 3 read tools — [25](./25-mcp-server.md) |
| Authn | Cookie session (SPA), PAT/OAuth (assistants), JWT (M2M) — [20](./20-auth-sessions.md) |
| Authz | Tenant + `security/access.toml` compiled into `PolicySet` — [21](./21-rbac-engine.md) |
| Objects | SeaORM entities + tables `m_<module>_<object>`, generic CRUD — [17](./17-data-model.md) |
| Actions | Built-in and `module:` Rust handlers — [24](./24-actions-runtime.md) |
| Audit | Every mutation and action call; `actor` ∈ {user, ai, system} — [22](./22-audit-outbox-idempotency.md) |
| Outbox | Durable side effects (mail, connector calls, knowledge ingestion), drained in-kernel |
| Knowledge | Documents, chunking, embeddings, semantic search — [35](./35-knowledge-layer.md) |
| Connectors | Rust trait objects; built-in `http_json` — [27](./27-connectors.md) |
| TLS (outbound) | rustls aws-lc-rs, hybrid `X25519MLKEM768` — [45](./45-pqc.md) |
| Realtime | SSE; Redis pub/sub between replicas — [23](./23-realtime-cache-ratelimit.md) |

Crate split and dependency rules: [14-repository-layout.md](./14-repository-layout.md).

## Non-responsibilities

- Rendering UI, menus, or JSON view registries.
- Hosting CPython or writing an ORM / web framework.
- Vendor SDKs that only exist in Python (out of process, not a product tile).

## Action dispatch

```mermaid
sequenceDiagram
    actor Caller as SPA or MCP client
    participant K as orbiteusd
    participant RBAC as RBAC
    participant AUD as Audit
    participant SoR as ERP connector

    Caller->>K: Action X + payload + auth
    K->>RBAC: allow(principal, action, record)?
    alt deny
        K-->>Caller: 403
    else allow
        K->>AUD: begin
        K->>SoR: SeaORM / connector
        K->>AUD: commit + outbox
        K-->>Caller: 200 result
    end
```

## Dignity bar (Rust-native)

Default `docker compose up`:

- processes: `orbiteusd`, `postgres`, `redis`, nginx+SPA
- `ps` inside API container: **no `python`**
- MCP `tools/list` served by `orbiteusd`

Until this bar is green, marketing must say “2.0 kernel in Rust”, not
“Rust-native framework”.
