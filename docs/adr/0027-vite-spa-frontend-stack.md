# ADR-0027: Vite SPA UI kit, current stable versions

- **Status:** Accepted. **Host is Vite**
  ([ADR-0035](./0035-vite-spa-not-mantine.md)). A brief Next.js
  host experiment (ADR-0033) is void.
- **Date:** 2026-11-29
- **Deciders:** Engineering on `orbiteus-2.0`; host confirmed by product
  owner 2026-12-04
- **Context tags:** frontend, 2.0
- **Supersedes (2.0 line):** ADR-0002 (Mantine only), ADR-0007 (portal as a
  second Next.js app)

> **Implementers:** Vite + React Router + shadcn. Do not add Mantine or
> Next.js. Do not loop ORM fields into a form. Versions:
> [03](../03-stack-and-versions.md).

## Context

Generic admin UIs (JSON views, field-loop forms) produce the wrong screens.
This product uses a Vite SPA with dedicated feature pages.

## Decision (binding)

`orbiteus-web` uses:

- **Host:** Vite + React Router (`App.tsx` / routes)
- **Kit:** Tailwind, shadcn/Radix, lucide, TanStack Query, RHF, Zod,
  openapi-fetch, i18next, sonner
- **Not:** Mantine, Tabler, Next.js, axios, catch-all `[module]/[model]`
- **Auth:** httpOnly cookies (ADR-0017), not `localStorage` JWT
- **One SPA:** portal is layout + RBAC, not a second app

## References

- [ADR-0035](./0035-vite-spa-not-mantine.md)
- [06-frontend.md](../06-frontend.md)
- [03-stack-and-versions.md](../03-stack-and-versions.md)
