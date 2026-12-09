# 49 — Intelligence + staff agents: implementation stitch

**How T42–T49 land on the kernel that already exists.** Product thesis:
[48](./48-own-intelligence-and-staff-agents.md). Cards:
[32](./32-implementation-plan.md). Tracker: [44](./44-implementation-tracker.md).
ADRs: [0042](./adr/0042-staff-owned-agents.md),
[0043](./adr/0043-intelligence-ownership-plane.md),
[0044](./adr/0044-llm-egress-policy.md).

Do not invent a second API, a second RBAC, a canvas, or a training
service. Extend `orbiteusd` + `orbiteus-web` only.

Live contract (local compose): [`GET /api/v2/openapi.json`](http://127.0.0.1:18080/api/v2/openapi.json)
— OpenAPI 3.1, no auth. Human index: [19](./19-api-contract.md). MCP:
`POST {public}/mcp`.

---

## 1. What we reuse (do not rebuild)

| Layer | Today | Role in T42–T49 |
|-------|--------|-----------------|
| Auth | Cookie `orb_at` / CSRF, PAT `orb_pat_`, OAuth | Staff builder uses **cookie** like every workplace page. MCP stays PAT/OAuth. |
| RBAC | `PolicySet` + `role_cache`; object `can` + row rules; actions `requires` | Agent **allowlist ∩ caller grants** already in the T41 loop. Personal agents do not add grants. |
| Admin gate | `AdminUser` = `kernel.admin` \| superadmin | Tenant agents, evals, export, credentials stay here. |
| LLM loop | `execute_run`, BYOK, mock, budget, SSE `agent-run:*` | Same loop. Egress + redaction wrap **tool results before** the HTTP to the lab. |
| Tools | MCP names = REST actions | No new tool protocol. |
| Objects | `GET/POST/PATCH/DELETE /api/v2/objects/{m}/{o}` | Intelligence asset. Unchanged. |
| Knowledge | `/api/v2/knowledge/*` + `orbiteus__search_knowledge` | Expertise retrieval. Unchanged. |
| Connectors | `/api/v2/admin/connectors*` | “Every piece of software I use.” Unchanged. |
| Audit | `kernel_audit_log` `actor=ai` + `agent_run_id` | Traces for evals/export. |
| Realtime | `GET /api/v2/realtime/sse` | Console + workplace lists. Add `object:kernel.eval` only if evals are objects; otherwise invalidate on REST. |
| OpenAPI | Built at boot | New paths appear here; SPA `pnpm gen:api`. |

---

## 2. RBAC stitch

Object RBAC (`base.company:read`, …) **does not change**. Agents never
bypass it.

New **kernel** concerns (not module `access.toml` objects, unless we
introduce a synthetic object — we do not, in v1 of this increment):

| Concern | Who | Enforcement |
|---------|-----|-------------|
| Create/patch/delete **personal** agent | Any authenticated user | `AuthUser`; row `owner_user_id = principal.user_id`; `visibility=personal` |
| Run personal agent | Owner | `start_run` already runs as the session user; **lock** `run_as_user_id = owner` |
| Create/patch **tenant** agent | `AdminUser` | Existing |
| Create/patch **team** agent | `AdminUser` **or** user with role `kernel.agent.share` | New compiled role in kernel policy (boot), not a DB grant editor |
| Use team agent | Caller has one of `shared_roles` | List/start filter |
| List tenant catalogue | `AdminUser` | `GET /api/v2/admin/agents` (new) **or** `GET /api/v2/agents?scope=admin` |
| Credentials / egress | `AdminUser` | Existing `/api/v2/admin/ai/credentials` + new columns |
| Eval suites + export | `AdminUser` | New `/api/v2/admin/evals*`, `/api/v2/admin/intelligence/export` |
| Mark my run as eval draft | Run owner | `POST /api/v2/agent-runs/{id}/eval-draft` |

`kernel.agent.share` is a **kernel role code** shipped in kernel policy
(same place as `kernel.admin`). Assign via existing
`PUT /api/v2/admin/users/{id}/roles`. No per-tenant grant UI ([34](./34-scope-and-backlog.md)).

Loop (already true, must stay true for personal agents):

```
tools = MCP catalogue
      ∩ agent.allowed_tools / allowed_actions
      ∩ can(principal, object, op) / can_invoke(action)
      ∩ egress policy (T46)
```

Personal agent cannot set `allowed_actions` to an action the owner
cannot invoke (422 on save **and** deny at run).

---

## 3. API: keep vs add

### 3.1 Keep (behaviour change only)

These paths already exist on `router.rs`. T42 **narrows** who they
accept, it does not rename them.

| Method | Path | Today | After T42 |
|--------|------|--------|-----------|
| GET | `/api/v2/agents` | `AdminUser`, all tenant agents | `AuthUser`, **usable set**: my personal + team I may use + tenant active |
| POST | `/api/v2/agents` | `AdminUser`, tenant agent | `AuthUser` ⇒ always `visibility=personal`, `owner_user_id=me`. Admin wanting tenant agent uses **admin** path |
| PATCH/DELETE | `/api/v2/agents/{code}` | `AdminUser` | Owner of personal **or** `AdminUser` for tenant/team |
| POST | `/api/v2/agents/{code}/runs` | session user | Unchanged principal; 404 if agent not in usable set |
| GET | `/api/v2/agent-runs` | list | Add `mine=1`; non-admin default = mine + usable-agent runs |
| GET/POST cancel | `/api/v2/agent-runs/{id}` | existing | 404 if not yours unless admin |
| CRUD | `/api/v2/admin/ai/credentials*` | admin | Plus egress fields on POST/PATCH/GET |

### 3.2 Add

| Method | Path | Auth | Job |
|--------|------|------|-----|
| GET/POST | `/api/v2/admin/agents` | admin | Full tenant catalogue (T41 admin UX moves here **or** keeps using GET `/agents` with admin cookie — prefer **explicit admin path** so staff GET stays safe) |
| POST | `/api/v2/agent-runs/{id}/eval-draft` | owner | T44 |
| POST | `/api/v2/action-runs/{id}/reject` | owner of awaiting confirm | T45.3 `must_not_call` |
| GET/POST | `/api/v2/admin/evals` | admin | Suites |
| GET/POST | `/api/v2/admin/evals/{id}/cases` | admin | Cases |
| POST | `/api/v2/admin/evals/{id}/run` | admin | Replay (outbox `eval.run`) |
| GET | `/api/v2/admin/evals/{id}/results` | admin | Pass rate |
| POST | `/api/v2/admin/intelligence/export` | admin | JSONL + audit |

Breaking change: staff `POST /api/v2/agents` no longer creates tenant
agents. Admin SPA must switch create to `/api/v2/admin/agents`. Document
in OpenAPI + CHANGELOG. Compatible for **read** if admin still sees
everything on GET `/api/v2/agents` when `AdminUser`.

### 3.3 Not new (do not duplicate)

- Objects, actions, knowledge, connectors, MCP `tools/list` / `tools/call`
- SSE: existing `agent-run:*` and `object:*`

---

## 4. Data (kernel SQL)

One migration `0007_intelligence.sql` (or split per task card):

```sql
ALTER TABLE kernel_agents
  ADD COLUMN owner_user_id uuid REFERENCES kernel_users(id),
  ADD COLUMN visibility text NOT NULL DEFAULT 'tenant'
    CHECK (visibility IN ('personal','team','tenant')),
  ADD COLUMN shared_roles text[] NOT NULL DEFAULT '{}';

ALTER TABLE kernel_ai_credentials
  ADD COLUMN egress_class text NOT NULL DEFAULT 'cloud'
    CHECK (egress_class IN ('local','private','cloud')),
  ADD COLUMN allow_vendor_train boolean NOT NULL DEFAULT false,
  ADD COLUMN redact_sensitive boolean NOT NULL DEFAULT true,
  ADD COLUMN max_tool_result_bytes integer NOT NULL DEFAULT 32768;

-- Ollama rows: UPDATE … SET egress_class = 'local' WHERE provider = 'ollama';

CREATE TABLE kernel_eval_suites ( … tenant_id, name, agent_code, created_at );
CREATE TABLE kernel_eval_cases (
  … suite_id, prompt, expected_tools text[], must_not_call text[],
  source text CHECK (source IN ('manual','from_run','from_confirm_reject')),
  source_run_id uuid
);
CREATE TABLE kernel_eval_results ( … suite_id, run_at, passed, report jsonb );
```

Existing tenant agents: `visibility='tenant'`, `owner_user_id` null.

Model TOML (registry, boot): `restricted_egress` on the **object**,
parsed in `orbiteus-modules` like `ai_visible` ([18](./18-module-format.md)).

---

## 5. Views (SPA) that must exist

CalTraining: **list page + `/new` + `/:id` form pages**. Delete = confirm
dialog only. No canvas. No field-loop from TOML. i18n en/pl. Routes in
`App.tsx`. SSE already in `AppShell`.

### 5.1 New screens

| Route | Who | Page | API | IA |
|-------|-----|------|-----|-----|
| `/agents` | any login | **My agents** list: search, count, New | `GET /api/v2/agents` | AI rail, after Console |
| `/agents/new` | any | Create personal: name, code, instructions, allowed_tools, allowed_actions (filtered to what **I** can invoke), cron (optional, always as me) | `POST /api/v2/agents` | |
| `/agents/:code` | owner | Edit + delete own; “Run in console” | `PATCH/DELETE /api/v2/agents/{code}` | |
| `/admin/evals` | admin | Suites table | `GET /api/v2/admin/evals` | AI rail, admin |
| `/admin/evals/new` | admin | Name + agent code | `POST` | |
| `/admin/evals/:id` | admin | Cases table, add from run, **Run suite**, pass rate | cases + run + results | |
| `/admin/intelligence` | admin | Optional thin page: export button + last audit; can live **on** `/admin/ai` instead of a new route | `POST …/export` | Prefer **no extra rail item** — button on Connect |

### 5.2 Existing screens to extend (not rewrite)

| Route | Change |
|-------|--------|
| `/assistant` | Agent picker = usable set (personal + team + tenant). SSE unchanged. |
| `/admin/agents` | Tenant/team only. Create hits `/api/v2/admin/agents`. Label: tenant catalogue, not “my”. |
| `/admin/agent-runs` | Admin sees all; keep. |
| `/admin/ai` | Egress class, vendor-train checkbox, MCP snippet, short copy: Connect vs My agents. |
| `/admin/ai` credentials form | New fields; still never show the key. |
| Dashboard | Optional tile “My agents” → `/agents` (one link, not a new dashboard product). |

### 5.3 Nav (`nav.ts`)

AI group becomes:

1. AI Integration `/admin/ai` (admin-only in sidebar if `isAdmin`, same as today)
2. Agent Console `/assistant` (**all users**)
3. **My agents** `/agents` (**all users**)
4. Agents `/admin/agents` (admin)
5. Agent runs `/admin/agent-runs` (admin)
6. **Evals** `/admin/evals` (admin)

Settings / Technical unchanged. No extra 2.0-only rails (PAT, connectors)
beyond what 43 already allows for admin.

### 5.4 Wireframes (jobs, not pixels)

**My agents list** — same shell as Companies: title, search, New,
table (code, name, active, schedule), row → `/:code`, delete confirm.

**My agent form** — back, title, fields: code (create only), name,
instructions (textarea), multi-select tools, multi-select actions
(**options from `GET /api/v2/actions` filtered by 403-on-invoke we
already know via list + requires** — client lists actions; server
422s illegal ones), cron + timezone, read-only “runs as you”,
credential = tenant default (no key field).

**Evals** — list of suites; detail: cases; “Add from run” picker of
recent runs; Run → poll results (or SSE later). Never a graph.

---

## 6. Request paths (how a click hits the kernel)

### Staff creates and runs an agent

```
SPA POST /api/v2/agents          AuthUser
  → insert visibility=personal, owner=me, run_as=me
  → audit admin.agent.create analogue (operation staff.agent.create)
SPA POST /api/v2/agents/{code}/runs
  → usable-set check
  → execute_run (existing)
       tools ∩ allowlist ∩ RBAC(me) ∩ egress(credential)
  → SSE agent-run:{id}
  → audit actor=ai
```

### Eval from a bad run

```
SPA POST /api/v2/agent-runs/{id}/eval-draft
  → copy prompt + tool names into kernel_eval_cases source=from_run
Admin POST /api/v2/admin/evals/{suite}/run
  → outbox eval.run
  → worker replay read-only / mock tools
  → no object.create
```

### Export for an external trainer

```
Admin POST /api/v2/admin/intelligence/export
  → JSONL of redacted traces
  → audit intelligence.export
Customer trains elsewhere
Admin POST /api/v2/admin/ai/credentials  provider=openai_compatible, egress=private
```

### MCP (unchanged attach, tighter payload)

```
Client POST /mcp tools/call
  → same RBAC
  → T46: MCP payload uses egress_class=cloud (external client)
  → redact_sensitive on tool result
  → restricted_egress object ⇒ tool error `egress.restricted`
```

---

## 7. OpenAPI and SPA types

Every new kernel path is a `#[utoipa::path]` on the handler plus
`.routes(routes!(…))` in `router.rs`. Object/action paths still merge from
the module registry in `openapi.rs`. After kernel boot:

1. Snapshot `{public}/api/v2/openapi.json` → `orbiteus-web/openapi.json`
2. `pnpm --dir orbiteus-web gen:api`
3. Feature hooks call `apiFetch` / openapi-fetch as today (`lib/http.ts`)

No axios. No second client.

---

## 8. Test map (must land with the views)

See [30 T42–T49](./30-testing.md). Minimum for UI:

- Vitest: My agents list + New form (like CompaniesPage).
- Playwright: login as non-admin, create agent, run in Console, second
  user 404 on that code.
- HTTP: egress body capture; export cross-tenant 404.

---

## 9. Build order (PRs)

| PR | Card | User-visible |
|----|------|----------------|
| 1 | T42 | None yet if SPA still admin-only; API usable via curl |
| 2 | T43 | **My agents** screens + nav |
| 3 | T44 | Mark-as-eval on Console/run detail |
| 4 | T46 | Connect egress fields (can parallel 2–3) |
| 5 | T45 | **Evals** screens |
| 6 | T47–T48 | Export button + copy |
| 7 | T49 | Fixture + docs close-out |

Do not start T45 UI before T42 usable-set exists. Do not ship My agents
without the personal `run_as` lock.

---

## 10. Explicit non-work

- Swagger UI in-product (use OpenAPI JSON + editor).
- Per-user API keys for labs.
- GPU / LoRA in `orbiteusd`.
- Visual workflow canvas.
- Auto-generated agent forms from SeaORM.
