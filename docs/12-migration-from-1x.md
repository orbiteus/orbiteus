# 12 — Migration from 1.x

1.x (`v1.1.x`, FastAPI, Next, Mantine, auto-UI) stays **cloneable in git**
(tags `v1.1.x`, this historical tree). It is **not** a second product on
the website ([ADR-0038](./adr/0038-one-orbiteus-rust-public.md)).

Until 2.0 GA, GitHub `main` may still be 1.x. At GA, default `main` is the
Rust engine. 2.0 is implemented greenfield (new GitLab project still named
**Orbiteus**, not a dual brand).

## Keep (ideas / data)

- PostgreSQL 16, Redis 7, pgvector, tenant_id, declarative per-module RBAC
  (YAML in 1.x → `access.toml` in 2.0), audit semantics
- httpOnly cookies
- Outbox pattern, SSE+Redis
- BYOK, MCP *as a direction* (implementation moves into kernel)
- Module **directories** and `depends_on`

## Replace

| 1.x | 2.0 |
|-----|-----|
| `backend/` FastAPI | `orbiteusd` |
| `admin-ui` Next+Mantine | `orbiteus-web` CalTraining Vite + shadcn |
| `portal-ui` Next | routes in same SPA (default) |
| AutoRouter UI + JSON views | explicit SPA screens |
| Celery default | `orbiteusd worker` + outbox |
| Gunicorn | Axum in `orbiteusd` |
| `@orbiteus/i18n` required | i18next |

## Do not port source

2.0 code is written new ([41](./41-build-methodology.md)). Keep 1.x trees
on the branch for reference and for **T25 data import** only. Replacing a
Python module with a similarly named Rust file is not a task.

## Do not dual-run public API

During cut-over, **one** public origin. Either 1.x FastAPI or 2.0
`orbiteusd` behind nginx — not both interpreting `/api` with different
RBAC.

## Phases

The executable plan with task cards is
[32-implementation-plan.md](./32-implementation-plan.md) (T00–T40).
Feature-by-feature mapping of 1.x to 2.0: [37-parity-with-1x.md](./37-parity-with-1x.md).
Data migration of tenants, users (bcrypt hashes kept), and role
assignments is task **T25** (`orbiteusd import-v1`).

Object data from 1.x modules (e.g. CRM) is **not** migrated automatically:
2.0 modules define new canonical objects. Write a one-off script per
deployment if needed.
