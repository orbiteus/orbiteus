# ADR-0027: CalTraining UI kit, current stable versions

- **Status:** Accepted. **Host is Vite**
  ([ADR-0035](./0035-caltrain-frontend-not-mantine.md)). A brief Next.js
  host experiment (ADR-0033) is void.
- **Date:** 2026-11-29
- **Deciders:** Engineering on `orbiteus-2.0`; host confirmed by product
  owner 2026-12-04
- **Context tags:** frontend, 2.0
- **Supersedes (2.0 line):** ADR-0002 (Mantine only), ADR-0007 (portal as a
  second Next.js app)

> **Implementers:** copy CalTraining (`ladiesgym-app-caltraining/web`):
> Vite + React Router + shadcn. Do not add Mantine or Next.js. Do not
> loop ORM fields into a form. Versions: [03](../03-stack-and-versions.md),
> not the CalTraining lockfile.

## Context

1.x admin is Next.js + Mantine plus JSON views — agents emit generic
column forms. CalTraining is a Vite SPA with dedicated feature pages.

## Decision (binding)

`orbiteus-web` uses:

- **Host:** Vite + React Router (CalTraining `App.tsx` / routes)
- **Kit:** Tailwind, shadcn/Radix, lucide, TanStack Query, RHF, Zod,
  openapi-fetch, i18next, sonner
- **Not:** Mantine, Tabler, Next.js, axios, catch-all `[module]/[model]`
- **Auth:** httpOnly cookies (ADR-0017), not CalTraining `localStorage` JWT
- **One SPA:** portal is layout + RBAC, not a second app

## References

- [ADR-0035](./0035-caltrain-frontend-not-mantine.md)
- [06-frontend.md](../06-frontend.md)
- [03-stack-and-versions.md](../03-stack-and-versions.md)
