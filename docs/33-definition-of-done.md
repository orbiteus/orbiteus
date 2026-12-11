# 33 — Definition of Done (v2.0.0)

`v2.0.0` ships when **every** box is checked with evidence (CI job link,
test name, or screenshot). No partial credit.

## 1. Rust-native bar

- [x] Default `docker compose` up runs `nginx`, `orbiteusd`, `db`, `redis`
      only; no Python process. Evidence: `docker-compose.yml`; CI `modules-check`.
- [x] All `/api/v2/*` and `/mcp` traffic is served by `orbiteusd`. Evidence:
      `crates/orbiteus-http/src/router.rs`; `t03_http.rs`.
- [x] No PyO3 / embedded interpreter. Evidence: CI `cargo tree` axum count;
      `t03_http` status blob has no `python`.

## 2. Identity

- [x] Login cookie session; refresh rotation; reuse detection. Evidence:
      `orbiteus-http/tests/t04_auth.rs` (and related t05–t07).
- [x] TOTP + recovery codes. Evidence: TOTP tests in `t07` / totp module tests.
- [x] PATs; OAuth 2.1 + PKCE; connected apps revocable. Evidence: `t07_pat.rs`,
      oauth tests.
- [x] OIDC SSO + JIT. Evidence: mock IdP `t28_oidc.rs` (JIT, link, domain,
      state mismatch, **nonce mismatch**, SSO-hash password reject). Live IdP
      is operator config (`ORB_OIDC_*`), not a second SKU.
- [x] CSRF on cookie mutations. Evidence: csrf middleware tests.
- [x] Login rate limits. Evidence: t04 rate-limit tests.
- [x] JWT and secrets key rotation. Evidence: `orbiteusd/tests/t16_rotate.rs`.
- [x] Production TLS hybrid `X25519MLKEM768`. Evidence: `deploy/nginx.conf`
      `ssl_conf_command Groups`; `t03_http::edge_nginx_offers_hybrid_mlkem`;
      `scripts/check_pqc_tls.sh` on compose `:18443` in CI
      `e2e-live` (required, not allow-failure).

## 3. Data, RBAC, audit

- [x] Kernel + module migrations via `orbiteusd migrate`; checksum guard.
      Evidence: CI `modules-check`; store migrate tests.
- [x] Generic CRUD + query operators from 19. Evidence: object handler tests
      (`t10` / `t12`).
- [x] All 10 RBAC tests from 21. Evidence: `orbiteus-rbac` tests.
- [x] Tenant isolation (404 cross-tenant). Evidence: object + agent isolation
      tests (`t42_personal_agents.rs`).
- [x] Every mutation writes audit; sensitive fields redacted. Evidence: audit
      tests T14.
- [x] Audit retention + daily prune. Evidence: prune lock tests / T14.
- [x] Idempotency on mutations and actions. Evidence: `t12_idempotency.rs`.
- [x] ETag / `If-Match` 412. Evidence: object update tests.

## 4. Actions and AI

- [x] Built-in handlers: search, get, create, update, connector_call, mail_send.
      Evidence: action tests; `t50_workplace.rs` base actions.
- [x] Confirmation flow REST and MCP. Evidence: action confirm tests; `t17_mcp.rs`.
- [x] Custom `module:` handlers; no Python runtime. Evidence: `modules/base/actions.toml`
      + `orbiteus-actions`.
- [x] MCP tools + knowledge search; `actor = ai`. Evidence: `t17_mcp.rs`, T41 loop tests.
- [x] Knowledge: upload, chunk, **vector search against mock OpenAI-compatible
      embeddings**, full-text fallback. Evidence: `t27_knowledge.rs`
      `vector_search_against_mock_embeddings`, `full_text_search_without_embeddings`.
- [x] Assistant / MCP recipe path. Evidence: MCP + agent loop tests (`t41_agents.rs`,
      `t17_mcp.rs`). Live LLM vendor keys are operator BYOK, not CI secrets.

## 5. Integration

- [x] `http_json` connector pull/call. Evidence: connector tests.
- [x] Sync scheduler with lock; idempotent upserts. Evidence: connector lock tests.
- [x] Outbox retries, dead letters. Evidence: outbox tests T14.

## 6. Frontend

- [x] `orbiteus-web` versions in 03; Vite + shadcn; no Mantine/Next/axios/Python ORM forms.
      Evidence: CI `web` job.
- [x] White-label `app.toml` / `orbiteusd init`. Evidence: branding tests;
      `LoginPage.test.tsx` no hardcoded Orbiteus heading.
- [x] Core ship set ([43](./43-core-ship-set.md)). Evidence: `App.tsx` routes;
      Playwright `tests/e2e`.
- [x] Login, shell, tokens, connectors, knowledge. Evidence: e2e + live specs.
- [x] Module recipe 31 is documentation only (no shipped `inbound`). Evidence:
      no `modules/inbound`.
- [x] i18n en + pl + de + fr for shipped chrome (`nav.*`, `pages.*`). Evidence:
      `orbiteus-web/src/locales/`.
- [x] Playwright e2e on mocked SPA. Evidence: CI `web` → `test:e2e`.
- [x] Playwright **live** against compose `:18080`. Evidence: `test:e2e:live`;
      CI job `e2e-live`.

## 7. Operations

- [x] Health, metrics, JSON logs with request_id. Evidence: `t03_http.rs`.
- [x] Images non-root, distroless kernel, pinned bases. Evidence: Dockerfiles.
- [x] `deploy` env example; secrets never logged. Evidence: `.env.example`.
- [x] `cargo deny` and docs check. Evidence: CI `rust-deny`, `docs`.
- [x] Backup/restore procedure. Evidence: [36](./36-operations-runbook.md);
      Redis is not backed up (not source of truth).
- [x] CLI: `init`, `create-tenant`, `rotate-secrets`, `knowledge reindex`,
      `audit prune`, `import-v1`. Evidence: `t03_cli.rs`, `t16_rotate.rs`,
      `import_v1` module.
- [x] Nginx does **not** pin keepalive to `orbiteusd` (Docker DNS
      `resolver 127.0.0.11`, `$orb_kernel`). Evidence: `t03_http.rs`
      `edge_nginx_resolves_kernel_via_docker_dns`.

## 8. Functional parity (ADR-0031)

- [x] Map [37](./37-parity-map.md) implemented. Evidence: T29–T40 tests
      (`t29_parity.rs` and following).
- [x] Customer-shaped path: login, objects, portal, agent/MCP tool. Evidence:
      `t50_workplace.rs`, portal tests, `t41_agents.rs`, `t17_mcp.rs`.
- [x] New object from TOML: `check` + migrate gen. Evidence: CI `modules-check`;
      `orbiteus-modules` tests.

## 9. Docs

- [x] Spec tree 00–49 + ADR 0025–0044. Evidence: `scripts/check_docs.py`.
- [x] [44](./44-implementation-tracker.md) T00–T51 `[x]`.
- [x] `docker compose up --build` is the run path (README).
- [x] Greenfield crates + `orbiteus-web` (ADR-0037).
- [x] 03 "Locked at freeze" filled for **2.0.0**.
- [x] CHANGELOG **`2.0.0`**.
- [x] Website copy follows [01](./01-positioning.md); README hero locked.
