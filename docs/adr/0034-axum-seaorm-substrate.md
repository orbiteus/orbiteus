# ADR-0034: Substrate is Axum + SeaORM; Orbiteus does not invent a framework or ORM

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-03
- **Deciders:** Product owner
- **Context tags:** stack, orm, positioning, 2.0
- **Supersedes (2.0 line):** “no ORM / sqlx-only persistence” in ADR-0032
  and the System status Persistence tiles in ADR-0033 that listed sqlx as
  the SQLAlchemy replacement.
- **Does not supersede:** ADR-0025 (engine / operational layer); ADR-0033
  (no Python); ADR-0035 (CalTraining Vite SPA); model TOML as the object SSOT
  (ADR-0031).

## Context

Orbiteus is a **development engine** one layer above web frameworks. 1.x
did not write a Python web framework or an ORM: it sat on **FastAPI +
SQLAlchemy 2 + Alembic + asyncpg** and shipped registry, AutoRouter, RBAC,
audit, MCP, modules. 2.0 must do the same move in Rust, not compete with
Axum, Loco, Laravel Rust, Diesel, or SeaORM.

sqlx-only (ADR-0032) was a performance hedge that forced us to invent
repository/query/migration machinery SQLAlchemy already gave 1.x. That is
the wrong altitude.

## Decision

1. **HTTP substrate = Axum 0.8 + Tokio** (the FastAPI/Starlette analogue).
   We do not write a router framework. We do not adopt Loco or Laravel Rust
   as the app shell — those are **peer frameworks** in the Rails/Laravel
   category; wrapping them would fight our module TOML, RBAC, MCP, and
   “engine on top” story.
2. **Persistence substrate = SeaORM 2 (async ORM on sqlx)** — the
   SQLAlchemy analogue: entities, relations, ActiveModel, pagination,
   loaders, transactions. **sqlx remains the driver** (asyncpg analogue)
   for bulk SQL, `COPY`, and compile-checked hot paths. We do not write an
   ORM.
3. **Migrations = `sea-orm-migration` + `sea-orm-cli`**, driven by
   `orbiteusd make-migration` from **model TOML** (engine layer). Alembic
   analogue is SeaORM migrations, not a homegrown migrator.
4. **Engine layer (our product)** stays above both: module registry, TOML
   → SeaORM entity + REST + OpenAPI + TS types + RBAC + audit + SSE + MCP
   tools, actions, connectors, AI workplace. Business logic is written
   against SeaORM entities and Rust actions, not against a custom query
   DSL we maintain.

## 1.x substrate → 2.0 substrate

| 1.x (bought) | 2.0 (bought) | Role |
|--------------|--------------|------|
| FastAPI / Starlette | Axum | HTTP |
| Uvicorn / Gunicorn | Tokio | serve |
| SQLAlchemy 2 | **SeaORM 2** | ORM |
| asyncpg | **sqlx** (SeaORM’s backend) | driver |
| Alembic | **sea-orm-migration** | migrations |
| Pydantic | serde + JSON Schema | payloads |

## System status Persistence tiles (replaces ADR-0033 table)

| Tile | What it is |
|------|------------|
| SeaORM | ORM (entities, relations, ActiveModel) |
| sqlx | Driver under SeaORM; raw SQL when we ask for it |
| sea-orm-migration | Migrations |
| serde | JSON in/out |
| JSON Schema | Action input/output |

## Consequences

- `orbiteus-store` uses `DatabaseConnection` / SeaORM `Entity` types.
  Generated objects from model TOML are SeaORM entities, not ad-hoc
  `sqlx::FromRow` structs (those are allowed only on bulk/hot SQL).
- Million-row sync may still use sqlx/`COPY`/`UNNEST` inside the engine;
  that is an optimization, not the default CRUD path.
- Public copy: Orbiteus is an **engine on Axum + SeaORM + Vite/React**, not
  “a Rust web framework.”

## Alternatives considered

- **sqlx only** — rejected: we would own ORM-shaped code. Wrong altitude.
- **Diesel + diesel-async** — rejected: sync core, steeper DSL, worse
  FastAPI-shaped pairing with Axum than SeaORM.
- **Loco** — rejected: batteries-included **framework** (jobs, auth,
  generators, app layout). Same category we refuse to compete in; it would
  collide with our registry/RBAC/MCP.
- **Laravel Rust** — rejected: new generic full-stack framework (beta),
  same category, wrong brand for an engine.
- **Write our own ORM** — rejected by product owner.

## References

- SeaORM 2.x (2026) on sqlx 0.9, Axum examples in upstream CI.
- [03-stack-and-versions.md](../03-stack-and-versions.md)
- [01-positioning.md](../01-positioning.md)
