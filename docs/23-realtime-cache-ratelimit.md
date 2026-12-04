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

`GET /api/v2/realtime/sse?topics=object:inbound.delivery,action-run:<id>`

- Auth: cookie or bearer. Response `text/event-stream`.
- Keep-alive comment `: ping` every 20 s.
- Topics:
  - `object:<module>.<object>` — any create/update/delete of that object type.
  - `record:<module>.<object>:<id>` — one record.
  - `action-run:<id>` — status changes of one action run.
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

## Cache

| Cached | Where | TTL | Invalidation |
|--------|-------|-----|--------------|
| Compiled `PolicySet` | memory | process lifetime | restart (files change only with deploy) |
| User roles | memory | 60 s | `orb:rbac:invalidate` |
| Module registry | memory | process lifetime | restart |
| OpenAPI document | memory | process lifetime | restart |

No object data is cached in 2.0.0. Postgres is fast enough; caching rows
would complicate RBAC.

## Rate limiting

Fixed window counters with `INCR` + `EXPIRE` (one Lua script, atomic).

| Bucket | Limit | Window | Applies to |
|--------|-------|--------|-----------|
| `ip` | 120 | 60 s | unauthenticated requests |
| `login_email` | 10 | 60 s | `/auth/login` per lowercased email |
| `login_ip` | 30 | 60 s | `/auth/login` per IP |
| `user` | 600 | 60 s | authenticated requests per user |
| `tenant` | 6000 | 60 s | all requests per tenant |
| `mcp_user` | 120 | 60 s | `/mcp` tool calls per user |
| `knowledge_search` | 60 | 60 s | knowledge searches per user (REST + MCP; each costs one embedding call) |
| `knowledge_upload` | 30 | 60 s | uploads per user |

Exceeded ⇒ `429 rate_limit.exceeded` with `Retry-After` (seconds to window
end). Redis down ⇒ **fail open** and log `warn` once per minute.

Client IP: `X-Forwarded-For` first entry **only** when the direct peer is in
`ORB_TRUSTED_PROXIES` (CIDR list, default `127.0.0.1/32,::1/128`, plus the
docker network in compose); otherwise the socket peer address.
