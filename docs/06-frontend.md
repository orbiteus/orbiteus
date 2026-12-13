# 06 — Frontend (`orbiteus-web`)

**Shape and host:** Vite, React Router, Tailwind,
shadcn/Radix, TanStack Query, react-hook-form, Zod, openapi-fetch,
i18next, sonner, lucide
([ADR-0035](./adr/0035-vite-spa-not-mantine.md)).

**Versions:** current stable ([03-stack-and-versions.md](./03-stack-and-versions.md)),
not a third-party lockfile.

**Not:** Mantine, Next.js as host, Tabler, axios, JSON views, catch-all
`[module]/[model]`, generic forms of ORM/TOML columns, a second portal app.

Implementation rules:
[28-frontend-conventions.md](./28-frontend-conventions.md).

## Principles

1. **Routes are source code** in `src/app/App.tsx` . The UI
   never reads module manifests or `ui-config` to build menus.
2. **A requested view is a feature page**, not a field loop. Kanban stays
   kanban. Same pattern as any other named feature page.
3. **One data path.** TanStack Query + `openapi-fetch`, types from
   `orbiteusd` OpenAPI. Kernel generates APIs; it does not generate screens.
4. **Same actions as the assistant.** Buttons and ⌘K call
   `POST /api/v2/actions/{id}` (ActionDialog from `input_schema`, including
   `x-orbiteus-object` record pickers). Product actions live in
   `modules/base/actions.toml`.
5. **No secrets in the browser.** httpOnly cookies (do not copy
   `localStorage` JWT).
6. **Chrome is white-label.** Title, logo, favicon, login, welcome come from
   `GET /api/v2/branding` ([40](./40-white-label.md)). Never hardcode
   `Orbiteus` in layout. `/admin/branding` is the **tenant overlay**, not
   the instance name.
7. **Workplace screens own CRUD states.** Every admin/feature list has
   loading, empty, error+retry, and (where the API allows) create, read,
   update, and delete. Compiled catalogs (roles, access, rules, models)
   stay read-only with those load states — they are not JSON dumps.

## Auth

Same origin; Vite `server.proxy` in dev, nginx in prod, `/api` and SSE to
`orbiteusd`. CSRF: `orb_csrf` + `X-CSRF-Token`
([20-auth-sessions.md](./20-auth-sessions.md)).

After login, `AppShell` opens one `EventSource` on
`/api/v2/realtime/sse?topics=object:*,agent-run:*`. Payload has no field
values; the client invalidates TanStack Query keys (debounced 2 s) so
another user's create/update/delete appears without a full page reload.
Kernel restart drops the stream; reconnect invalidates every query.

## Screens in 2.0.0

The **core ship set** (Settings / Technical / AI + `base`) is required
at GA — full table in [43-core-ship-set.md](./43-core-ship-set.md)
([ADR-0039](./adr/0039-core-ship-set.md)). Summary:

| Route | Purpose |
|-------|---------|
| `/login` | Email + password, TOTP, SSO; optional public demo account card |
| `/` | Public welcome hub (login CTA, looping diagrams, README copy including Why) |
| `/home` | Workplace dashboard: recent action runs, shortcuts |
| `/admin/users` | Users (roles, companies) |
| `/admin/companies` | `base.company` (dashboard tile) |
| `/admin/tokens` | PATs |
| `/admin/connectors` | Connectors |
| `/admin/audit` | Audit log |
| `/admin/system` | System status (ADR-0033/0034/0035 tiles) |
| `/knowledge` | Documents |
| `/settings/security` | Password, TOTP |
| `/admin/parameters` | Config params (Technical → Parameters) |
| `/admin/access` | Access rights |
| `/admin/rules` | Record rules |
| `/settings/languages` | en / pl / de / fr |
| `/oauth/consent` | MCP OAuth consent |
| `/assistant` | Agent console ([39 F10](./39-parity-features-product.md#f10--agents-agent-runs-chat), [47](./47-ai-surface.md)) |
| `/admin/ai` | Connect: BYOK + MCP URL + budget ([47](./47-ai-surface.md)) |
| `/forgot-password`, `/reset/:token` | Password reset |
| `/welcome` | Redirects to `/` |
| `/s/:token`, `/portal` | Partner portal (F11) |
| `/admin/objects`, `/admin/roles`, `/admin/modules`, `/admin/schedules`, `/admin/webhooks`, `/admin/attachments`, `/admin/sequences`, `/admin/ai`, `/admin/agents`, `/admin/agent-runs`, `/admin/mail`, `/admin/branding` | Technical + AI admin (F20) |

Global: ⌘K. New object screens: scaffolding CLI emits feature pages
(F19), never Mantine, never `fields.map`.

## Portal

Same SPA (`/s/:token`, `/portal`), portal cookie. The portal screen shows
the shared record fields, comments, and attachments (list + upload +
download), not a JSON dump
([39 F11](./39-parity-features-product.md#f11--portal-and-share-links)).

## i18n

i18next JSON in `src/locales/<lang>/`. English canonical; **pl, de, fr**
shipped in `src/locales/`.
Kernel serves no UI strings. No `@orbiteus/i18n`.

Locale is a **document** property: cookie `orb_lang`, `<html lang>`, dictionaries
chosen at boot. Switching language PATCHes `/api/v2/auth/me`, writes the cookie,
then **`window.location.reload()`**. Do not `i18n.changeLanguage` in a live React
tree — that leaves mixed chrome, stale formatters, and `lang="en"` on `<html>`.
