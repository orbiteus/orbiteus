# ADR-0037: Greenfield assembly, not a source port

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-04
- **Deciders:** Product owner
- **Context tags:** methodology, delivery, 2.0
- **Supersedes (2.0 line):** any plan to transpile `backend/` or
  `admin-ui/` into Rust / Vite SPA TSX line by line.
- **Does not supersede:** functional parity (ADR-0031); substrate
  (ADR-0034); Vite SPA (ADR-0035); white-label (ADR-0036).
  Optional **data** import remains T25.

## Context

Translating a FastAPI + SQLAlchemy + Mantine + JSON-view tree
file-by-file would recreate the same disease: generic ORM forms, catch-all
routes, and a stack that fights agents. This product is a **different
altitude**: bought HTTP/ORM/UI kit, **our** engine on top.

The work is: pick the frozen components, stitch them into two processes,
write the Orbiteus core (registry, TOML → API, RBAC, actions, MCP, screens).
The **behaviour catalogue** is [37](../37-parity-map.md), not a
codebase to rewrite.

## Decision

1. **Do not port another source tree.** Do not copy Python modules, Mantine pages,
   JSON views, or AutoRouter into this engine.
2. **Assemble the substrate** from [03-stack-and-versions.md](../03-stack-and-versions.md)
   (Axum, SeaORM, Tokio, Postgres, Redis, Vite, React Router, shadcn, …).
3. **Stitch** compose, nginx, cookies, OpenAPI → TS types, `app.toml`.
4. **Write the core** against that stitch, from `docs/2.0` specs and task
   cards T00–T40. SPA pages follow Vite SPA **shape**, not another product’s
   domain screens.
5. When 37/38/39 are silent on a required behaviour, **write
   the behaviour into `docs/`** in the same MR — still do not copy an
   implementation from elsewhere.

Playbook: [41-build-methodology.md](../41-build-methodology.md).

## Consequences

- Faster, cleaner kernel; no inherited JSON-view / Mantine habits.
- Parity is tested against the catalogue and `import-v1`, not against
  matching file names.
- Agents that start from `backend/orbiteus_core/` are out of policy.

## Alternatives considered

- Incremental rewrite inside `backend/` — rejected: two languages, two
  UIs, same auto-UI trap.
- Generated mechanical port (Python → Rust) — rejected: garbage in.

## References

- [41-build-methodology.md](../41-build-methodology.md)
- [12-optional-data-import.md](../12-optional-data-import.md)
- [32-implementation-plan.md](../32-implementation-plan.md)
