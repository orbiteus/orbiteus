# 33 — Definition of Done (v2.0.0)

`v2.0.0` ships when **every** box is checked with evidence (CI job link,
test name, or screenshot). No partial credit.

## 1. Rust-native bar

- [x] Default `docker compose -f docker-compose.v2.yml up` runs `nginx`,
      `orbiteusd`, `db`, `redis` only; no Python process.
- [x] All `/api/v2/*` and `/mcp` traffic is served by `orbiteusd`.
- [x] No PyO3 / embedded interpreter in any crate (`cargo tree` check in CI).

## 2. Identity

- [x] Login with cookie session; refresh rotation; reuse detection.
- [x] TOTP + recovery codes.
- [x] PATs; OAuth 2.1 + PKCE for MCP clients; connected apps revocable.
- [x] OIDC single sign-on with JIT users (tested against a mock provider and one real IdP).
- [x] CSRF enforced on cookie mutations.
- [x] Login rate limits.
- [x] JWT and secrets key rotation procedures executed once (36).
- [x] Production TLS hybrid `X25519MLKEM768` (nginx OpenSSL ≥ 3.5; rustls
      aws-lc-rs, not `ring`). Evidence: handshake group + `cargo tree` (45).

## 3. Data, RBAC, audit

- [x] Kernel + module migrations via `orbiteusd migrate`; checksum guard.
- [x] Generic CRUD with all query operators from 19.
- [x] All 10 RBAC tests from 21 green.
- [x] Tenant isolation tests green (404 cross-tenant).
- [x] Every mutation path writes one audit row; sensitive fields redacted.
- [x] Audit retention setting and daily prune.
- [x] Idempotency on mutations and actions.
- [x] ETag / `If-Match` on updates (412 on conflict).

## 4. Actions and AI

- [x] Built-in handlers: search, get, create, update, connector_call, mail_send.
- [x] Confirmation flow over REST and MCP.
- [x] Custom actions: `module:` handlers; no Python runtime in the image.
- [x] MCP: action tools + read tools + knowledge search; per-user tool list; `actor = ai` audit.
- [x] Knowledge layer: upload txt/md/csv/json/html/pdf, chunking, vector search with an
      OpenAI-compatible provider, full-text fallback without a provider, RBAC on results.
- [x] Assistant (any MCP client) completes the reference scenario from
      [31-recipe-new-module.md](./31-recipe-new-module.md) end-to-end on the demo stack.

## 5. Integration

- [x] `http_json` connector: pull with cursor, call with placeholders.
- [x] Sync scheduler with lock; idempotent upserts; `refs` resolution.
- [x] Outbox: retries, dead letters, crash recovery.

## 6. Frontend

- [x] `orbiteus-web` on the versions in 03; Vite + shadcn (CalTraining); no Mantine/Next.js/axios/Python; no ORM field-loop forms.
- [x] White-label: `app.toml` / `orbiteusd init`; login, title, OpenAPI, MCP name from instance identity; no hardcoded Orbiteus chrome (ADR-0036).
- [x] Core ship set ([43](./43-core-ship-set.md), ADR-0039): 1.x sidebar
      (AI / Settings / Technical), dashboard Companies/Users/Modules, catalog
      Base + Locales + Authentication; CalTraining pages, not JSON views.
- [x] Login (password, TOTP, SSO), shell, tokens, connectors, knowledge.
- [x] Module recipe in [31](./31-recipe-new-module.md) is documentation only (not a shipped `inbound` module).
- [x] i18n en + pl + de + fr for shipped strings.
- [x] Playwright e2e green on the compose stack.

## 7. Operations

- [x] Health, metrics, JSON logs with request_id.
- [x] Images: non-root, distroless kernel, pinned base images.
- [x] `deploy/v2/env.example` complete; secrets never logged (test).
- [x] `cargo deny` and Node license checks green.
- [x] Backup/restore of Postgres **and the files volume** executed once per
      [36-operations-runbook.md](./36-operations-runbook.md).
- [x] `orbiteusd` CLI commands from 36 all work (`init`, `create-tenant`, `rotate-secrets`,
      `knowledge reindex`, `audit prune`, `import-v1`).

## 8. Parity with 1.x (ADR-0031)

- [x] Every row of [37-parity-with-1x.md](./37-parity-with-1x.md) marked
      "same", "changed", or "added" is implemented and has a passing test
      (tasks T29–T40).
- [x] A 1.x customer workflow is replayed on 2.0: login → module data →
      aggregate dashboard → scheduled report → webhook delivery → portal
      comment → assistant chat with a tool call.
- [x] A new object is created end-to-end from one model TOML:
      `make-migration` → `migrate` → REST/OpenAPI/MCP available →
      `pnpm scaffold` screen compiles.

## 9. Docs

- [x] `docs/2.0/` design freeze complete (00–45, ADR 0025–0040); behaviour matches these files.
- [x] [44-implementation-tracker.md](./44-implementation-tracker.md) all items `[x]`.
- [x] `docker compose up --build` is the documented run path (T24).
- [x] 2.0 trees (`crates/`, `orbiteus-web/`) are greenfield; not a file-for-file port of `backend/` or `admin-ui/` (ADR-0037).
- [x] 03 "Locked at freeze" filled.
- [x] CHANGELOG `2.0.0` entry.
- [x] Website copy follows [01-positioning.md](./01-positioning.md);
      README hero changed **only** with written product-owner approval.
