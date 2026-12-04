# ADR-0037: 2.0 is greenfield assembly, not a 1.x source port

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-04
- **Deciders:** Product owner
- **Context tags:** methodology, delivery, 2.0
- **Supersedes (2.0 line):** any plan to transpile `backend/` or
  `admin-ui/` into Rust / CalTraining TSX line by line.
- **Does not supersede:** functional parity (ADR-0031); substrate
  (ADR-0034); CalTraining SPA (ADR-0035); white-label (ADR-0036).
  1.x **data** import remains T25.

## Context

1.x is FastAPI + SQLAlchemy + Mantine + JSON views. Translating that tree
file-by-file would recreate the same disease: generic ORM forms, catch-all
routes, and a stack that fights agents. The 2.0 product is a **different
altitude**: bought HTTP/ORM/UI kit, **our** engine on top.

The work is: pick the frozen components, stitch them into two processes,
write the Orbiteus core (registry, TOML → API, RBAC, actions, MCP, screens).
1.x is a **behaviour catalogue** ([37](../37-parity-with-1x.md)), not a
codebase to rewrite.

## Decision

1. **Do not port 1.x source.** Do not copy Python modules, Mantine pages,
   JSON views, or AutoRouter into 2.0. Leave `backend/`, `admin-ui/`,
   `portal-ui/` untouched until cut-over.
2. **Assemble the substrate** from [03-stack-and-versions.md](../03-stack-and-versions.md)
   (Axum, SeaORM, Tokio, Postgres, Redis, Vite, React Router, shadcn, …).
3. **Stitch** compose, nginx, cookies, OpenAPI → TS types, `app.toml`.
4. **Write the core** against that stitch, from `docs/2.0` specs and task
   cards T00–T40. SPA pages follow CalTraining **shape**, not a 1.x or
   CalTraining **domain**.
5. Open 1.x code only when 37/38/39 are silent on a behaviour; then **write
   the behaviour into 2.0 docs** in the same MR — still do not copy the
   implementation.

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
- [12-migration-from-1x.md](../12-migration-from-1x.md)
- [32-implementation-plan.md](../32-implementation-plan.md)
