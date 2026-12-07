# 24 — Actions runtime

Crate: `orbiteus-actions`. An **action** is the single unit of "doing
something": the SPA calls it via REST, assistants via MCP. Same code path.

## Invoke pipeline

```mermaid
flowchart TD
  A[POST /api/v2/actions/:id or MCP tools/call] --> B{action exists?}
  B -- no --> E404[404 action.not_found]
  B -- yes --> C{can_invoke?}
  C -- no --> E403[403 rbac.forbidden + audit denied]
  C -- yes --> D{input valid vs input_schema?}
  D -- no --> E422[422 validation.failed]
  D -- yes --> F{confirm = true and no valid confirm_token?}
  F -- yes --> G[create run awaiting_confirmation\n409 action.confirmation_required]
  F -- no --> H[create run status=running\naudit action.invoke]
  H --> I{handler}
  I -- builtin --> J[builtin handler]
  I -- module --> K[module crate handler]
  J --> L[validate output_schema if any]
  K --> L
  L --> M[apply effects via outbox\nupdate run succeeded/queued\npublish action-run event]
  M --> N[200 result]
```

## Request / response

`POST /api/v2/actions/inbound.query_shortages`

```json
{ "input": { "date": "2026-11-28" }, "confirm_token": null }
```

Success `200`:

```json
{ "run_id": "0193…", "status": "succeeded", "output": { "items": [ … ], "total": 3 } }
```

Async (`queued`) when effects were enqueued and the handler requested async
completion (connector `mode = "async"`):

```json
{ "run_id": "0193…", "status": "queued", "output": null }
```

Clients poll `GET /api/v2/action-runs/{id}` or subscribe to
`action-run:<id>` over SSE.

## Confirmation (two-step)

For `confirm = true`:

1. First call (no token) ⇒ kernel stores run `awaiting_confirmation`, a
   random token (hash in `confirm_token_hash`, expires in 10 min, bound to
   `sha256(action_id + canonical JSON input)`), responds `409`:

```json
{
  "type": "https://orbiteus.dev/problems/action.confirmation_required",
  "title": "Confirmation required",
  "status": 409,
  "code": "action.confirmation_required",
  "request_id": "…",
  "run_id": "0193…",
  "confirm_token": "cfm_…",
  "summary": "Create return in ERP for supplier ACME with 3 lines."
}
```

2. Second call with the **same input** and `confirm_token` ⇒ executes the
   **same run id**. Different input ⇒ `409 action.confirmation_mismatch`.

`summary` is generated from `title` + top-level input values (max 300 chars).
The SPA shows a dialog; MCP returns it to the assistant
([25-mcp-server.md](./25-mcp-server.md)).

If `runtime` is omitted, it is **`rust`**. Custom domain handlers are a
Rust function in the module crate, compiled into `orbiteusd`.
`runtime = "python"` is **forbidden** ([ADR-0033](./adr/0033-system-status-rust-next.md)).

## Built-in handlers (`runtime = "rust"`)

| Handler | `object` | `params` | Output |
|---------|----------|----------|--------|
| `builtin:search` | required | `filter` (list, may use `$input.x`), `sort`, `limit` (≤500), `fields` (optional subset) | `{ items, total }` — same RBAC row filter as REST list |
| `builtin:get` | required | — ; input must contain `id` | record or 404 |
| `builtin:create` | required | `defaults` (map) | created record |
| `builtin:update` | required | — ; input `{ id, patch, etag? }` | updated record (`412` on stale `etag`) |
| `builtin:connector_call` | — | `connector_type`, `operation`, `mode` (`sync`\|`async`) | sync: connector result; async: `queued` |
| `builtin:mail_send` | — | `subject_template`, `text_template`, optional `to` (fixed list) | `{ queued: true, recipients: n }` |

`builtin:connector_call` picks the tenant's **single enabled** instance of
`connector_type`; if there are several, input must contain
`connector_instance` (name). Sync mode timeout = `timeout_ms` (default 10 s).

`builtin:mail_send` recipients: `params.to` if set (fixed distribution
list), otherwise `input.to` (array of emails — declare it as required in
`input_schema`). Neither present ⇒ the action fails `orbiteusd check`.
Max 50 recipients. Templates support `{{input.<field>}}` and
`{{user.name}}`, `{{user.email}}`; values are inserted as plain text (no
HTML). `Reply-To` comes from tenant setting `mail.reply_to`.

## Audit rows written by actions

- Every invocation writes **one** `action.invoke` row (input sanitized,
  `outcome` ok/denied/error).
- Built-in CRUD handlers additionally write the normal record-level row
  (`create` / `update` / `delete`) with `action_id` set — so the record
  history shows which action changed it.
- Effects write `effect.*` rows when the outbox executes them.

## Module handlers (`handler = "module:…"`)

Rust function in the module crate. Same RBAC, audit, timeout, and effects
pipeline as built-ins. Timeout ⇒ run `failed`, `504 action.timeout`.
Effects are validated and enqueued in the outbox **in the same transaction**
that marks the run.

## Effects

| Effect `type` | Fields | Executed as |
|---------------|--------|-------------|
| `mail.send` | `to`, `subject`, `text`, `html?` | outbox `mail.send` |
| `connector.call` | `connector_type`, `operation`, `input`, `connector_instance?` | outbox `connector.call` |
| `object.create` | `object`, `values` | immediate, same tx, RBAC as the principal |
| `object.update` | `object`, `id`, `patch` | immediate, same tx, RBAC as the principal |

Unknown effect type ⇒ run `failed`, nothing applied.

## Listing actions

`GET /api/v2/actions` ⇒ actions where `can_invoke` is true:

```json
{ "items": [ { "id": "inbound.query_shortages", "title": "…", "description": "…",
  "confirm": false, "input_schema": { … } } ] }
```

## Required tests

1. Invoke without permission ⇒ 403 + audit `denied`.
2. Invalid input ⇒ 422 with JSON pointer paths in `errors`.
3. `builtin:search` returns only rows allowed by record rules.
4. Confirm flow: first 409 with token, second 200, reused token ⇒ 409.
5. `module:` path not compiled into the kernel ⇒ 500, run `failed` (no Python worker).
6. Effects from the handler are applied atomically with run status (unknown effect rolls back).
