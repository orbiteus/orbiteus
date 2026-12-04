# ADR-0033: System status is Rust + Next.js/React; no Python tiles

- **Status:** Accepted for **no Python** and engine tiles. **UI host
  (Next.js) superseded by [ADR-0035](./0035-caltrain-frontend-not-mantine.md)**
  (Vite SPA as CalTraining). Persistence tiles: ADR-0034.
- **Date:** 2026-12-03
- **Deciders:** Product owner
- **Context tags:** stack, frontend, system-status, 2.0
- **Supersedes (2.0 line):** ADR-0027 (Vite as the UI host); ADR-0032 §3
  (Python sidecar as a product/runtime tile); any 2.0 System status mapping
  that still names Python, FastAPI, Uvicorn, SQLAlchemy, Alembic, Pydantic,
  or Celery as 2.0 components.
- **Does not supersede:** ADR-0025; ADR-0027 *UI kit* (Tailwind, shadcn,
  TanStack Query, RHF, Zod, openapi-fetch, i18next) — those stay **on
  Vite** ([ADR-0035](./0035-caltrain-frontend-not-mantine.md)); ADR-0028
  (no auto-generated menus); ADR-0031 functional parity.

> **Implementers:** do **not** add Next.js. UI host is ADR-0035 (CalTraining
> Vite SPA). This ADR’s Next.js host wording below is **void**. Keep
> no-Python, engine System status tiles, and ADR-0034 persistence.

## Context

The 1.x → 2.0 mapping in ADR-0032 was a *migration* table. It still named
Python libraries so implementers would know what died. That reads as if
SQLAlchemy, FastAPI, or a Python sidecar remain on the 2.0 System status
screen. They do not.

The product owner requires the 2.0 stack and the Technical → System status
screen to show **only** Rust kernel components, data stores, and a
**Next.js + React** frontend. No CPython process, no Python tile, no
“sidecar if enabled.”

Vite (ADR-0027 host) is replaced by Next.js as the UI server/bundler.
CalTraining remains the **component** shape (shadcn/Tailwind), not the
bundler.

## Decision

1. **Two deployables:** `orbiteusd` (Rust) and `orbiteus-web` (Next.js +
   React). There is no `orbiteus-sidecar`, no `runtime = "python"`, no
   PyO3, no FastAPI in 2.0.
2. **Frontend host is Next.js** (current production-stable, same React 19
   line as 1.x). One app: workplace + portal scope. Routes are source
   files under `orbiteus-web/` (App Router). The kernel still does not
   push menus (ADR-0028).
3. **UI kit stays CalTraining-shaped:** Tailwind 4, shadcn/Radix, TanStack
   Query, react-hook-form, Zod, openapi-fetch, i18next, sonner, lucide.
   **Not** Mantine, **not** Vite as the app host, **not** a second portal
   app.
4. **`GET /api/v2/system/status` and `/admin/system` list only the tiles
   below.** 1.x Python names never appear, even as “replaced by” labels
   in the UI.

## 2.0 System status tiles (this is the screen)

### Runtime

| Tile | What it is |
|------|------------|
| Orbiteus | Product version from `orbiteusd` |
| Rust | Toolchain from `rust-toolchain.toml` |
| Axum | HTTP + MCP router |
| Tokio | Async runtime |

### Persistence

| Tile | What it is |
|------|------------|
| SeaORM | ORM (SQLAlchemy analogue; [ADR-0034](./0034-axum-seaorm-substrate.md)) |
| sqlx | Driver under SeaORM (asyncpg analogue) |
| sea-orm-migration | Migrations (Alembic analogue), from model TOML |
| serde | JSON in/out |
| JSON Schema | Action input/output validation |

### Data services

| Tile | What it is |
|------|------------|
| PostgreSQL 16 | Durable store |
| pgvector | Embeddings / semantic search |
| Redis 7 | Cache, SSE fan-out, rate limit, JTI |
| Cache | Kernel cache API |
| PgBouncer | Shown when used; otherwise omitted (not a Python leftover) |

### Engine

| Tile | What it is |
|------|------------|
| Module Registry | TOML modules |
| RBAC | `access.toml` |
| Audit log | Mandatory audit |
| EventBus | Domain events + Redis |
| Realtime (SSE) | Workplace live updates |
| Auth (JWT + 2FA) | httpOnly cookies, TOTP, PAT, OIDC |
| Prometheus | `/metrics` |

### AI layer

| Tile | What it is |
|------|------------|
| Module AI config | Model TOML |
| Command palette | Next.js `cmdk` |
| Agent definitions | `orbiteus-ai` |
| BYOK credentials | Kernel secret box |
| Credential encryption | `aes-gcm` |
| Embeddings pipeline | `orbiteus-knowledge` |
| Agent run ledger | Kernel tables |
| Provider adapters | Rust `reqwest` |
| Agent tooling | Actions = MCP tools |

### Async

| Tile | What it is |
|------|------------|
| Outbox | `kernel_outbox` |
| Kernel worker | `orbiteusd worker` |
| Scheduler | `orbiteusd scheduler` (croner) |

### Infrastructure

| Tile | What it is |
|------|------------|
| nginx | TLS / reverse proxy when used |
| Docker Compose | Compose stack |

### Frontends

| Tile | What it is |
|------|------------|
| Vite | `orbiteus-web` bundler ([ADR-0035](./0035-caltrain-frontend-not-mantine.md)) |
| React | UI runtime |
| React Router | Source routes |
| Tailwind + shadcn | Workplace chrome |
| Admin | Workplace routes |
| Portal | Same SPA, `portal` RBAC scope |

## Deleted from the product (not tiles, not compose)

Python, FastAPI, Uvicorn, Gunicorn, SQLAlchemy, asyncpg, Alembic, Pydantic,
Celery, Celery Beat, Celery Worker, Mantine, Next.js as the 2.0 UI host,
`orbiteus-sidecar`, `runtime = "python"`.

Vendor SDKs that exist only in Python are **out of process and out of
Orbiteus**: a connector talks HTTP to them, or they get a Rust crate. They
are not a System status component.

## Consequences

- `orbiteus-web` is a Next.js app with rewrites to `orbiteusd` (`/api`,
  `/mcp`, SSE). Session cookies stay httpOnly (ADR-0017 / 2.0 auth doc).
- Default compose: `orbiteusd`, `orbiteusd` worker process, `db`, `redis`,
  `web` (Next start or standalone output), optional nginx.
- Numbered 2.0 chapters and ADRs 0026–0032 are amended to this ADR.

## Alternatives considered

- Keep Vite SPA (ADR-0027 host) — rejected by product owner: Next.js + React.
- Keep a Python sidecar tile “off by default” — rejected: still a Python
  product component.
- Keep Mantine on Next — rejected: shadcn/Tailwind from the CalTraining
  kit, Next only as host.

## References

- [03-stack-and-versions.md](../03-stack-and-versions.md)
- [06-frontend.md](../06-frontend.md)
- [04-kernel-rust.md](../04-kernel-rust.md)
