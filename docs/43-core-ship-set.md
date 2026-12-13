# 43 — Core ship set (workplace)

**Binding:** [ADR-0039](./adr/0039-core-ship-set.md).

GA opens on this workplace (feature pages, not JSON views): **Dashboard**
(Companies / Users / Modules tiles, assistant strip, Quick links),
**Module catalog** (Base, locales, Authentication), sidebar **SYSTEM** →
**AI**, **Settings**, **Technical**. Extra surfaces (knowledge, PAT,
connectors, branding) may be added; they do not replace this tree.

## Sidebar (copy this information architecture)

```
Dashboard                         →  /
SYSTEM
  AI
    AI Integration                →  /admin/ai
    Agent Console                 →  /assistant
    Agents                        →  /agents
    Runs                          →  /agents/runs
    Confirmations                 →  /agents/confirms
    Evals                         →  /admin/evals
  Settings
    Users                         →  /admin/users
    Roles                         →  /admin/roles
    Access rights                 →  /admin/access
    Mail                          →  /admin/mail
    Webhooks                      →  /admin/webhooks
    Module catalog                →  /admin/modules
    Personal access tokens        →  /admin/tokens
    Connectors                    →  /admin/connectors
    Partners                      →  /admin/partners
    Branding                      →  /admin/branding
  Technical
    System status                 →  /admin/system
    Attachments                   →  /admin/attachments
    Models                        →  /admin/objects
    Rules                         →  /admin/rules
    Parameters                    →  /admin/parameters
    Audit log                     →  /admin/audit
    Languages                     →  /settings/languages
    Sequences                     →  /admin/sequences
    Schedules                     →  /admin/schedules
    Knowledge                     →  /knowledge
```

Also shipped (not in the rail): `/login`, public hub `/` (`/welcome` redirects here),
`/forgot-password`, `/reset/:token`, ⌘K.

Dashboard (`/home`): tiles **Companies**, **Users**, **Modules**; assistant
empty state; Quick links to those three. Companies tile →
`/admin/companies` (`base.company`).

## Modules (catalog cards)

Three **core / always-on** cards. Core cannot be disabled.

| Card | What it is |
|------|------------|
| **Base** — `base.company` plus kernel objects (users, roles, rules, parameters, agents, …). Catalog shows **Base**. | Always on |
| **locales** — localization, auto-install | Not a TOML module. SPA catalogs **en, pl, de, fr**. Catalog may show a **Locales** row (read-only, always on) so the page still has three core cards. | Always on |
| **Authentication** `auth` — core, depends on base | Kernel `orbiteus-auth`. Catalog card **Authentication** (read-only, always on). | Always on |

`base.partner` (F21) is **allowed** as an extra object; it is **not** on
the dashboard screenshot and is not required.

`modules/knowledge` may appear after the three core catalog cards
(always-on 2.0). There is **no inbound module** in the product tree.

## Screen jobs

| Job | Page |
|-----|------|
| Dashboard tiles + quick links | `/home` |
| Companies | `/admin/companies` list + form |
| Users (`/base/user`) | `/admin/users` |
| Roles | `/admin/roles` |
| Access rights (`/base/model-access`) | `/admin/access` |
| Mail | `/admin/mail` |
| Webhooks | `/admin/webhooks` |
| Module catalog | `/admin/modules` |
| System status | `/admin/system` |
| Attachments | `/admin/attachments` |
| Models (`/base/registry-model`) | `/admin/objects` |
| Rules (`/base/record-rule`) | `/admin/rules` |
| Parameters (`/base/config-param`) | `/admin/parameters` |
| Audit log | `/admin/audit` |
| Languages | `/settings/languages` |
| AI Integration | `/admin/ai` — **Connect**: BYOK, token budget, MCP URL ([47](./47-ai-surface.md)) |
| Agents / runs | `/agents`, `/agents/runs` — one list; kernel RBAC + visibility decide rows. `/admin/agents` and `/admin/agent-runs` redirect here. |
| Agent Console | `/assistant` |
| Confirmations / Evals | `/agents/confirms`, `/admin/evals` |

No catch-all `[module]/[model]`. No Mantine JSON-view renderer.

Each workplace page implements loading, empty, and error states. Mutable
objects (companies, partners, users, webhooks, connectors, agents, tokens,
attachments, knowledge, AI credentials, mail, parameters, modules) expose
create/update/delete (or deactivate) against the kernel API. Compiled
catalogs (roles, access, rules, models) are read-only.

## 2.0 extras (in the rail)

PAT, connectors, partners, branding, sequences, schedules, and knowledge
are **routed screens** (not dead TSX). Portal, security, and OAuth consent
remain unlisted routes. There is no inbound or CRM sample module in
`modules/`.

## Tests

Playwright after bootstrap: sidebar has AI, Settings, Technical with the
labels above; `/home` shows Companies, Users, Modules; `/admin/modules` shows
Base, Locales, Authentication as core/auto-install; each sidebar href
renders a dedicated page (not a generic ORM form).

## Tasks

T21 nav IA. T22 dashboard + companies + users + modules catalog shell.
T35 mail, webhooks, modules toggles. T40 AI + Technical remainder.
DoD: [33](./33-definition-of-done.md).
