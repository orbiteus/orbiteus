# 08 — Communication

## Protocol map

| From → to | Protocol | Auth | Notes |
|-----------|----------|------|--------|
| Browser → nginx | HTTPS (TLS 1.3, hybrid **`X25519MLKEM768`**) | cookie | SPA static + `/api` `/mcp`; [45](./45-pqc.md) |
| SPA → `orbiteusd` | REST JSON (`/api/v2`), OpenAPI 3.1 | cookies `orb_at`/`orb_rt` + CSRF header | [19](./19-api-contract.md), [20](./20-auth-sessions.md) |
| Assistant → `orbiteusd` | MCP, Streamable HTTP at `/mcp` | PAT (phase 1), OAuth 2.1 (phase 2) | [25](./25-mcp-server.md) |
| Script / M2M → `orbiteusd` | REST | Bearer JWT or PAT | no cookie, no CSRF |
| `orbiteusd` → Postgres | SeaORM / sqlx (TLS optional) | DB role | ADR-0034 |
| `orbiteusd` → Redis | RESP | password/ACL | pub/sub, rate limits |
| `orbiteusd` → source systems | connector-specific (`http_json`: HTTPS JSON, rustls hybrid KEM) | secrets AES-GCM at rest | [27](./27-connectors.md), [45](./45-pqc.md) |

## REST (human SPA)

```
https://{host}/api/v2/objects/{module}/{object}[/{id}]
https://{host}/api/v2/actions/{action_id}
https://{host}/api/v2/realtime/sse
```

OpenAPI is built by the kernel at boot. `orbiteus-web` generates types with
`openapi-typescript` and calls the API with `openapi-fetch`.

## MCP (assistant)

Tools are **exactly** the action catalogue the principal may invoke, plus
three read tools. No MCP resources in 2.0.0. The kernel never exposes an
"AI-only" API that skips RBAC.

## Sequence — “shortages + email + return proposals”

```mermaid
sequenceDiagram
    autonumber
    actor User
    participant Asst as Assistant
    participant MCP as orbiteusd MCP
    participant Ont as Ontology
    participant W as module handler (Rust)
    participant ERP as ERP connector
    participant Mail as Mail action

    User->>Asst: Count today's inbound shortages; email report; propose returns
    Asst->>MCP: tools/call inbound__query_shortages {date}
    MCP->>Ont: builtin:search + RBAC row filter
    Ont-->>MCP: rows
    MCP-->>Asst: items
    Asst->>MCP: tools/call inbound__draft_return_proposals {delivery_id}
    MCP->>W: module:inbound.draft_return_proposals
    W->>Ont: SeaORM + RBAC as user
    W-->>MCP: proposals + effects
    MCP-->>Asst: proposals
    Asst->>MCP: tools/call inbound__email_shortage_report {date, to}
    MCP->>Mail: outbox mail.send
    Asst->>MCP: tools/call inbound__create_erp_return {supplier_id, lines}
    MCP-->>Asst: CONFIRMATION REQUIRED + confirm_token
    Asst-->>User: "Create return for ACME, 3 lines?"
    User->>Asst: yes
    Asst->>MCP: tools/call inbound__create_erp_return {..., confirm_token}
    MCP->>ERP: outbox connector.call create_return
    MCP-->>Asst: run_id, status queued
    Asst-->>User: report + return queued
```

Tool names and schemas come from [31-recipe-new-module.md](./31-recipe-new-module.md).

## Sequence — SPA dedicated screen (no registry)

```mermaid
sequenceDiagram
    actor User
    participant SPA as orbiteus-web
    participant API as orbiteusd REST
    participant PG as Postgres

    User->>SPA: /inbound
    Note over SPA: Route is compiled in App.tsx, not discovered
    SPA->>API: GET /api/v2/objects/inbound/shortage?received_on=… (cookie)
    API->>PG: SQL + tenant + RBAC row filter
    PG-->>API: rows
    API-->>SPA: JSON
    SPA-->>User: shadcn table
```

## Failure and idempotency

- Mutations accept `Idempotency-Key`; MCP calls always get a kernel-issued
  key ([22-audit-outbox-idempotency.md](./22-audit-outbox-idempotency.md)).
- Action timeout ⇒ run `failed`, `504 action.timeout`; no automatic retry.
- Source-system writes go through the outbox (retry with backoff, dead after
  12 attempts); users see the run status via `/action-runs/{id}` and SSE.
