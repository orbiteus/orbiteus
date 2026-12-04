# ADR-0035: Frontend is CalTraining SPA, not Mantine / not Next.js / not ORM forms

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-04
- **Deciders:** Product owner
- **Context tags:** frontend, dx, 2.0
- **Supersedes (2.0 line):** ADR-0033 **UI host** (Next.js App Router);
  any 2.0 instruction to generate screens by looping SeaORM / model-TOML
  fields into a generic form (the 1.x Mantine + JSON-view disease).
- **Does not supersede:** ADR-0033 no-Python / System status *engine*
  tiles; ADR-0034 SeaORM; ADR-0028 (no auto menus); httpOnly cookies
  (not CalTraining `localStorage` JWT).

## Context

1.x `admin-ui` is Next.js + **Mantine**. Combined with JSON views and
catch-all `[module]/[model]` routes, agents and humans get stuck: the
stack “wants” a generic form of raw ORM columns instead of the screen
that was asked for (kanban, pipeline, calendar, workplace). That is the
wrong altitude — same class of mistake as writing our own ORM.

The local reference app CalTraining (`ladiesgym-app-caltraining/web`)
does the opposite: **one feature page, named fields, shadcn, React
Router, TanStack Query, openapi-fetch**. Asking for a view produces a
page, not a schema dump.

ADR-0033 put Next.js under a CalTraining *kit*. Translation (App Router
vs Vite routes, RSC vs SPA) is another place agents stall. Product owner
requires the frontend **as CalTraining is built**, not a Next rewrite.

## Decision

1. **`orbiteus-web` is a Vite SPA copied from CalTraining’s architecture:**
   `src/main.tsx`, `src/app/App.tsx` routes, `src/features/<name>/`,
   `src/components/ui/` (shadcn), `src/shared/api/` + OpenAPI codegen.
2. **Stack (shape = CalTraining, versions = current stable in
   [03-stack-and-versions.md](../03-stack-and-versions.md)):** Vite,
   React, React Router, Tailwind, shadcn/Radix, lucide, TanStack Query,
   react-hook-form, Zod, openapi-fetch, i18next, sonner. **Not** Next.js,
   **not** Mantine, **not** Tabler, **not** axios.
3. **A screen is never generated from the object schema.** Forbidden:
   `fields.map` / `Object.entries(record)` into inputs; JSON views;
   catch-all resource routes; Mantine `Table` of every column. Required:
   a named page (list, kanban, detail, settings) with the widgets the
   request asked for, talking to REST/actions via Query hooks — same
   pattern as `CrmPipelinePage` in CalTraining.
4. **Kernel still auto-builds APIs from model TOML** (ADR-0031). That is
   the 80% on the backend. The remaining 20% of a screen is **written**,
   not inferred.
5. Cookies stay httpOnly. CalTraining `localStorage` JWT is not copied.
6. One SPA; portal is a route/layout + RBAC scope.

## How an agent adds a view

1. `src/features/<feature>/<Name>Page.tsx` — layout and domain widgets.
2. `src/features/<feature>/api.ts` — Query/Mutation over `openapi-fetch`.
3. Register the route in `src/app/App.tsx` (or `src/router.tsx`).
4. Optional nav entry in the hand-written nav config.
5. i18n JSON. No `ui-config` from the kernel.

If the user said “kanban for leads”, the page is a kanban (dnd-kit +
virtual list), not a Mantine form of `m_crm_lead` columns.

## System status — Frontends (amends ADR-0033)

| Tile | What it is |
|------|------------|
| Vite | Bundler / dev server |
| React | UI runtime |
| React Router | Routes in source |
| Tailwind + shadcn | Workplace chrome |
| Admin | Workplace routes |
| Portal | Same SPA, `portal` scope |

`Next.js` is **not** a 2.0 tile.

## Consequences

- `orbiteus-web` Docker is `vite build` → static `dist/` + nginx, like
  CalTraining, not `next start`.
- Scaffolding CLI (F19) emits CalTraining-shaped pages, never Mantine,
  never a field loop over TOML.
- Agents that reach for `@mantine/core` or Next `app/` are out of policy.

## Alternatives considered

- Next.js host + shadcn (ADR-0033) — rejected: extra translation from
  CalTraining; still invites App Router / RSC habits from 1.x.
- Keep Mantine, drop JSON views only — rejected: Mantine is the DS
  agents fight; CalTraining already works.
- Runtime UI from SeaORM metadata — rejected: that *is* the ORM-form bug.

## References

- CalTraining: `ladiesgym-app-caltraining/web` (Vite SPA).
- [06-frontend.md](../06-frontend.md)
- [28-frontend-conventions.md](../28-frontend-conventions.md)
- [ADR-0028](./0028-modules-without-auto-ui.md)
