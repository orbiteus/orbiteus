# 39 — Parity features: AI, portal, admin, UI (F9–F12, F14, F15, F18–F20)

Specifications required by [ADR-0031](./adr/0031-full-parity-with-1x.md).
Engine and data features are in [38-parity-features.md](./38-parity-features.md).

Kernel migration for this file: `0006_parity_product.sql`.

---

## F9 — Per-tenant AI credentials (BYOK)

```sql
CREATE TABLE kernel_ai_credentials (
  id             uuid PRIMARY KEY,
  tenant_id      uuid NOT NULL REFERENCES kernel_tenants(id),
  provider       text NOT NULL CHECK (provider IN ('anthropic','openai','gemini','ollama','openai_compatible')),
  label          text NOT NULL,
  base_url       text,                 -- required for ollama / openai_compatible
  api_key_enc    bytea,                -- AES-GCM; null for keyless local Ollama
  default_model  text NOT NULL,
  is_default     boolean NOT NULL DEFAULT false,   -- one default per tenant
  is_active      boolean NOT NULL DEFAULT true,
  created_at     timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, label)
);
```

- Admin: `GET/POST /api/v2/admin/ai/credentials`, `PATCH/DELETE /…/{id}`,
  `POST /…/{id}/test` (sends a 1-token prompt through the worker, returns
  latency or the provider error). Keys are never returned (`"key_set": true`).
- Used by agents and chat (F10) and by Rust actions that declare
  `needs_llm = true` in `actions.toml`: the kernel decrypts the tenant's
  default credential (or the agent's) and passes it to the worker in the
  execute request field `llm = { provider, base_url, api_key, model }`.
  The kernel keeps it in memory for that call only and never logs it.
  Product shape: [47-ai-surface.md](./47-ai-surface.md).
- Embeddings stay instance-level (`ORB_EMBEDDINGS_*`) so vector dimensions
  are uniform.
- Monthly token budget per tenant: setting `ai.monthly_token_budget`
  (integer, null = unlimited). Exceeded ⇒ agent runs fail with
  `ai.budget_exceeded`.

---

## F10 — Agents, agent runs, chat

The kernel runs the LLM loop
([ADR-0033](./adr/0033-system-status-rust-next.md), T41). No Python sidecar.
The kernel owns definitions, permissions, audit, and streaming.
An agent is an **identity** (prompt, allowlist, trigger), not a visual
workflow canvas ([47](./47-ai-surface.md)).

### Tables

```sql
CREATE TABLE kernel_agents (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  code             text NOT NULL,                 -- 'assistant', 'shortage_watch'
  name             text NOT NULL,
  instructions     text NOT NULL,                 -- system prompt
  credential_id    uuid REFERENCES kernel_ai_credentials(id),   -- null = tenant default
  model            text,                          -- null = credential default
  allowed_actions  text[] NOT NULL DEFAULT '{}',  -- action ids this agent may call
  allowed_tools    text[] NOT NULL DEFAULT '{orbiteus__search_objects,orbiteus__get_object,orbiteus__aggregate_objects,orbiteus__search_knowledge}',
  can_delegate_to  text[] NOT NULL DEFAULT '{}',  -- agent codes
  max_steps        integer NOT NULL DEFAULT 8 CHECK (max_steps BETWEEN 1 AND 30),
  schedule_cron    text,
  schedule_tz      text NOT NULL DEFAULT 'UTC',
  schedule_prompt  text,
  run_as_user_id   uuid REFERENCES kernel_users(id),  -- required for scheduled agents
  active           boolean NOT NULL DEFAULT true,
  is_system        boolean NOT NULL DEFAULT false,
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, code)
);

CREATE TABLE kernel_agent_runs (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  agent_id         uuid NOT NULL REFERENCES kernel_agents(id),
  user_id          uuid NOT NULL,                 -- whose permissions the run uses
  conversation_id  uuid,                          -- chat thread
  parent_run_id    uuid REFERENCES kernel_agent_runs(id),
  trigger          text NOT NULL CHECK (trigger IN ('chat','manual','schedule','delegation')),
  status           text NOT NULL CHECK (status IN ('queued','running','succeeded','failed','cancelled')),
  prompt           text NOT NULL,
  messages         jsonb NOT NULL DEFAULT '[]',   -- full transcript incl. tool calls
  output           text,
  error            jsonb,
  tokens_in        integer NOT NULL DEFAULT 0,
  tokens_out       integer NOT NULL DEFAULT 0,
  created_at       timestamptz NOT NULL DEFAULT now(),
  finished_at      timestamptz
);
CREATE INDEX kernel_agent_runs_conv_idx ON kernel_agent_runs (tenant_id, conversation_id, created_at);
CREATE INDEX kernel_agent_runs_user_idx ON kernel_agent_runs (tenant_id, user_id, created_at DESC);
```

Seed per tenant: system agent `assistant` (read tools + knowledge search,
no write actions, `is_system = true`, editable instructions).

### Run lifecycle

1. Start: `POST /api/v2/agents/{code}/runs` `{ prompt, conversation_id? }`
   (manual/chat) or scheduler (agent `schedule_cron`) or delegation.
   Permission: any authenticated user may run active agents of the tenant;
   the run uses **that user's** RBAC. Scheduled runs use `run_as_user_id`.
2. Kernel inserts the run (`queued`) and outbox `agent.run { run_id }`.
3. `orbiteusd worker` runs the LLM loop in-process (`orbiteus-ai`): run id,
   agent config, last 20 conversation messages, tenant `llm` credential (F9),
   tools = allowed actions + read tools + `orbiteus__delegate` if
   `can_delegate_to` is not empty. TTL = `ORB_AGENT_MAX_SECONDS` (default 600).
4. Loop (max `max_steps`): LLM call → tool calls through the same RBAC path
   as REST/MCP (`actor = ai`, `metadata.agent_run_id`) → repeat.
   Confirmation-required actions are **not** auto-confirmed: the run ends
   with the confirmation summary; the user confirms in the UI.
5. Progress events (`text_delta`, `tool_call`, `tool_result`, `done`,
   `error`, `usage`) append to `messages` and publish SSE `agent-run:<id>`.
6. `orbiteus__delegate { agent_code, prompt }` creates a child run
   (`trigger = delegation`, same user), waits for it (max depth 3), returns
   its output.

LLM provider down ⇒ runs stay `queued` and the outbox retries; the UI shows
"Assistant unavailable". Cancel: `POST /api/v2/agent-runs/{id}/cancel`.

### Endpoints

| Method | Path | Notes |
|--------|------|-------|
| GET | `/api/v2/agents` | active agents |
| POST | `/api/v2/agents/{code}/runs` | start run |
| GET | `/api/v2/agent-runs?conversation_id=` | own runs (admins: `all=true`) |
| GET | `/api/v2/agent-runs/{id}` | own run |
| POST | `/api/v2/agent-runs/{id}/cancel` | own run |
| GET/POST/PATCH/DELETE | `/api/v2/admin/agents[/{id}]` | admin: definitions |

### Chat (SPA `/assistant`)

Conversation list on the left, messages on the right. Sending a message =
start a run with `trigger = chat` and the conversation id; the answer
streams from SSE `agent-run:<id>`. Tool calls render as collapsible steps.
Agent output may contain fenced blocks:

````
```orbiteus-chart
{ "type": "bar", "title": "Pipeline value by stage", "x_label": "Stage", "y_label": "Value (PLN)",
  "categories": ["New","Offer"], "series": [{ "name": "Value", "data": [120000, 830000] }] }
```
````

rendered with Recharts (bar/line/pie) — this replaces the 1.x AI dashboard.
`orbiteus-table` blocks render as shadcn tables.

---

## F11 — Portal and share links

### Model opt-in

Model TOML: `portal = true` (object can be shared) and per field
`portal_visible = true` (only these fields are shown to external users).

### Share links

```sql
CREATE TABLE kernel_share_links (
  id            uuid PRIMARY KEY,
  tenant_id     uuid NOT NULL REFERENCES kernel_tenants(id),
  object        text NOT NULL,
  record_id     uuid NOT NULL,
  permissions   text[] NOT NULL,       -- subset of {read, comment, upload}
  token_hash    text NOT NULL UNIQUE,
  label         text,                  -- e.g. partner name
  created_by    uuid NOT NULL REFERENCES kernel_users(id),
  expires_at    timestamptz NOT NULL,  -- max 30 days
  revoked_at    timestamptz,
  last_used_at  timestamptz,
  created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE kernel_comments (
  id           uuid PRIMARY KEY,
  tenant_id    uuid NOT NULL REFERENCES kernel_tenants(id),
  object       text NOT NULL,
  record_id    uuid NOT NULL,
  author_kind  text NOT NULL CHECK (author_kind IN ('user','portal')),
  author_id    uuid,                   -- user id or share link id
  author_name  text NOT NULL,
  body         text NOT NULL CHECK (length(body) <= 5000),
  created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX kernel_comments_record_idx ON kernel_comments (tenant_id, object, record_id, created_at);
```

| Method | Path | Who |
|--------|------|-----|
| POST | `/api/v2/share-links` `{ object, record_id, permissions, ttl_days, label }` | user who can `update` the record ⇒ `{ url: "{ORB_PUBLIC_URL}/s/orb_shr_…" }` (token shown once) |
| GET | `/api/v2/objects/{m}/{o}/{id}/share-links` | same; list + revoke via `DELETE /api/v2/share-links/{id}` |
| POST | `/api/v2/portal/exchange` `{ token }` | public ⇒ sets cookie `orb_portal` (JWT, `act = portal`, `sub = share link id`, 8 h, Path `/api/v2/portal`) |
| GET | `/api/v2/portal/record` | portal cookie ⇒ record with `portal_visible` fields only |
| GET/POST | `/api/v2/portal/comments` | `comment` permission |
| GET/POST | `/api/v2/portal/attachments` | `upload` permission for POST (stored as attachment `source = portal`) |
| GET | `/api/v2/portal/attachments/{id}/download` | `read` or `upload`; scoped to the shared record |
| GET/POST | `/api/v2/objects/{m}/{o}/{id}/comments` | internal users: `read` to list, `update` to post |

- Audit actor `portal` for portal mutations (`kernel_audit_log.actor` CHECK
  includes `'portal'`).
- Revoked/expired link ⇒ `401 auth.share_link_invalid`; every portal request
  re-checks the link row.
- SPA routes `/s/:token` (exchange + redirect) and `/portal` (record view,
  comments, uploads) use a minimal layout without the internal shell.
- Rate limit bucket `portal`: 60 requests/min per share link.

---

## F12 — Password reset by email

```sql
CREATE TABLE kernel_password_resets (
  id          uuid PRIMARY KEY,
  user_id     uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  token_hash  text NOT NULL UNIQUE,
  expires_at  timestamptz NOT NULL,     -- now + 1 h
  used_at     timestamptz,
  created_at  timestamptz NOT NULL DEFAULT now()
);
```

- `POST /api/v2/auth/password/forgot { email }` ⇒ always `202` (no account
  enumeration). If an active, non-SSO user exists and fewer than 3 requests
  were made for this email in the last hour: create token, outbox
  `mail.send` with link `{ORB_PUBLIC_URL}/reset/<token>`. Audit
  `auth.password_reset_requested`.
- `POST /api/v2/auth/password/reset { token, password }` ⇒ validates
  (unused, not expired, min length 12), sets the argon2id hash, marks used,
  revokes all sessions and PATs of the user, audit
  `auth.password_reset_completed`. Invalid ⇒ `400 auth.reset_invalid`.
- SPA routes `/forgot-password`, `/reset/:token`.

---

## F14 — Mail settings in the admin

Tenant setting `mail.smtp` overrides `ORB_SMTP_URL` for that tenant:

```json
{ "host": "smtp.example.com", "port": 587, "username": "mailer",
  "password": "write-only", "from": "Orbiteus <noreply@example.com>", "starttls": true }
```

- `GET /api/v2/admin/mail` (password replaced by `"password_set": true`),
  `PUT /api/v2/admin/mail` (password encrypted with `ORB_SECRETS_KEY` before
  storage; omitted password keeps the current one),
  `POST /api/v2/admin/mail/test-connection` (SMTP EHLO + auth, returns
  error text), `POST /api/v2/admin/mail/send-test { to }`.
- The SPA shows the placeholder-host hint for hosts like `*.example`,
  `smtp.test.*`, `localhost` (1.x behaviour).

---

## F15 — Branding and system status components

**Instance identity is ADR-0036 / [40](./40-white-label.md)** (`app.toml`).
F15 is the **tenant overlay** on top of that, not the way to rename the
product after install.

- Settings (per tenant) `branding.app_name`, `branding.logo_file_id`,
  `branding.accent` (one of the shadcn base colors). Empty name/logo ⇒
  instance identity.
- `PUT /api/v2/admin/branding` (multipart: `app_name`, `logo`, `accent`) —
  tenant only. Does not write `app.toml`.
- Public `GET /api/v2/branding` ⇒ resolved chrome: instance identity merged
  with the default tenant overlay (`ORB_BOOTSTRAP_TENANT_SLUG`) for login;
  includes `slug`, `show_engine_badge`, `logo_url`.
  `GET /api/v2/branding/logo` serves the resolved logo. After login,
  `/auth/me` includes the user's tenant branding merged on instance.
- `GET /api/v2/system/status` `components` follow
  [ADR-0033](./adr/0033-system-status-rust-next.md) / [ADR-0034](./adr/0034-axum-seaorm-substrate.md)
  (Rust, Axum, SeaORM, sqlx, Postgres, Redis, Vite, React). Versions from
  `SELECT version()`, `pg_extension`, Redis `INFO server`, `orbiteusd` /
  `orbiteus-web` package metadata. No Python component. No Mantine / Next.js
  tiles.

---

## F18 — Command palette (⌘K) and action dialogs

- Palette opens with ⌘K / Ctrl+K.
- Groups: **Go to** (routes from `nav.ts`), **Actions**
  (`GET /api/v2/actions`, substring match on title/description), **Agents**
  (start a chat with an agent).
- Choosing an action opens `ActionDialog`: a form generated from the
  action's `input_schema` (supported: string, number/integer, boolean, enum,
  `format: date`, `format: uuid` with an object picker when the schema has
  `x-orbiteus-object: "<module>.<object>"`, arrays of strings as one value
  per line). Submit ⇒
  `POST /api/v2/actions/{id}`; `409 confirmation_required` ⇒ confirm step;
  result shown as JSON table.
- This is the only generic UI generated at runtime, and it renders
  **actions**, not object screens (ADR-0028 still holds).

---

## F19 — Screen scaffolding CLI (replacement for auto-UI)

```bash
pnpm --dir orbiteus-web scaffold crm.lead --kind list
pnpm --dir orbiteus-web scaffold crm.lead --kind form
pnpm --dir orbiteus-web scaffold crm.lead --kind kanban --group-by stage_id
```

- Script `orbiteus-web/scripts/scaffold.ts` (runs on Node.js active LTS with
  native type stripping; no extra dependencies) reads
  `GET {ORB_API}/api/v2/schema/objects` and writes:
  `src/features/<module>/<Object><Kind>Page.tsx`,
  `src/features/<module>/api.ts` hooks (appends if the file exists),
  `src/locales/en/<module>.json` keys, and prints the `App.tsx` route and nav snippet.
- `--kind` must match the requested view. Kanban request ⇒ kanban page, not a
  form of every column. Generated code is CalTraining-shaped source
  ([28-frontend-conventions.md](./28-frontend-conventions.md)): list table,
  RHF+zod **starting** form (developer owns it; never a runtime field loop),
  kanban with `useInfiniteQuery`, `@dnd-kit`, virtualization.
- Output is ordinary source owned by the developer. Re-running never
  overwrites an existing file unless `--force`.

---

## F20 — Admin technical pages

| Route | Content | API |
|-------|---------|-----|
| `/admin/objects` | Objects, fields, types, flags (`ai_visible`, `portal`, `embed_fields`) | `/schema/objects` |
| `/admin/roles` | Roles, grants, record rules per module (read-only — grants are code) | `/admin/roles` (extended with grants and rules) |
| `/admin/modules` | Installed modules, enable/disable per tenant | F13 |
| `/admin/schedules` | Schedules, next/last run, run now | F6 |
| `/admin/webhooks` | Webhooks, test, delivery log | F7 |
| `/admin/attachments` | Attachments across records | F8 |
| `/admin/sequences` | Sequence counters | F4 |
| `/admin/ai` | AI credentials (BYOK) and agents | F9, F10 |
| `/admin/mail` | SMTP settings, tests | F14 |
| `/admin/branding` | Name, logo, accent | F15 |

Existing admin routes (users, tokens, connectors, audit, system, settings)
stay as in [06-frontend.md](./06-frontend.md).

---

## Kernel tables added by this file

`kernel_ai_credentials`, `kernel_agents`, `kernel_agent_runs`,
`kernel_share_links`, `kernel_comments`, `kernel_password_resets` — all in
`crates/orbiteus-store/migrations/0006_parity_product.sql`. The same
migration alters `kernel_audit_log` to allow `actor = 'portal'`.
