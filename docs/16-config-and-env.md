# 16 — Configuration and environment

All configuration is environment variables. `orbiteusd` loads `.env` in
development only (`dotenvy`, when `ORB_ENV=development`). Missing required
variables abort startup with a clear message.

## `orbiteusd`

| Variable | Required | Default | Purpose |
|----------|----------|---------|---------|
| `ORB_ENV` | no | `development` | `development` \| `production` \| `test` |
| `ORB_BIND` | no | `0.0.0.0:8080` | Kernel listen address **inside** the container / process. Compose nginx is the public listener. |
| `ORB_HTTP_BIND` | compose | `127.0.0.1` | Host bind for nginx. `0.0.0.0` to expose on the LAN. |
| `ORB_HTTP_PORT` | compose | `18080` | Host HTTP published by nginx (not 8080) |
| `ORB_HTTPS_PORT` | compose | `18443` | Host HTTPS published by nginx |
| `ORB_PUBLIC_URL` | yes | — | External base URL, e.g. `http://localhost:18080` or `https://app.example.com` (cookies, OAuth). Production is **https**; TLS = hybrid ML-KEM at nginx ([45](./45-pqc.md)) |
| `ORB_APP_TOML` | no | `./app.toml` | Application identity file ([40](./40-white-label.md)) |
| `ORB_APP_NAME` | prod: if no toml | — | Overrides `app.toml` `name` |
| `ORB_APP_SLUG` | no | from toml | Overrides `app.toml` `slug` |
| `ORB_SHOW_ENGINE_BADGE` | no | from toml | `true`/`false`; login/welcome “Powered by Orbiteus” |
| `ORB_DATABASE_URL` | yes | — | `postgres://user:pass@db:5432/orbiteus` |
| `ORB_DATABASE_MAX_CONNECTIONS` | no | `20` (`32` in `.env.example`; host script sizes this) | sqlx pool size |
| `ORB_DATABASE_SEA_MAX_CONNECTIONS` | no | `0` = max(4, sqlx/4) | SeaORM pool (CRUD; keep smaller than sqlx) |
| `TOKIO_WORKER_THREADS` | no | Tokio default = CPU count | Tokio runtime threads; compose sets this from `HOST_NCPU` |
| `ORB_REDIS_URL` | yes | — | `redis://redis:6379/0` (compose: `redis://:${REDIS_PASSWORD}@redis:6379/0`) |
| `REDIS_PASSWORD` | compose | `change-me-redis-in-dev-16` | Redis `requirepass`. Compose-only; not read by `orbiteusd` except via `ORB_REDIS_URL`. Replace in production. |
| `ORB_JWT_SECRET` | yes | — | ≥ 32 random bytes, base64 |
| `ORB_JWT_SECRET_PREVIOUS` | no | empty | Verify-only during rotation ([36](./36-operations-runbook.md)) |
| `ORB_SECRETS_KEY` | yes | — | Exactly 32 bytes, base64 (AES-256-GCM for connector secrets, TOTP) |
| `ORB_SECRETS_KEY_PREVIOUS` | no | empty | Decrypt-only during rotation |
| `ORB_MODULES_PATH` | no | `./modules` (host); `/usr/share/orbiteus/modules` in compose | Directory with modules. Compose **must** override the host `./modules` from `.env`, or the kernel starts with an empty registry and object CRUD 404s. |
| `ORB_MODULES_ENABLED` | no | all found | Comma list, e.g. `base,knowledge` |
| `ORB_ACTION_TIMEOUT_MS` | no | `30000` | Default per action unless `timeout_ms` set |
| `ORB_ACCESS_TTL_SECS` | no | `900` | Access JWT TTL |
| `ORB_REFRESH_TTL_SECS` | no | `604800` | Refresh token TTL |
| `ORB_COOKIE_SECURE` | no | `true` if production | `Secure` flag on cookies |
| `ORB_CORS_ORIGINS` | no | empty | Comma list; empty ⇒ same-origin only |
| `ORB_RATE_LIMIT_ENABLED` | no | `true` | Redis rate limits |
| `ORB_RATE_LIMIT_FAIL_OPEN` | no | `true` except production | Redis I/O: skip 429 (`true`) or 429 (`false`). Production default **fail-closed**. |
| `ORB_RATE_LIMIT_USER` | no | `3000` | Authenticated req / user / window ([23](./23-realtime-cache-ratelimit.md)). Instance operator; not a module setting. |
| `ORB_RATE_LIMIT_TENANT` | no | `30000` | Authenticated req / tenant / window |
| `ORB_RATE_LIMIT_IP` | no | `120` | Unauthenticated req / IP / window |
| `ORB_RATE_LIMIT_LOGIN_EMAIL` | no | `10` | `POST /auth/login` / email / window |
| `ORB_RATE_LIMIT_LOGIN_IP` | no | `30` | `POST /auth/login` / IP / window |
| `ORB_RATE_LIMIT_MCP_USER` | no | `120` | `/mcp` tool calls / user / window |
| `ORB_RATE_LIMIT_WINDOW_SECS` | no | `60` | Counter window for all buckets |
| `ORB_CONNECTOR_SSRF` | no | `strict` in production, else `loopback` | `http_json` URL policy ([27](./27-connectors.md)) |
| `ORB_TRUSTED_PROXIES` | no | `127.0.0.1/32,::1/128` | CIDRs whose `X-Forwarded-For` is trusted (add the compose network) |
| `ORB_SMTP_URL` | no | empty | `smtps://user:pass@smtp.example.com:465`; empty ⇒ mail logged, not sent |
| `ORB_MAIL_FROM` | if SMTP | — | `Name <noreply@example.com>`; display name defaults to instance `name` |
| `ORB_LOG_LEVEL` | no | `info` | `tracing` filter, e.g. `info,orbiteus_rbac=debug` |
| `ORB_OTEL_ENDPOINT` | no | empty | OTLP HTTP endpoint; empty ⇒ tracing export off |
| `ORB_BOOTSTRAP_EMAIL` | no | empty | With password: create superadmin on first `serve` if no users exist |
| `ORB_BOOTSTRAP_PASSWORD` | no | empty | Refused in production if shorter than 16 chars |
| `ORB_BOOTSTRAP_TENANT_SLUG` | no | `default` | Tenant for bootstrap admin |
| `ORB_DEMO_HINT` | no | `false` | If `true`, public `/api/v2/branding` includes bootstrap email/password for the login card. Demo hosts only. |
| `ORB_FILES_PATH` | no | `/data/files` | Volume for uploaded files ([35](./35-knowledge-layer.md)) |
| `ORB_BUILD_CACHE_MAX_GB` | no | `3` | Cap for Cargo `target/` only (GiB), not application data. `0` disables prune. Compose interpolates `${ORB_BUILD_CACHE_MAX_GB:-3}`. Layers: incremental, then `target/debug`, then whole `target/`. Slim debuginfo: `.cargo/config.toml`. |
| `ORB_BUILD_CACHE_AUTO` | no | `true` | `false`/`0` skips automatic prune on `check`/`serve`/`migrate`/`worker`. CLI `prune-build-cache` still honours the cap. |
| `ORB_FILES_MAX_BYTES` | no | `26214400` | Max upload size (25 MiB) |
| `ORB_EMBEDDINGS_URL` | no | empty | OpenAI-compatible base URL, e.g. `https://api.openai.com/v1`; empty ⇒ full-text search only |
| `ORB_EMBEDDINGS_MODEL` | if URL | — | e.g. `text-embedding-3-small`, `bge-m3` |
| `ORB_EMBEDDINGS_API_KEY` | no | empty | Bearer for the provider (empty for local Ollama) |
| `ORB_EMBEDDINGS_SEND_DIMENSIONS` | no | `false` | `true` ⇒ send `"dimensions": 1024` (OpenAI `text-embedding-3-*`) |
| `ORB_KNOWLEDGE_CONCURRENCY` | no | `2` | Parallel ingest jobs per replica |
| `ORB_AGENT_MAX_SECONDS` | no | `600` | Max agent run duration |
| `ORB_OIDC_ISSUER` … `ORB_OIDC_LABEL` | no | empty (SSO off) | Eight variables listed in [20-auth-sessions.md](./20-auth-sessions.md#single-sign-on-oidc) |

### Generate secrets

```bash
openssl rand -base64 48   # ORB_JWT_SECRET
openssl rand -base64 32   # ORB_SECRETS_KEY (must decode to exactly 32 bytes)
```

## `orbiteus-web`

| Variable | Default | Purpose |
|----------|---------|---------|
| `ORB_KERNEL_URL` | `http://127.0.0.1:8080` | Dev proxy target in `vite.config.ts` |

The UI has **no secrets**. Never put tokens in `VITE_*`. Product name and
logo come from `GET /api/v2/branding` ([40](./40-white-label.md)), not
`VITE_APP_NAME`. `ORB_DEMO_HINT` is the only exception: it republishes the
bootstrap login on the public branding JSON for a demo host. Leave it off
everywhere else.

## Files

| File | Committed | Purpose |
|------|-----------|---------|
| `app.toml` | yes (app identity) | White-label name/logo ([40](./40-white-label.md)) |
| `.env.example` (2.0 section) | yes | All keys above, fake values |
| `.env` | **no** | Local values |
| `deploy/v2/env.example` | yes | Production template |
