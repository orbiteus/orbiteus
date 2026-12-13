# 40 — White-label application identity

**Binding:** [ADR-0036](./adr/0036-white-label-app-identity.md).

Orbiteus is the **engine**. The **application** a team ships has its own
name, logo, and mail identity. Install must not require hunting “Orbiteus”
in the UI.

## Two layers

| Layer | What it names | Where | Who sets it |
|-------|----------------|-------|-------------|
| **Instance identity** | The product this deployment **is** | `app.toml` + `ORB_APP_*` | Developer / `orbiteusd init` |
| **Tenant branding** | Optional overlay for one tenant (SaaS) | F15 `PUT /api/v2/admin/branding` | Tenant admin |

Resolve for a request:

1. Env (`ORB_APP_NAME`, `ORB_APP_SLUG`, `ORB_SHOW_ENGINE_BADGE`) if set.
2. Else `app.toml` (path `ORB_APP_TOML`, default `./app.toml`).
3. Tenant overlay (name, logo, accent) when the principal has a tenant, or
   for the public login page the **default tenant**
   (`ORB_BOOTSTRAP_TENANT_SLUG`) if F15 values exist.
4. Else instance identity.

Missing `app.toml` in production ⇒ **refuse to serve** with a message to
run `orbiteusd init` or set `ORB_APP_NAME`. Development may start with
the engine-repo demo file.

## `app.toml`

Committed in the **application** repository (not generated at runtime).

```toml
name = "Acme Ops"
slug = "acme-ops"                 # [a-z0-9-]{2,64}, unique per instance
legal_name = "Acme Sp. z o.o."    # optional; footer / legal
support_email = "help@acme.example"
logo = "orbiteus-web/public/branding/logo.svg"
logo_mark = "orbiteus-web/public/branding/mark.svg"
favicon = "orbiteus-web/public/branding/favicon.ico"
accent = "zinc"                   # shadcn base; tenant may override
show_engine_badge = false         # login/welcome “Powered by Orbiteus”
```

This engine repository ships `name = "Orbiteus"` and
`show_engine_badge = true` for the official demo.

## `orbiteusd init`

```bash
orbiteusd init --name "Acme Ops" --slug acme-ops
# optional: --logo ./logo.svg --mark ./mark.svg --favicon ./favicon.ico --force
```

Writes `app.toml`, copies logo files into `orbiteus-web/public/branding/`
(placeholders if no `--logo`), sets `show_engine_badge = false`. Does not
overwrite an existing `app.toml` unless `--force`.

First-install runbook: **init (or edit `app.toml`) before first login**
([36](./36-operations-runbook.md)).

## Surfaces that use identity (must not hardcode Orbiteus)

| Surface | Field |
|---------|--------|
| Browser title, login heading, sidebar, public hub `/` | `name`, `logo` / `logo_mark`, `favicon` |
| Transactional mail from-name | `name` (address still `ORB_MAIL_FROM`) |
| OpenAPI `info.title` | `name` |
| MCP `serverInfo.name` | `slug` (stable for clients); `title`/`instructions` may use `name` |
| Public `GET /api/v2/branding` | resolved `{ name, slug, accent, show_engine_badge, logo_url }` |
| `GET /api/v2/branding/logo` | file bytes (instance or tenant overlay) |
| `/auth/me` `branding` | tenant overlay merged on instance |

`ORB_MAIL_FROM` display name, if omitted, is `name`.

## Surfaces that stay engine-named (not white-label)

Crate names (`orbiteusd`, …), env prefix `ORB_*`, cookies `orb_at` /
`orb_rt` / `orb_csrf`, paths `/api/v2` and `/mcp`, table prefixes
`kernel_` / `m_*`, PAT prefix `orb_pat_`, System status **component ids**
(`orbiteusd`, SeaORM, Postgres). Contributor docs and LICENSE.

Renaming those per customer is **not** 2.0.0.

## SPA rules

- No `VITE_APP_NAME` as source of truth (removed from 16 as a branding
  SSOT). Optional splash text before `/branding` returns may show a
  generic “Loading” — not a hardcoded engine name.
- `document.title`, favicon `link`, shell logo, login, welcome, mail
  preview: from `GET /api/v2/branding`.
- `/admin/branding` edits **tenant overlay** only. Instance name is
  `app.toml` / env (operators change it in git or `.env`, not in the SPA).
- Engine badge only if `show_engine_badge` is true.
- `ORB_DEMO_HINT=true` adds `demo_email` / `demo_password` to public branding
  (bootstrap admin). Off by default. Not a tenant overlay.

## Tests (required with implementation)

- `init` writes `app.toml`; second run without `--force` fails.
- `serve` with `name = "Acme Ops"`: OpenAPI title, MCP server name, public
  branding JSON, login heading — none contain `Orbiteus` unless badge on.
- Tenant overlay name wins for that tenant after login; public login uses
  default-tenant overlay if set, else instance name.
- Production without `app.toml` and without `ORB_APP_NAME` ⇒ startup error.
