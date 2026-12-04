# 07 — Modules (structure kept, auto-UI removed)

## Decision in one sentence

**Physical module directories stay. Automatic frontend registration
goes away.** A module is a backend package (TOML + SeaORM + optional Rust
actions). Screens are written in `orbiteus-web` on purpose.

## Why auto-UI is gone

1.x sold “enable CRM → sidebar and generic CRUD appear”. That fought the
real product: a **layer** with **dedicated** operational screens and MCP
as the primary workplace. Magic UI also forced JSON views, catch-all
routes, and a second source of truth for navigation.

If you need a screen, you add a route. If you only need AI/actions, you
ship `access.toml` + `actions.toml` and **no** page.

## Directory (unchanged idea, 2.0 files)

```
modules/<name>/
  module.toml               # name, version, depends_on
  model/<object>.toml       # canonical object schemas (kernel compiles)
  migrations/NNNN_*.sql     # creates m_<name>_<object> tables
  security/access.toml      # roles, grants, record rules — kernel enforces
  actions.toml              # MCP tools / buttons (runtime: rust)
  connectors/<type>.toml    # optional — sync field mapping
  src/                      # optional — Rust module: handlers
  docs/spec.md              # required before implementation
```

Exact file formats: [18-module-format.md](./18-module-format.md).
Full example: [31-recipe-new-module.md](./31-recipe-new-module.md).

## What the kernel builds automatically from a module

Define an object **once** in `model/<object>.toml`; the kernel derives the
rest (parity with 1.x auto-generation, [37](./37-parity-with-1x.md)):

| From the model TOML | Built automatically |
|---------------------|---------------------|
| fields, types, `required`, `unique`, `ref` | SQL migration (`orbiteusd make-migration`), validation |
| the object itself | REST CRUD + list query + `expand` + aggregate + attachments |
| the object itself | OpenAPI paths ⇒ generated TypeScript client in the SPA |
| `access.toml` | RBAC on every endpoint, tool, and agent call |
| every mutation | audit row, realtime event, matching webhooks |
| `ai_visible`, `embed_fields` | MCP and agent read/aggregate/semantic tools |
| `sequence` | document numbers |
| `seed/*.toml` | default records per tenant |
| `actions.toml` | REST action endpoint, MCP tool, agent tool, ⌘K dialog, schedules |

Not built automatically: object screens. Generate a starting screen with
`pnpm scaffold <module>.<object> --kind list|form|kanban`
([39 F19](./39-parity-features-product.md#f19--screen-scaffolding-cli-replacement-for-auto-ui)).

**Not required:** `views/*.json`, `view/config.py`, menu seeders,
`register_menus()`.

Cross-module **imports between modules** remain forbidden (a handler in
`modules/a` never imports `modules/b`). Communication =
`ref` fields (target module in `depends_on`), kernel APIs, actions.

## Who owns the UI

| Need | Where |
|------|--------|
| List/kanban/calendar for a process | `orbiteus-web` explicit route |
| “Just let the agent do it” | `actions.toml` only |
| Settings table used twice a year | optional screen, or MCP only |

Optional later: `orbiteus codegen ui` scaffolding — a **CLI**, not a
runtime registry.

## Module lifecycle (backend only)

```mermaid
sequenceDiagram
    participant Dev as Developer
    participant FS as modules/foo
    participant K as orbiteusd boot
    participant SPA as orbiteus-web

    Dev->>FS: spec.md + module.toml + model/*.toml + access.toml + actions.toml
    Note over SPA: Dev adds routes only if a screen is wanted
    K->>FS: load manifests, compile RBAC + actions
    K-->>K: MCP tools/list includes foo actions
    SPA-->>K: never asks “which menus did modules register”
```
