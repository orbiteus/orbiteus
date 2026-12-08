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
| MCP | `crates/orbiteus-http/tests/t17_mcp.rs` | Streamable HTTP `/mcp` via `tower::ServiceExt` (PAT) |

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
| Parity (1.x) | acceptance items of T29–T40 ([32](./32-implementation-plan.md)); `make-migration` and `scaffold` use golden files |
| AI surface (T41) | mock OpenAI-compatible server in `crates/orbiteus-http/tests/t41_agents.rs`; no-credential mock fallback; allowlist deny; `ai.monthly_token_budget`; tool invoke `actor = ai`; `needs_llm` injects provider without the key; `tick_agents` cron in `orbiteusd` tests; Playwright Agent Console + `orbiteus-chart` |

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

Remaining of 21: **9 (action missing permission) is T13 `t13_actions`**. |

## T10 — generic objects

| Test | File | Must prove |
|------|------|------------|
| `crud_query_etag_schema_and_rbac` | `orbiteus-http/tests/t10_objects.rs` | CRUD; every list operator; unknown/injection field 400 `validation.query`; unique 409; stale If-Match 412 and row unchanged; audit on update; schema lists `okmod.item`; clerk delete/get-without-grant is **404** (spec 21); `request_id` in problem JSON is not `unknown`; UUID-shaped `number` string binds as text; sensitive `notes` in audit is `***`; HTTP 21.3 `okmod.own` sees only own rows; no-role list 403 / get 404; other-tenant superadmin get 404; `GET /api/v2/admin/audit`; soft-delete + `active=false` |

## T11 — OpenAPI

| Test | File | Must prove |
|------|------|------------|
| `openapi_31_has_okmod_paths_and_instance_title` | `orbiteus-http/tests/t11_openapi.rs` | `openapi: 3.1.0`; `info.title` = instance name; object + action paths; `/api/v2/admin/audit`; `components` object present; action path has `x-orbiteus-action` |

## T18 — OAuth 2.1 for MCP

| Test | File | Must prove |
|------|------|------------|
| `oauth_pkce_flow_mcp_and_refresh_reuse` | `orbiteus-http/tests/t18_oauth.rs` | Register; PKCE; wrong verifier `invalid_grant`; access JWT on `/mcp`; refresh rotate; reuse `invalid_grant`; connected-apps list + revoke |

## T28 — OIDC

| Test | File | Must prove |
|------|------|------------|
| `oidc_jit_creates_user_with_default_roles` | `orbiteus-http/tests/t28_oidc.rs` | JIT user `!sso` + default roles |
| `oidc_links_existing_email` | same | Existing email gets identity row |
| `oidc_domain_denied` | same | `auth.oidc_domain` |
| `oidc_state_mismatch` | same | `auth.oidc_state` |
| `sso_hash_rejects_password_login` | same | `!sso` password login 401 |
| `oidc_unsafe_next_redirects_home` | same | `next=//evil.com` → `/` |
| `unsafe_next_falls_back_to_root` | `orbiteus-http/src/oidc.rs` | Relative path only |

## T27 — knowledge layer

| Test | File | Must prove |
|------|------|------------|
| `fixed_input_boundaries_and_overlap` | `orbiteus-knowledge/src/chunk.rs` | Chunker boundaries and overlap |
| `upload_txt_html_pdf_ready_docx_415` | `orbiteus-http/tests/t27_knowledge.rs` | txt/html/pdf ingest; `.docx` 415 |
| `full_text_search_without_embeddings` | same | FTS hits when embeddings URL empty |
| `vector_search_against_mock_embeddings` | same | Vector mode against mock 1024-d provider |
| `reader_rbac_and_collection_role_copy` | same | Hidden collection; allowed_roles copy |
| `model_change_excludes_stale_then_reindex` | same | Stale embeddings excluded; reindex restores |
| `provider_500_retry_then_failed` | same | Provider 500 is retryable; fail_doc ⇒ `failed` |
| `mcp_search_knowledge_respects_rbac` | same | MCP search tool + same row rules |
| `KnowledgePage` | `orbiteus-web/src/features/knowledge/KnowledgePage.test.tsx` | Search hits from mocked API |

## T23 — inbound module

| Test | File | Must prove |
|------|------|------------|
| `clerk_query_ok_create_erp_forbidden_manager_confirms` | `orbiteus-http/tests/inbound.rs` | Clerk query 200; create_erp_return 403; manager 409 then 200 + outbox |
| `mcp_manager_sees_inbound_tools` | same | `tools/list` has inbound `__` tools |
| `inbound_sync_upserts_then_unchanged` | `orbiteus-connectors/tests/inbound_sync.rs` | 3/2/5 then unchanged |
| `draft_groups_by_supplier_empty_is_no_shortages` | `orbiteus-actions/tests/inbound.rs` | Domain `inbound.no_shortages`; group lines |
| `InboundPage` | `orbiteus-web/src/features/inbound/routes/InboundPage.test.tsx` | Rows from mocked action |
| `modules-check` | CI | `orbiteusd migrate && check` with `ORB_MODULES_PATH=modules` |

## T20 — SPA scaffold

| Test | File | Must prove |
|------|------|------------|
| `branding_uses_instance_name_not_engine_default` | `orbiteus-http/tests/t20_branding.rs` | Public `GET /api/v2/branding` `name` is instance identity |
| `LoginPage` heading | `orbiteus-web/src/features/auth/LoginPage.test.tsx` | Heading is branding `name`, not a hardcoded engine string |
| `lint` / `typecheck` / `test` / `build` / `gen:api` | CI `web` job | Scaffold green; `schema.ts` matches `openapi.json` |

## T21 — Auth screens and shell

| Test | File | Must prove |
|------|------|------------|
| login + TOTP + logout | `orbiteus-web/tests/e2e/login.spec.ts` | Heading, TOTP step, SYSTEM nav, logout |
| `SYSTEM nav IA` | `orbiteus-web/src/components/layout/nav.test.ts` | AI / Settings / Technical labels |
| `patch_me_language` | `orbiteus-http/tests/t20_branding.rs` | Language switch persists |

## T22 — Admin screens

| Test | File | Must prove |
|------|------|------------|
| PAT once + 412 | `orbiteus-web/tests/e2e/admin.spec.ts` | Token shown once; edit form conflict copy |
| `UserEditForm` 412 | `orbiteus-web/src/features/admin/UserEditForm.test.tsx` | Conflict message |
| `patch_user_stale_if_match_is_412` | `orbiteus-http/tests/t20_branding.rs` | Kernel 412 on stale `If-Match` |

## T19 — SSE

| Test | File | Must prove |
|------|------|------------|
| `sse_receives_object_updated_after_patch` | `orbiteus-http/tests/t19_sse.rs` | After PATCH, subscriber gets `event: object.updated` |
| `sse_hides_object_without_read` | same | User without `read` on the object gets no event |
| `sse_keepalive_comment_ping` | same | Keep-alive comment `: ping` (20 s in prod; tests use 80 ms) |

## T17 — MCP (PAT)

| Test | File | Must prove |
|------|------|------------|
| `mcp_unauthenticated_is_401_with_www_authenticate` | `orbiteus-http/tests/t17_mcp.rs` | 25.1: no PAT ⇒ 401 + `WWW-Authenticate` resource_metadata |
| `mcp_tools_list_no_roles_has_no_action_tools` | same | 25.2: user without roles has no `okmod__*` tools |
| `mcp_tools_list_hides_action_without_requires` | same | 25.3: missing `requires` hides the action tool |
| `mcp_tools_call_audit_actor_ai_and_mcp_client` | same | 25.4: `tools/call` audit `actor=ai` + `mcp_client` |
| `mcp_confirm_instruction_then_succeeds` | same | 25.5: confirm instruction text, then success with token |
| `mcp_search_objects_respects_own_row_rules` | same | 25.6: `orbiteus__search_objects` respects 21.3 own-rows |
| initialize `serverInfo.name` | same (`session` helper) | instance slug (`acme-ops`), not hardcoded `orbiteus` |

## T16 — connectors

| Test | File | Must prove |
|------|------|------------|
| `pull_paginates_and_call_fills_path` | `orbiteus-connectors/tests/t16_http_json.rs` | 27.1: cursor pages + `{sku}` path placeholder |
| `rustls_provider_is_aws_lc` | same | rustls default provider is aws-lc-rs |
| `sync_upsert_second_run_unchanged` | `orbiteus-connectors/tests/t16_sync.rs` | 27.2: second sync `unchanged`, `updated_at` stable |
| `two_replicas_do_not_share_lock_heartbeat_extends` | same | 27.4: Redis NX lock; heartbeat only for owner |
| `secrets_never_returned_in_api` | `orbiteus-http/tests/t16_connectors.rs` | 27.3: create/get omit secret material |
| `rotate_secrets_reencrypts_then_old_key_unneeded` | `orbiteusd/tests/t16_rotate.rs` | `rotate-secrets` then decrypt with new key only |

## T15 — `module:` handlers

| Test | File | Must prove |
|------|------|------------|
| `missing_compiled_handler_fails_run` | `orbiteus-http/tests/t15_handlers.rs` | 24.5 rewritten: `module:` not compiled ⇒ 500, run `failed` (no Python worker) |
| `ping_and_effects_atomic_with_run` | same | ping 200; `mail.send` effect ⇒ run `queued` + outbox; unknown effect rolls back `object.create` with run `failed` |
| `check_lists_compiled_module_handlers` | `orbiteusd/tests/t08_check.rs` | `orbiteusd check` prints compiled `module:` paths |
| `missing_compiled_handler_fails_check` | same | TOML `module:` not in binary ⇒ check error |

## T14 — outbox drain and mail

| Test | File | Must prove |
|------|------|------------|
| `skip_locked_two_tasks_split_one_row` | `orbiteus-store/tests/t14_outbox.rs` | Two concurrent `claim` calls process one row once |
| `backoff_then_dead_at_twelve` | same | After failure `next_attempt_at` ≈ 10s; 12th failure ⇒ `dead` |
| `stale_running_reset` | same | `running` > 5 min ⇒ `pending` |
| `finish_completes_action_run` | same | Last outbox `done` sets action run `succeeded` |
| `prune_keeps_auth_under_365_and_honours_retention` | same | Retention deletes old `object.*`; keeps `auth.*`/`admin.*` < 365 days |
| `empty_smtp_is_done` | `orbiteusd` worker unit | No SMTP URL ⇒ log + success |
| `mail_send_enqueues_and_run_completes_after_drain` | `orbiteus-http/tests/t14_mail.rs` | `builtin:mail_send` ⇒ `queued` + outbox; drain ⇒ run `succeeded` |
| `audit_prune_cli_deletes_expired` | `orbiteusd/tests/t14_cli.rs` | Prune deletes rows older than `audit.retention_days` |
| `unhandled_kind_does_not_burn_attempts` | `orbiteus-store/tests/t14_outbox.rs` | `knowledge.ingest` / `connector.call` deferred, attempts stay 0 |

## T13 — actions

| Test | File | Must prove |
|------|------|------------|
| `actions_permission_validation_search_confirm_and_runs` | `orbiteus-http/tests/t13_actions.rs` | 24.1 no permission ⇒ 403 + audit denied; 24.2 invalid input ⇒ 422 `errors` with pointers; 24.3 `builtin:search` respects 21.3 own-rows; 24.4 confirm 409 then 200 then reused token 409; `GET /actions` only invocable; `GET /action-runs` own only (`all=true` 403 for non-admin) |

## T12 — idempotency and rate limits

| Test | File | Must prove |
|------|------|------------|
| `idempotency_replay_conflict_and_in_progress` | `orbiteus-http/tests/t12_idempotency.rs` | replay header + same id; different body 409 `idempotency.conflict`; in-progress 409 |
| `unauthenticated_rate_limit_returns_429` | same | 121st unauthenticated request 429 `Retry-After` |
| `pat_uses_user_bucket_not_ip` | same | 121 PAT requests are not 429 (user 600, not ip 120) |
| `redis_pubsub_invalidates_other_cache` | `orbiteus-http/tests/t09_admin.rs` | `PUBLISH orb:rbac:invalidate` evicts another `RoleCache` |
| `redis_error_is_fail_open` | `orbiteus-http/src/auth/ratelimit.rs` | Redis I/O error on a bucket does not become 429 |
| `nested_sensitive_is_stars` | `orbiteus-http/src/objects/validate.rs` | Nested sensitive fields in audit diffs are `***` |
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
