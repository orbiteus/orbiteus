# 25 — MCP server

Crate: `orbiteus-mcp` (uses `rmcp`, server + Streamable HTTP transport),
mounted by `orbiteusd` at `/mcp` on the same Axum router and port.

## Principles

1. A tool **is** an action ([24-actions-runtime.md](./24-actions-runtime.md)).
   No MCP-only business logic.
2. The connected user's RBAC applies. `actor = "ai"` in audit.
3. Tool list is computed **per session** from the principal's permissions.

## Transport and auth

- Streamable HTTP, endpoint `POST/GET {ORB_PUBLIC_URL}/mcp`.
- Header `Authorization: Bearer orb_pat_…` (phase 1) or OAuth access token
  (phase 2). Missing/invalid ⇒ HTTP `401` with
  `WWW-Authenticate: Bearer resource_metadata="{ORB_PUBLIC_URL}/.well-known/oauth-protected-resource"`.
- Rate limit bucket `mcp_user` ([23-realtime-cache-ratelimit.md](./23-realtime-cache-ratelimit.md)).
- Server info on `initialize`: `name` = instance `slug` from
  [40-white-label.md](./40-white-label.md) (not hardcoded `orbiteus`);
  `version` = kernel version. Tool names `orbiteus__*` stay **engine**
  identifiers (not white-label). Store client `name`/`version` for audit
  metadata `mcp_client`.

## Tools

### Action tools

For every action where `can_invoke` is true:

| MCP field | Value |
|-----------|-------|
| `name` | action id with `.` replaced by `__` → `inbound__query_shortages` |
| `title` | action `title` |
| `description` | action `description` + `" Requires confirmation."` when `confirm = true` |
| `inputSchema` | action `input_schema`, plus optional property `confirm_token` (string) when `confirm = true` |
| `annotations.destructiveHint` | `confirm` |
| `annotations.readOnlyHint` | `true` for `builtin:search` / `builtin:get` |

### Built-in read tools (always present when the user can read ≥ 1 object)

| Tool | Input | Behaviour |
|------|-------|-----------|
| `orbiteus__list_objects` | `{}` | Same as `GET /schema/objects` |
| `orbiteus__search_objects` | `{ object, filter?, q?, sort?, limit?, expand? }` | Same as REST list with `count=capped`; `filter` uses the action filter format; `limit` ≤ 100 |
| `orbiteus__get_object` | `{ object, id, expand? }` | Same as REST get |
| `orbiteus__aggregate_objects` | `{ object, op, field?, group_by?, filter?, limit? }` | Same as `…/aggregate` ([38 F3](./38-parity-features.md#f3--aggregates)) |
| `orbiteus__semantic_search_objects` | `{ object, query, limit? }` | Records of objects with `embed_fields` ([38 F17](./38-parity-features.md#f17--semantic-search-over-records-embed_fields)), `limit` ≤ 10 |
| `orbiteus__search_knowledge` | `{ query, collection_id?, limit? }` | Same as `POST /knowledge/search`, `limit` ≤ 10; present only when the user can read `knowledge.document` ([35](./35-knowledge-layer.md)) |

Objects with `ai_visible = false` never appear in these tools
([38 F16](./38-parity-features.md#f16--ai-exposure-per-object-ai_visible)).
Tool-call mapping below applies to action tools; the `orbiteus__*` read
tools call the corresponding read services directly (same RBAC, audit not
written for reads). The same tool definitions are given to server-side
agents ([39 F10](./39-parity-features-product.md#f10--agents-agent-runs-chat)),
plus `orbiteus__delegate` for agents with delegation rights.

## Tool call mapping

```
tools/call name=X arguments=A
  action_id = X.replace("__", ".")
  confirm_token = A.pop("confirm_token", None)
  result = actions.invoke(principal(actor=ai), action_id, input=A, confirm_token,
                          idempotency_key = "mcp:" + session_id + ":" + request_id)
```

### Results

- Success ⇒ `content: [{ type: "text", text: <compact JSON of output> }]`
  and `structuredContent: <output>`.
- Confirmation required ⇒ `isError: false`, text:

```
CONFIRMATION REQUIRED. Ask the user to confirm: "<summary>".
If they confirm, call this tool again with the same arguments and
"confirm_token": "<token>".
```

- RBAC / validation / action errors ⇒ `isError: true`, text
  `"<code>: <title>"` (no stack traces, no SQL).

## Resources

Not exposed in 2.0.0 — read tools and knowledge search cover the need
(out of v2.0.0 scope, [ADR-0030](./adr/0030-scope-2-0-0.md)).

## OAuth 2.1 (phase 2 — task T18)

| Endpoint | Purpose |
|----------|---------|
| `GET /.well-known/oauth-protected-resource` | RFC 9728 metadata, `authorization_servers = [ORB_PUBLIC_URL]` |
| `GET /.well-known/oauth-authorization-server` | RFC 8414 metadata |
| `POST /oauth/register` | RFC 7591 dynamic client registration (public clients) |
| `GET /oauth/authorize` | Redirects to SPA route `/oauth/consent?…` (user must be logged in) |
| `POST /oauth/authorize/decision` | SPA posts approve/deny (cookie + CSRF) |
| `POST /oauth/token` | `authorization_code` (PKCE S256 required) and `refresh_token` grants |

Access token = JWT with `act = "ai"`, `cid = <client_id>`, TTL 1 h.
Refresh token opaque (32 bytes base64url), SHA-256 hashed, rotating, 30 days;
reuse of a rotated refresh token revokes the grant.

`crates/orbiteus-store/migrations/0002_oauth.sql` (task T18):

```sql
CREATE TABLE kernel_oauth_clients (
  id             uuid PRIMARY KEY,
  client_id      text NOT NULL UNIQUE,          -- random 24 chars, returned by /oauth/register
  client_name    text NOT NULL,
  redirect_uris  text[] NOT NULL,               -- exact match only
  created_at     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE kernel_oauth_codes (
  code_hash              text PRIMARY KEY,      -- sha256 hex
  client_id              text NOT NULL REFERENCES kernel_oauth_clients(client_id) ON DELETE CASCADE,
  tenant_id              uuid NOT NULL REFERENCES kernel_tenants(id),
  user_id                uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  redirect_uri           text NOT NULL,
  code_challenge         text NOT NULL,         -- S256 only
  expires_at             timestamptz NOT NULL,  -- now + 60 s
  used_at                timestamptz
);

CREATE TABLE kernel_oauth_grants (
  id                  uuid PRIMARY KEY,
  client_id           text NOT NULL REFERENCES kernel_oauth_clients(client_id) ON DELETE CASCADE,
  tenant_id           uuid NOT NULL REFERENCES kernel_tenants(id),
  user_id             uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  refresh_hash        text NOT NULL UNIQUE,
  refresh_expires_at  timestamptz NOT NULL,
  rotated_at          timestamptz,
  revoked_at          timestamptz,
  created_at          timestamptz NOT NULL DEFAULT now(),
  last_used_at        timestamptz
);
CREATE INDEX kernel_oauth_grants_user_idx ON kernel_oauth_grants (user_id);
```

Users see and revoke connected MCP clients on `/admin/tokens` (section
"Connected apps": `GET /api/v2/auth/oauth-grants`, `DELETE /api/v2/auth/oauth-grants/{id}`).
Deactivating a user revokes their grants.

## Required tests

1. Unauthenticated ⇒ 401 with `WWW-Authenticate`.
2. `tools/list` for a user without roles ⇒ no action tools.
3. Tool list hides an action when one `requires` permission is missing.
4. `tools/call` writes audit with `actor = ai` and `mcp_client`.
5. Confirm flow over MCP returns the instruction text, then succeeds.
6. `orbiteus__search_objects` respects record rules.
