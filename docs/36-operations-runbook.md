# 36 — Operations runbook

Procedures for the instance operator. Every command runs inside the
`orbiteusd` image, e.g.
`docker compose -f docker-compose.yml run --rm orbiteusd <command>`.

## CLI reference (`orbiteusd`)

| Command | Purpose |
|---------|---------|
| `init --name "Acme Ops" --slug acme-ops` | Write `app.toml` + branding placeholders (white-label; ADR-0036) |
| `serve` | Run HTTP + MCP + background loops (outbox, sync, cleanup) |
| `migrate` | Apply pending kernel and module migrations |
| `make-migration <module> --name <name>` | Generate the next module migration from model TOMLs (development) |
| `check` | Validate modules against the database (CI gate) |
| `seed [--tenant acme] [--demo]` | Apply missing seed records (`--demo`: demo data too) |
| `create-tenant --slug acme --name "ACME Sp. z o.o."` | Create a tenant; prints its id |
| `create-admin --tenant acme --email a@acme.com` | Create a superadmin; password read from stdin |
| `list-tenants` | Slug, name, active, user count |
| `rotate-secrets` | Re-encrypt all `*_enc` columns with the current `ORB_SECRETS_KEY` |
| `knowledge reindex [--tenant acme] [--all \| --stale]` | Enqueue re-ingestion |
| `audit prune [--tenant acme]` | Apply audit retention now (also runs daily) |
| `import-v1 --from <url> --roles-map roles.toml [--dry-run]` | Import tenants/users/roles from a previous Orbiteus install |

Tenants are never created through the public API in 2.0.0.

## First installation

1. `orbiteusd init --name "Acme Ops" --slug acme-ops` (or edit committed
   `app.toml`). The UI must not still say Orbiteus
   ([40](./40-white-label.md)).
2. Copy `deploy/v2/env.example` → `.env`, fill all required values
   ([16-config-and-env.md](./16-config-and-env.md)).
3. `docker compose -f docker-compose.yml up -d db redis` (`files-init` chowns `/data/files` to distroless uid 65532 on first `up`)
4. `docker compose -f docker-compose.yml run --rm orbiteusd migrate`
5. `… run --rm orbiteusd create-tenant --slug acme --name "ACME"`
6. `… run --rm orbiteusd create-admin --tenant acme --email admin@acme.com`
7. `docker compose -f docker-compose.yml up -d`
8. Log in, assign roles, create a PAT, connect an MCP client.

## Rate limits (instance, not per-module)

Defaults are chapter 23 (`3000` user / `30000` tenant / 60 s). Change them in
`.env` or `.env.host` (written by `scripts/compose-host-env.sh`), then
`docker compose up -d` so `orbiteusd` restarts. If `:18080` returns **502**
after a kernel recreate, `docker compose restart nginx` (stale Docker DNS).
Compose interpolates
`ORB_RATE_LIMIT_USER` / `_TENANT` / `_IP` / `_LOGIN_*` / `_MCP_USER` /
`_WINDOW_SECS`.

| Goal | What to set |
|------|-------------|
| Quiet office SPA / tighter prod | lower `ORB_RATE_LIMIT_USER` / `_TENANT` (e.g. 600 / 6000) |
| Load lab / many PAT+MCP | leave defaults (3000 / 30000) |
| Login brute-force tighter | lower `ORB_RATE_LIMIT_LOGIN_EMAIL` / `_LOGIN_IP` |
| Disable (dev only) | `ORB_RATE_LIMIT_ENABLED=false` |

Solution authors control `searchable` / filters on **their** objects. They
do not own these buckets.

## TLS (production)

nginx must speak TLS 1.3 with hybrid group **`X25519MLKEM768`**
([45](./45-pqc.md)). Verify after deploy:

```bash
openssl s_client -connect "$HOST:443" -tls1_3 2>/dev/null | grep -E 'Negotiated TLS|X25519MLKEM768|Server Temp Key'
```

Expect the KEM group, not ECDH-only. Certificates may stay ECDSA/RSA.

## Backup

What to back up:

| Data | How | Frequency |
|------|-----|-----------|
| PostgreSQL | `pg_dump -Fc -d orbiteus -f orbiteus-$(date +%F).dump` | daily, keep 30 |
| Files volume (`ORB_FILES_PATH`) | `restic`/`rsync` snapshot of the volume | daily, keep 30 |
| `.env` secrets | password manager / secret store (not with the dumps) | on change |
| Redis | **not needed** (no source-of-truth data; see Cache flush) | — |

Take the database dump **before** the files snapshot: a file referenced by a
newer document can be missing only if it was uploaded between the two; the
reverse (orphan file) is harmless.

## Cache flush ([23](./23-realtime-cache-ratelimit.md))

There is **no object cache**. Clearing Redis does not “refresh CRM rows”.

| Goal | Do this | What actually drops |
|------|---------|---------------------|
| Stale RBAC / PAT in RAM | rolling restart `orbiteusd` + `orbiteusd-worker` | `RoleCache`, `PatCache`, `PolicySet`, OpenAPI `OnceLock` |
| Role cache on other replicas | already: grant/revoke `PUBLISH orb:rbac:invalidate` | local maps; TTL 60 s is the backstop |
| Revoke a PAT immediately | `DELETE` the token (or deactivate user) | `PatCache.invalidate_user`; 30 s TTL if a replica missed it |
| Stale SPA lists | wait SSE (2 s debounce) or hard-reload; logout clears TanStack | browser Query + HTTP cache |
| Stuck hashed JS | rebuild `web` (new content hash) | Vite filenames; `index.html` must be `no-store` (T51.3) |
| Redis only | **dev:** `redis-cli -a "$REDIS_PASSWORD" FLUSHDB` | rate-limit counters + locks. **prod: do not.** In-process login buckets still hold until the window rolls. |

Do **not** `FLUSHALL` in production. Do **not** vacuum Postgres as a cache
clear.

## Restore (tested at least once per release — DoD item)

1. Stop `orbiteusd` and `nginx`.
2. `dropdb orbiteus && createdb orbiteus` (or restore into a new database).
3. `pg_restore -d orbiteus --no-owner orbiteus-YYYY-MM-DD.dump`
4. Restore the files volume snapshot of the same day.
5. Restore `.env` with the **same** `ORB_SECRETS_KEY` (otherwise connector
   secrets and TOTP secrets cannot be decrypted).
6. `orbiteusd migrate` (applies migrations newer than the backup, if any).
7. Start services; check `/health/ready` and log in.

Targets: RPO 24 h, RTO 2 h for the single-host deployment.

## Key rotation

### `ORB_JWT_SECRET`

1. Set `ORB_JWT_SECRET_PREVIOUS` = old value, `ORB_JWT_SECRET` = new value.
2. Restart `orbiteusd`. New tokens are signed with the new secret; tokens
   signed with the previous secret are still **accepted** (verify-only).
3. After 1 hour (> access TTL 15 min, > OAuth access TTL 1 h), remove
   `ORB_JWT_SECRET_PREVIOUS` and restart.

Refresh tokens and PATs are opaque hashes — not affected.

### `ORB_SECRETS_KEY`

Ciphertext format for every `*_enc` column: `nonce (12 bytes) || ciphertext+tag`.

1. Set `ORB_SECRETS_KEY_PREVIOUS` = old key, `ORB_SECRETS_KEY` = new key.
   Decryption tries the current key, then the previous one.
2. Restart `orbiteusd`.
3. Run `orbiteusd rotate-secrets` — re-encrypts `kernel_connector_instances.secret_enc`
   and `kernel_users.totp_secret_enc` (and future `*_enc` columns) with the
   current key, in batches of 500 rows, one transaction per batch.
4. Remove `ORB_SECRETS_KEY_PREVIOUS`, restart.

## Enabling and disabling modules

Two levels:

- **Per tenant** (day-to-day): `/admin/modules` in the SPA or
  `PUT /api/v2/admin/modules/{name}` — immediate, no restart, data kept
  ([38 F13](./38-parity-features.md#f13--per-tenant-module-enablement)).
- **Installed on the instance** (`ORB_MODULES_ENABLED`, below): decides which
  modules exist at all; changing it needs a restart.

- Install: add the name to `ORB_MODULES_ENABLED`, `orbiteusd migrate`,
  `orbiteusd check`, restart.
- Uninstall: remove the name, restart. Effects:
  - Objects, actions, roles, MCP tools, and REST routes of the module
    disappear immediately.
  - Its tables and data stay untouched. Migrations of disabled modules are
    not run.
  - Role assignments stay in `kernel_user_roles` and are ignored (logged at
    `warn` once per role code at startup).
- Re-enable restores everything as it was. **Nothing is ever dropped
  automatically**; removing data is a manual SQL operation with a backup.
- A module cannot be disabled while an enabled module lists it in
  `depends_on` (`orbiteusd serve` refuses to start).

## Audit retention

- Per tenant setting `kernel_settings` key `audit.retention_days`
  (integer ≥ 30, or absent = keep forever). Set via
  `PUT /api/v2/admin/settings/audit.retention_days`.
- A daily job (02:30 UTC, one replica via Redis lock `orb:lock:audit-prune`)
  deletes rows older than the retention in batches of 10,000.
- `auth.*` and `admin.*` operations are kept at least 365 days regardless of
  the setting (security investigations).

## Upgrades

1. Read the CHANGELOG for the target version.
2. Back up (see above).
3. Pull new images / checkout the new tag.
4. `orbiteusd migrate` (one-shot service), then restart `orbiteusd`.
5. After recreate of `orbiteusd`, nginx re-resolves `orbiteusd` via Docker
   DNS (`resolver 127.0.0.11`, `$orb_kernel` in `deploy/nginx.conf`). If a
   502 remains, `docker compose exec nginx nginx -s reload`.
6. Rolling restart is safe for patch and minor versions: migrations are
   additive (expand → migrate → contract across releases).

## Health checklist

| Check | Expected |
|-------|----------|
| `GET /health/ready` | 200 |
| `GET /api/v2/system/status` | kernel + SeaORM + Vite/React tiles healthy; `knowledge.stale_chunks` = 0 |
| `orb_outbox_pending` | stable, not growing |
| `orb_outbox_dead_total` | no increase (investigate dead rows in `kernel_outbox`) |
| Connector `last_error` in admin UI | empty |
