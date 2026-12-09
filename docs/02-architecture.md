# 02 — Target architecture

## C4 — system context

```mermaid
C4Context
    title Orbiteus 2.0 — system context
    Person(user, "Employee", "SPA, personal agents, or MCP assistant")
    Person(admin, "Admin", "IAM, connectors, audit")
    System(assistant, "AI assistant", "Claude, ChatGPT, or any MCP client")
    System_Boundary(orb, "Orbiteus 2.0") {
        System(kernel, "orbiteusd", "Rust — API, MCP, RBAC, queues, AI")
        System(web, "orbiteus-web", "Vite SPA CalTraining — explicit routes")
    }
    System_Ext(erp, "ERP / WMS / CRM", "Systems of record")
    SystemDb_Ext(pg, "PostgreSQL 16 + pgvector")
    SystemDb_Ext(redis, "Redis 7")

    Rel(user, web, "HTTPS hybrid ML-KEM")
    Rel(admin, web, "HTTPS hybrid ML-KEM")
    Rel(assistant, kernel, "MCP + OAuth")
    Rel(web, kernel, "REST + SSE, session cookie")
    Rel(kernel, pg, "SQL")
    Rel(kernel, redis, "cache, pub/sub, rate limit")
    Rel(kernel, erp, "Connector sync + write-back")
```

Same diagram as a flowchart (renders everywhere Mermaid C4 is missing):

```mermaid
flowchart TB
  subgraph Actors
    U[Employee]
    A[AI assistant]
  end
  subgraph Orbiteus2["Orbiteus 2.0"]
    WEB["orbiteus-web\nVite · React · shadcn"]
    K["orbiteusd\nRust · Axum · Tokio"]
  end
  PG[(PostgreSQL 16\npgvector)]
  RD[(Redis 7)]
  ERP[ERP / WMS / CRM]

  U -->|HTTPS hybrid ML-KEM| WEB
  A -->|MCP + OAuth| K
  WEB -->|REST + SSE\ncookie| K
  K --> PG
  K --> RD
  K --> ERP
```

## C4 — containers (runtime)

| Container | Language | Image / binary | Required in default compose |
|-----------|----------|----------------|-----------------------------|
| `orbiteusd` | **Rust 1.100+**, edition 2024, Axum 0.8, Tokio 1.54 | distroless image, port 8080 | **Yes** |
| `orbiteus-web` | **Vite 8**, React 19, TypeScript 7, shadcn | static `dist/` + nginx | **Yes** |
| `db` | PostgreSQL 16 | `pgvector/pgvector:pg16` | **Yes** |
| `redis` | Redis 7 | `redis:7-alpine` | **Yes** |
| `nginx` | nginx + OpenSSL ≥ 3.5 | TLS 1.3 hybrid ML-KEM, SPA, proxy `/api` `/mcp` | **Yes** (prod), optional in dev |

Exact versions: [03-stack-and-versions.md](./03-stack-and-versions.md).

## Component view — kernel

```mermaid
flowchart LR
  subgraph HTTP["orbiteusd"]
    GW[Axum HTTP + MCP transport]
    AUTH[Session / JWT / OAuth]
    RBAC[RBAC + tenant]
    OBJ[Canonical store]
    ACT[Action dispatcher]
    AUD[Audit]
    OB[Outbox]
    CON[Connector ports]
    KN[Knowledge: files, chunks, search]
  end
  GW --> AUTH --> RBAC
  RBAC --> OBJ
  RBAC --> ACT
  RBAC --> KN
  ACT --> AUD
  ACT --> OB
  ACT --> CON
  OBJ --> AUD
  OB --> KN
```

## What 2.0 deliberately drops from 1.x architecture

- FastAPI / Gunicorn as the public API (ADR-0011 superseded **on the 2.0 line**).
- Mantine, Next.js as UI host, JSON views / ORM field-loop forms (ADR-0035).
- Module registry **pushing menus and generic CRUD into the SPA**.
- Python anywhere in 2.0 (ADR-0033).
- Homegrown ORM; SeaORM is the bought substrate (ADR-0034).

Celery is replaced by **`orbiteusd worker`** draining the kernel outbox.

## Repository layout (target)

```
crates/                # Rust workspace — 10 crates, see 14-repository-layout.md
  orbiteus-core/ orbiteus-store/ orbiteus-auth/ orbiteus-modules/
  orbiteus-rbac/ orbiteus-connectors/ orbiteus-actions/ orbiteus-mcp/
  orbiteus-http/ orbiteusd/
modules/               # product boundary (see 07-modules.md, 18-module-format.md)
orbiteus-web/          # CalTraining Vite SPA (workplace + portal)
docs/2.0/
```

1.x `backend/` and `admin-ui/` remain until migration cut-over
([12-migration-from-1x.md](./12-migration-from-1x.md)).
