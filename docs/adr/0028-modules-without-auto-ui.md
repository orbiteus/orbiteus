# ADR-0028: Module directories without auto-UI

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-11-29
- **Deciders:** Engineering on `orbiteus-2.0`
- **Context tags:** modules, frontend, 2.0
- **Supersedes (2.0 line):** ADR-0022 **as the UI contract** (JSON views
  driving generic admin). Declarative RBAC per module still applies,
  now as `security/access.toml` (ADR-0029), compiled by the kernel.

## Context

1.x `ModuleRegistry` seeds menus and generic CRUD from JSON views. That
is unused complexity for an operational layer where screens are
CalTraining-style dedicated routes and MCP is a primary workplace.

## Decision

- Keep **module folders** (`module.toml`, `model/*.toml`,
  `security/access.toml`, `actions.toml`, migrations, optional
  `src/handlers.rs`) — format in [18-module-format.md](../18-module-format.md).
- **Do not** auto-register frontend routes, sidebars, or catch-all
  `[module]/[model]` resource UIs.
- Navigation lives in `orbiteus-web` source.
- A module may ship **zero** screens.

## Consequences

- Enabling a module does not change the SPA until someone adds a route.
- Less magic, more explicit PRs — acceptable.
- Optional codegen CLI may appear later; it is not a runtime.

## Alternatives considered

- Keep 1.x auto-UI “for admin tables” — rejected: second UI paradigm.
- Drop module folders entirely — rejected: still the unit of RBAC,
  actions, and worker code.

## References

- [07-modules.md](../07-modules.md)
- [06-frontend.md](../06-frontend.md)
