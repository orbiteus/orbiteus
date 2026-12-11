# 23 — Realtime, cache, rate limiting

All three use Redis 7 (`ORB_REDIS_URL`). Redis is **not** a source of truth:
losing Redis data must never lose business data.

## Redis key map

| Key / channel | Type | TTL | Purpose |
|---------------|------|-----|---------|
| `orb:rbac:invalidate` | pub/sub channel | — | Role cache eviction `"<tenant>:<user>"` |
| `orb:rt:<tenant_id>` | pub/sub channel | — | Realtime events for one tenant |
| `orb:rl:<bucket>:<id>:<window>` | string counter | window + 5 s | Rate limit counters |
| `orb:lock:sync:<connector_instance_id>` | string `SET NX PX` | 10 min | One sync per connector across replicas |
| `orb:lock:audit-prune` | string `SET NX PX` | 30 min | One audit prune per day across replicas |

## Realtime (SSE)

`GET /api/v2/realtime/sse?topics=object:*,agent-run:*`

- Auth: cookie or bearer. Response `text/event-stream`.
- Keep-alive comment `: ping` every 20 s.
- Topics:
  - `object:*` — any create/update/delete the principal may `read` (kernel.*
    only for `kernel.admin` / superadmin). Workplace SPA uses this.
  - `object:<module>.<object>` — any create/update/delete of that object type.
  - `record:<module>.<object>:<id>` — one record.
  - `action-run:<id>` — status changes of one action run.
  - `agent-run:*` / `agent-run:<id>` — agent run status (and deltas on `:id`).
- Event format:

```
event: object.updated
id: 0193a8…
data: {"object":"inbound.delivery","id":"0193…","op":"update","at":"2026-11-29T15:01:02Z"}
```

- Payload never contains field values — clients refetch via REST (RBAC
  applies there). Exception: `action-run` events carry `status` only.
- Publish path: after the write transaction **commits**, publish to
  `orb:rt:<tenant_id>`. Each replica forwards to its connected clients whose
  topics match **and** who can `read` the object.
- Bulk writers (connector sync) coalesce: at most one `object:` event per
  object per 5 s ([27-connectors.md](./27-connectors.md)). Clients also
  debounce refetches to ≥ 2 s per query key.
- Nginx: `proxy_buffering off` for `/api/v2/realtime/`.

## Cache — inventory and management (all layers)

**Invariant:** Redis and every in-process map are **not** sources of truth.
Losing them must never lose business data. Canonical object rows live in
Postgres. **Do not cache object bodies** in Redis or kernel RAM (RBAC +
ETag would desync). ETag / `If-Match` is concurrency control, not a
response cache.

**Invariant:** authenticated JSON (`/api/v2/*` cookie or PAT) is
`Cache-Control: no-store`. Public branding may be short-cached. Hashed
SPA assets may be immutable. `index.html` must not be immutable.

### Inventory (what exists today)

| Layer | What | Where | TTL / lifetime | Invalidation today | Notes |
|-------|------|-------|----------------|--------------------|-------|
| Postgres | Rows, audit, outbox | `db` | durable | SQL writes | Source of truth |
| Kernel `PolicySet` | Grants + record rules from TOML | process RAM | until restart | deploy / restart | Correct |
| Module registry | Loaded modules / models / actions | process RAM | until restart | deploy / restart | Correct |
| OpenAPI kernel spec | `OnceLock` static paths | process RAM | until restart | restart | Dynamic object paths merged per request |
| Role cache | `(tenant, user) → role codes` | RAM + Redis pub/sub | **60 s** | `PUBLISH orb:rbac:invalidate` + TTL | `crates/orbiteus-rbac/src/cache.rs` |
| PAT cache | token hash → user | RAM | **30 s** | `invalidate_user` on revoke / deactivate / password change | `auth/pat_cache.rs`; last-used touch ≤ 1/min |
| Rate-limit counters | `orb:rl:…` | Redis string | window + 5 s | expire | Fail **open** if Redis down |
| Sync / prune locks | `orb:lock:…` | Redis `SET NX PX` | 10–30 min | TTL | Not a data cache |
| SSE fan-out | `orb:rt:<tenant>` | Redis pub/sub | — | n/a | Event hints only, no field values |
| HTTP ETag | object / user `etag` | Postgres + response header | per row | write bumps etag | SPA must send `If-Match` on PATCH |
| TanStack Query | list/detail JSON | browser | `staleTime` **30 s** default; branding **60 s** | prefix `invalidateQueries`; SSE debounce **2 s**; logout `clear()`; SSE reconnect invalidates **all** | `query.ts`, `realtime.ts` |
| Branding query | `GET /branding` | browser | 60 s | invalidate `["branding"]` after admin save | |
| Locale | `orb_lang` cookie | browser | session / persist | language switch **reloads document** | not Redis |
| Edge gzip | HTML/CSS/JS/JSON | nginx | n/a | n/a | Compression; **off** on `/api/` and `/metrics` |
| SPA files | Vite `dist/` | `web` nginx | **no Cache-Control** | new hash on rebuild | **Gap** |
| Browser HTTP cache | any | browser | heuristic | — | **Gap:** API may be stored; `index.html` may stick |
| System status tile `cache` | label only | status JSON | per request | n/a | Probes Postgres, **not** Redis/RBAC cache |
| Docker image layers | build cache | daemon | until prune | `--no-cache` / new digest | Operator, not product |
| Knowledge chunks / embeddings | `m_knowledge_*` | Postgres | durable | reindex | Canonical index, not a cache |

Query-key map used by SSE (`queryKeysForObject`) must match the keys
screens actually use. **Gap:** workplace agents live under `["my","agents"]`
and runs under `["agent-runs"]`; SSE still maps `kernel.agent` →
`["admin","agents"]`. Cross-tab writes can show stale Agents/Runs until
30 s staleTime or a reconnect.

### Correct management (normative)

1. **Never cache canonical objects** outside Postgres. Lists are fetched
   through RBAC every time the SPA considers them stale or SSE says so.
2. **Identity caches are short and explicit.** Roles 60 s + pub/sub.
   PAT 30 s + explicit invalidate on revoke, deactivate, password change,
   TOTP reset. A replica that misses pub/sub still expires on TTL.
3. **Policy / modules / OpenAPI** change only on deploy → process
   restart is the invalidation. Do not hot-reload TOML in 2.0.0.
4. **HTTP**
   - `/api/v2/*`, `/mcp`, `/oauth/*`: `Cache-Control: no-store`,
     `Pragma: no-cache`.
   - `GET /api/v2/branding` (public): `Cache-Control: public, max-age=60`.
   - Vite hashed `/assets/*`: `Cache-Control: public, max-age=31536000, immutable`.
   - SPA `index.html` and `/`: `Cache-Control: no-store`.
5. **TanStack Query:** default `staleTime` 30 s; `refetchOnWindowFocus`
   off (SSE is the live path). Keys: `[module, object, …]` or
   documented kernel aliases in `realtime.ts`. Invalidate by **prefix**.
   Logout always `queryClient.clear()`.
6. **SSE:** payloads stay hints. Debounce ≥ 2 s per object type. Kernel
   restart → reconnect → invalidate **all** queries.
7. **Nginx** does not `proxy_cache` API or SSE. `proxy_buffering off` on
   `/api/` and `/mcp`. Gzip off on `/api/` and `/metrics`.
8. **Status:** tile `cache` reports Redis PING + role-cache subscriber
   alive, not a fake “Kernel cache API” string. Overall `degraded` if
   Redis is down (rate-limit fail-closed in production still applies).
9. **Operators:** rolling kernel restart flushes RAM caches. Redis
   `FLUSHDB` is allowed in **development only**; production never flushes
   rate-limit/lock DB as a “cache clear” (it is the same Redis). There is
   no object cache to flush.

### T51 (implemented)

Middleware `cache_headers` sets API/MCP/OAuth `no-store` and public branding
`max-age=60`. `deploy/nginx.web.conf` sets hashed `/assets/` immutable and
`index.html` `no-store`. SSE `queryKeysForObject` covers workplace agents,
runs, evals, share-links. Status tile `cache` follows Redis PING. Tests:
[30](./30-testing.md) T51.

## Rate limiting

Fixed window counters with `INCR` + `EXPIRE` (one Lua script, atomic).
**Defaults** below; the **instance operator** changes them with `ORB_RATE_LIMIT_*`
(`.env`, `.env.host`, compose). Solution modules must not fork `rate_layer.rs`.

| Bucket | Default | Env | Applies to |
|--------|---------|-----|-----------|
| `ip` | 120 | `ORB_RATE_LIMIT_IP` | unauthenticated requests |
| `login_email` | 10 | `ORB_RATE_LIMIT_LOGIN_EMAIL` | `/auth/login` per lowercased email |
| `login_ip` | 30 | `ORB_RATE_LIMIT_LOGIN_IP` | `/auth/login` per IP |
| `user` | 3000 | `ORB_RATE_LIMIT_USER` | authenticated requests per user |
| `tenant` | 30000 | `ORB_RATE_LIMIT_TENANT` | all authenticated requests per tenant |
| `mcp_user` | 120 | `ORB_RATE_LIMIT_MCP_USER` | `/mcp` tool calls per user |

Window: `ORB_RATE_LIMIT_WINDOW_SECS` (default 60).

SPA workplace at these defaults: SSE + 30 s query staleTime. One user can
sustain ~50 RPS until the 3000/min bucket. Login brute-force stays tight
(`LOGIN_EMAIL` 10 / `LOGIN_IP` 30). Operators may lower USER/TENANT in
production. Do not set `ORB_RATE_LIMIT_ENABLED=false` in production.

Exceeded ⇒ `429 rate_limit.exceeded` with `Retry-After` (seconds to window
end). The kernel also keeps a **per-window in-process counter** (capped /
pruned) so `FLUSHALL` on Redis cannot bypass login buckets until the window
rolls or `orbiteusd` restarts. Redis down ⇒ **fail closed** in
`ORB_ENV=production` (429, `warn`);
**fail open** in development/test unless `ORB_RATE_LIMIT_FAIL_OPEN` is set.
Log `warn` at most once per minute.

Client IP: `X-Forwarded-For` first entry **only** when the direct peer is in
`ORB_TRUSTED_PROXIES` (CIDR list, default `127.0.0.1/32,::1/128`, plus the
docker network in compose); otherwise the socket peer address.
