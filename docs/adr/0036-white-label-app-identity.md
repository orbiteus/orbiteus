# ADR-0036: White-label application identity (the shipped product is not named Orbiteus)

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-04
- **Deciders:** Product owner
- **Context tags:** branding, dx, white-label, 2.0
- **Supersedes (2.0 line):** “install then search-replace Orbiteus in the UI”
  as the way to ship a customer app; F15 as the **only** place the product
  name lives.
- **Does not supersede:** F15 **tenant** branding overlay; crate names;
  `ORB_*` env prefix; `/api/v2`; cookie names `orb_*`; ADR-0035 SPA stack.

## Context

Orbiteus is the **engine and brand**. People who build **on** it must ship
**their** application (name, logo, favicon, mail from-name, browser title,
OpenAPI title, MCP server name) the way a Laravel app is `APP_NAME`, not
“Laravel” in every chrome string.

1.x and the current F15 sketch still come up as Orbiteus after install.
Operators then hunt login, sidebar, emails, and welcome copy by hand. That
is not a product mode; it is leftover demo branding.

Two layers are required:

1. **Instance identity** — the application this installation **is**. Set at
   project create / `orbiteusd init`, file `app.toml`, overridable by env
   (12-factor). This is white-label.
2. **Tenant branding** — optional overlay per tenant (SaaS logo/name),
   already sketched as F15. It must not be the only way to stop saying
   Orbiteus.

## Decision

1. **Committed `app.toml` at the repo root** is the application identity
   (schema in [40-white-label.md](../40-white-label.md)). The engine git
   repo’s file may say `name = "Orbiteus"` for the official demo. A
   customer repo says `name = "Acme Ops"` (or whatever they ship).
2. **`orbiteusd init --name "…" --slug …`** writes `app.toml`, copies
   placeholder logo/favicon into `orbiteus-web/public/branding/`, sets
   `show_engine_badge = false`. Refuses to overwrite without `--force`.
3. **User-facing chrome never hardcodes `Orbiteus`.** Login, shell, welcome,
   mail templates, OpenAPI `info.title`, MCP `serverInfo.name` read the
   resolved identity. Allowed remaining “Orbiteus” strings: crate names,
   env keys, cookie names, URL paths, SQL prefixes, operator System status
   **component ids**, LICENSE, contributor docs.
4. **Env overrides file** (Laravel-style): `ORB_APP_NAME`, `ORB_APP_SLUG`,
   `ORB_SHOW_ENGINE_BADGE`. `VITE_APP_NAME` is **not** the source of truth;
   the SPA uses public `GET /api/v2/branding` (resolved identity + tenant
   overlay).
5. **Resolve order:** env → `app.toml` → (after login / default tenant)
   F15 tenant settings for name, logo, accent. Missing tenant overlay
   ⇒ instance identity.
6. **`show_engine_badge`:** when true, a small “Powered by Orbiteus” on
   login/welcome only. Default **true** in this engine repository, **false**
   after `init` for a named app.

## Consequences

- Building on Orbiteus is white-label by construction, not a cleanup sprint.
- Operators still see engine component names on `/admin/system` (Axum,
  SeaORM, `orbiteusd`). That page is technical, not the product chrome.
- Renaming cookies, `/api/v2`, or crates is **out of 2.0.0** (Laravel does
  not rename `laravel_session` for white-label either).

## Alternatives considered

- Tenant branding only (F15) — rejected: first boot is still Orbiteus;
  single-tenant builders should not need an admin form to name their app.
- Search-replace in the SPA — rejected: agents and upgrades put the name
  back.
- Rename crates and `ORB_*` per app — rejected: breaks upgrades and docs.

## References

- [40-white-label.md](../40-white-label.md)
- [39-parity-features-product.md](../39-parity-features-product.md) F15
- Laravel `APP_NAME` / `config/app.php` (pattern only, not a dependency)
