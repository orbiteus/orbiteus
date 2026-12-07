# 30 — Testing

Every task card in [32-implementation-plan.md](./32-implementation-plan.md)
lists required tests. A PR without them is not done.

## Test infrastructure

```bash
docker compose -f docker-compose.v2.test.yml up -d   # postgres:5433, redis:6380
export ORB_DATABASE_URL=postgres://orbiteus:orbiteus@localhost:5433/orbiteus_test
export ORB_REDIS_URL=redis://localhost:6380/0
```

## Rust

| Kind | Where | Tool |
|------|-------|------|
| Unit | `#[cfg(test)] mod tests` in the same file | `cargo test` |
| Integration (DB) | `crates/<crate>/tests/*.rs` | `#[sqlx::test]` — fresh database per test |
| HTTP | `crates/orbiteus-http/tests/*.rs` | build `Router`, call with `tower::ServiceExt::oneshot` |
| MCP | `crates/orbiteus-mcp/tests/*.rs` | rmcp client against an in-process server |

Integration test skeleton:

```rust
#[sqlx::test(migrations = false)]
async fn clerk_sees_only_own_deliveries(pool: PgPool) -> anyhow::Result<()> {
    let app = test_support::app_with_modules(pool, &["inbound"]).await?; // runs kernel+module migrations
    let t = app.tenant("acme").await?;
    let anna = app.user(&t, "anna@acme.test", &["inbound.clerk"]).await?;
    let ben  = app.user(&t, "ben@acme.test",  &["inbound.clerk"]).await?;
    app.as_user(&anna).post_json("/api/v2/objects/inbound/delivery", json!({"number":"A-1","supplier_id": app.supplier(&t).await?})).await?.assert_status(201);
    let list = app.as_user(&ben).get("/api/v2/objects/inbound/delivery").await?;
    list.assert_status(200);
    assert_eq!(list.json()["total"], 0);
    Ok(())
}
```

`crates/test-support/` (dev-dependency only) provides `app_with_modules`,
`tenant`, `user`, `as_user`, request helpers, mock embeddings, and a mock
LLM server. `anyhow` is allowed in tests.

## Mandatory test themes (kernel)

| Theme | Minimum cases |
|-------|---------------|
| Tenant isolation | read/update/delete by id from another tenant ⇒ 404 |
| RBAC | the 10 cases in [21-rbac-engine.md](./21-rbac-engine.md) |
| Audit | every mutation path writes exactly one audit row with correct `actor` |
| Auth | login, wrong password, TOTP step, refresh rotation, reuse detection, CSRF |
| Idempotency | replay, conflict, in-progress |
| Actions | the 6 cases in [24-actions-runtime.md](./24-actions-runtime.md) |
| MCP | the 6 cases in [25-mcp-server.md](./25-mcp-server.md) |
| SQL safety | field name with quote/semicolon in query ⇒ 400, no SQL executed |
| Concurrency | stale `If-Match` ⇒ 412, row unchanged |
| Knowledge | the 8 cases in [35-knowledge-layer.md](./35-knowledge-layer.md) |
| SSO | the cases in task T28 ([32-implementation-plan.md](./32-implementation-plan.md)) — mock OIDC provider in `test-support` |
| Operations | `init`, `create-tenant`, `rotate-secrets`, `audit prune` CLI integration tests |
| White-label | `app.toml` / `ORB_APP_NAME` on OpenAPI title, public `/branding`, MCP `serverInfo.name`; production without identity ⇒ startup error ([40](./40-white-label.md)) |
| PQC | rustls aws-lc-rs not `ring`; nginx/OpenSSL ≥ 3.5; handshake group `X25519MLKEM768` ([45](./45-pqc.md)) |
| Parity (1.x) | acceptance items of T29–T40 ([32](./32-implementation-plan.md)); `make-migration` and `scaffold` use golden files; agents use a mock LLM server in `test-support` |

## Frontend

```bash
pnpm --dir orbiteus-web lint
pnpm --dir orbiteus-web typecheck
pnpm --dir orbiteus-web test        # vitest + jsdom
pnpm --dir orbiteus-web build
```

- Unit: utilities, problem parsing, hooks with a mocked `api`.
- Component: forms (validation messages from 422), confirm dialog flow.
- E2E (Playwright, `tests/e2e`): login (+TOTP), list + create in the
  example module, invoke action with confirmation, logout. Login heading
  matches instance `name` from `app.toml`. Runs against
  `docker-compose.v2.yml` with seeded data.

## T02 — store / migrations (run after the card)

Postgres must be the **test** compose (or CI service), not a random host cluster:

```bash
docker compose -f docker-compose.v2.test.yml up -d
export DATABASE_URL=postgres://orbiteus:orbiteus@127.0.0.1:5433/orbiteus_test
export ORB_DATABASE_URL="$DATABASE_URL"
cargo test -p orbiteus-store -- --nocapture
```

| Test | File | Must prove |
|------|------|------------|
| `fresh_db_migrates` | `tests/t02_store.rs` | Empty DB applies `0001_kernel.sql`; `kernel_tenants` exists |
| `second_run_is_noop` | same | Second `migrate::run` applies 0 files; `applied_at` unchanged |
| `edited_applied_file_checksum_error` | same | Tampering `0001_kernel.sql` after apply ⇒ `StoreError::ChecksumMismatch` |
| `concurrent_runners_one_applies` | same | Two concurrent `run`s: exactly one applies; one row in `kernel_schema_migrations` |
| `audit_row_rolls_back_with_tx` | same | `record` in a rolled-back tx leaves 0 rows; `record_standalone` commits 1 |
| `audit_sanitizes_password_keys` | same | `password` / `token` in diff/metadata stored as `"***"` |
| `outbox_enqueue_and_idempotency` | same | Outbox row `pending`; idempotency start + store + fetch replay fields |
| `seaorm_and_sqlx_connect_to_compose` | same | SeaORM + sqlx pools `SELECT 1` on `DATABASE_URL` |

Also still run the workspace gate: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, `cargo deny check licenses sources`.

## T03 — `orbiteusd` + HTTP skeleton

Postgres + Redis = **test** compose (or CI services):

```bash
docker compose -f docker-compose.v2.test.yml up -d
export DATABASE_URL=postgres://orbiteus:orbiteus@127.0.0.1:5433/orbiteus_test
export ORB_DATABASE_URL="$DATABASE_URL"
export ORB_REDIS_URL=redis://127.0.0.1:6380/0
cargo test -p orbiteus-http -p orbiteusd -- --nocapture
```

| Test | File | Must prove |
|------|------|------------|
| `init_writes_app_toml_second_run_needs_force` | `orbiteusd/tests/t03_cli.rs` | `init --name "Acme Ops"` writes `app.toml`; second run fails without `--force` |
| `init_invalid_slug_rejected` | same | `--slug NOPE` rejected |
| `refuse_serve_when_pending` / `pending_then_refuse` | same | `serve` gate: pending SQL ⇒ error; after migrate ⇒ ok |
| `create_tenant_rejects_invalid_and_duplicate` | same | slug regex + unique slug |
| `bootstrap_creates_admin_once` | same | `ORB_BOOTSTRAP_*` inserts one admin; second serve is a no-op |
| `check_subcommand_ok` | same | `orbiteusd check` exits 0 (`check: ok`) |

## T08 — module loader

| Test | File | Must prove |
|------|------|------------|
| `valid_fixture_loads_topo` | `orbiteus-modules/tests/t08_modules.rs` | valid TOML loads; order is dependency order |
| `fail_name_mismatch` … `fail_python` | same | each rule 1–2, 4–6 has a precise error |
| `fail_unknown_key` | same | `deny_unknown_fields` |
| `check_tables_valid_and_missing` | `orbiteusd/tests/t08_check.rs` | rule 3: columns match; missing `m_*` ⇒ error |
| `check_ok_empty_modules_without_db` | same | empty `ORB_MODULES_PATH` ⇒ `check: ok (0 modules)` |

## T09 — RBAC

| Test | File | Must prove |
|------|------|------------|
| `grant_no_rule_is_unrestricted` | `orbiteus-rbac` policy | 21.2 |
| `own_rows_rule` | same | 21.3 SQL bind `$user_id` |
| `unrestricted_role_wins` | same | 21.4 |
| `two_rules_union` | same | 21.5 OR |
| `update_escape_scope_denied` | same | 21.7 |
| `no_role_deny` | same | no grant ⇒ Deny (HTTP 403/404 in T10) |
| `admin_users_roles_settings_and_deactivate` | `orbiteus-http/tests/t09_admin.rs` | `kernel.admin` list; cache after PUT roles; PAT revoked on deactivate; cannot self-deactivate |
| `non_admin_forbidden` | same | 403 `rbac.forbidden` |

Remaining of 21: **9 → T13**. |

## T10 — generic objects

| Test | File | Must prove |
|------|------|------------|
| `crud_query_etag_schema_and_rbac` | `orbiteus-http/tests/t10_objects.rs` | CRUD; every list operator; unknown/injection field 400 `validation.query`; unique 409; stale If-Match 412 and row unchanged; audit on update; schema lists `okmod.item`; clerk cannot delete (403); no-role list 403 / get 404; other-tenant superadmin get 404; soft-delete + `active=false` |

## T11 — OpenAPI

| Test | File | Must prove |
|------|------|------------|
| `openapi_31_has_okmod_paths_and_instance_title` | `orbiteus-http/tests/t11_openapi.rs` | `openapi: 3.1.0`; `info.title` = instance name; object + action paths |

## T12 — idempotency and rate limits

| Test | File | Must prove |
|------|------|------------|
| `idempotency_replay_conflict_and_in_progress` | `orbiteus-http/tests/t12_idempotency.rs` | replay header + same id; different body 409 `idempotency.conflict`; in-progress 409 |
| `unauthenticated_rate_limit_returns_429` | same | 121st unauthenticated request 429 `Retry-After` |
| `live_ok_and_request_id_on_404` | `orbiteus-http/tests/t03_http.rs` | `X-Request-Id` on live + 404; 404 is `application/problem+json` |
| `ready_ok_metrics_and_status_tiles` | same | ready 200; `/metrics`; status tiles rust/axum/vite, never python/nextjs |
| `not_ready_body_names_redis` | same | 503 body `{ "redis": "down" }` |
| `ready_503_when_redis_stops_responding` | same | ready 503 when Redis does not PING |

## T04 — auth / cookies / CSRF

Postgres + Redis = **test** compose. Rate-limit test needs Redis.

```bash
export DATABASE_URL=postgres://orbiteus:orbiteus@127.0.0.1:5433/orbiteus_test
export ORB_REDIS_URL=redis://127.0.0.1:6380/0
cargo test -p orbiteus-auth -p orbiteus-http -- --nocapture
```

| Test | File | Must prove |
|------|------|------------|
| `argon2_round_trip` / `bcrypt_verifies_and_asks_rehash` | `orbiteus-auth` password | argon2id match; `$2b$` ⇒ `OkRehash` |
| `previous_secret_verifies_until_removed` | `orbiteus-auth` jwt | previous HS256 verifies only while `ORB_JWT_SECRET_PREVIOUS` is set |
| `login_ok_sets_cookies_and_me` | `orbiteus-http/tests/t04_auth.rs` | login 200; `orb_at`/`orb_rt` HttpOnly; `orb_csrf` not HttpOnly; `/me` 200; logout 204 |
| `wrong_password_401_and_audit` | same | 401 `auth.invalid_credentials` + `auth.login_failed` audit |
| `bcrypt_hash_rehashed_to_argon2id` | same | stored hash becomes `$argon2id$` after login |
| `csrf_missing_on_logout_is_403` | same | cookie POST without `X-CSRF-Token` ⇒ 403 `auth.csrf` |
| `inactive_user_401` | same | inactive user ⇒ 401 `auth.unauthenticated` |
| `eleventh_login_per_minute_is_429` | same | 11th login/email/min ⇒ 429 `rate_limit.exceeded` |
| `previous_jwt_secret_accepted_only_while_configured` | same | Bearer signed with previous secret works, then 401 |
| `change_password_then_old_fails` | same | `/auth/password` then old password 401 |

## T05 — refresh rotation

| Test | File | Must prove |
|------|------|------------|
| `refresh_rotates_and_old_token_kills_family` | `orbiteus-http/tests/t05_refresh.rs` | 204 + new cookies; reused `orb_rt` ⇒ 401 + family revoked + `auth.refresh_reuse` |
| `unknown_refresh_is_session_expired` | same | unknown token ⇒ 401 `auth.session_expired` and cookies cleared |
| `refresh_without_csrf_is_403` | same | refresh without `X-CSRF-Token` ⇒ 403 |

## T06 — TOTP

| Test | File | Must prove |
|------|------|------------|
| `totp_round_trip_current` | `orbiteus-auth` totp | otpauth URL + current code verifies |
| `totp_login_requires_code_then_succeeds` | `orbiteus-http/tests/t06_totp.rs` | login after enable ⇒ `requires_totp`; valid code sets cookies |
| `recovery_code_works_once` | same | recovery code logs in once, then 401 |

## T07 — personal access tokens

| Test | File | Must prove |
|------|------|------------|
| `pat_shown_once_cookie_only_and_revoke` | `orbiteus-http/tests/t07_pat.rs` | create 201 with `orb_pat_` shown once; list has prefix not secret; PAT `/me` 200; PAT POST `/tokens` 401; revoke then `/me` 401 |

## CI jobs (GitLab `.gitlab-ci.yml`, mirrored in GitHub Actions)

| Job | Commands | Blocks merge |
|-----|----------|--------------|
| `rust-fmt-clippy` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings` | yes |
| `rust-test` | services postgres+redis; `cargo test --workspace` | yes |
| `rust-deny` | `cargo deny check` (licenses, advisories) | yes |
| `modules-check` | `cargo run -p orbiteusd -- migrate && cargo run -p orbiteusd -- check` | yes |
| `web` | lint, typecheck, test, build, `gen:api` drift check | yes |
| `e2e` | compose up, Playwright | yes on `orbiteus-2.0` and tags |
| `docs` | `python3 scripts/check_docs.py` | yes |
