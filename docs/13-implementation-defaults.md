# 13 — Implementation defaults (binding)

Every row below is **decided**. Do not offer alternatives in PRs. To change
one, write an ADR that supersedes [ADR-0029](./adr/0029-implementation-defaults.md).

## Protocols

| # | Topic | Decision | Details |
|---|-------|----------|---------|
| D1 | Public API | REST + JSON under `/api/v2` | [19-api-contract.md](./19-api-contract.md) |
| D2 | Assistant access | MCP via `rmcp`, Streamable HTTP at `/mcp` | [25-mcp-server.md](./25-mcp-server.md) |
| D3 | MCP auth phase 1 | Personal access token `orb_pat_…` (per user) | [20-auth-sessions.md](./20-auth-sessions.md) |
| D4 | MCP auth phase 2 | OAuth 2.1, authorization code + PKCE S256, dynamic client registration | [25-mcp-server.md](./25-mcp-server.md) |
| D5 | Background work | `orbiteusd worker` drains the outbox in-process family (same image, argv). **No Python RPC.** ADR-0033. | [22-audit-outbox-idempotency.md](./22-audit-outbox-idempotency.md) |
| D6 | Realtime | SSE `GET /api/v2/realtime/sse`; Redis pub/sub between replicas | [23-realtime-cache-ratelimit.md](./23-realtime-cache-ratelimit.md) |
| D7 | Errors | RFC 9457 `application/problem+json` with `code` + `request_id` | [29-errors-observability.md](./29-errors-observability.md) |
| D8 | OpenAPI | 3.1 document at `/api/v2/openapi.json`, built at boot | [19-api-contract.md](./19-api-contract.md) |

## Data

| # | Topic | Decision |
|---|-------|----------|
| D9 | Database | PostgreSQL 16 (`pgvector/pgvector:pg16` image) |
| D10 | Kernel tables | Prefix `kernel_` |
| D11 | Object tables | `m_{module}_{object}`, one typed table per canonical object |
| D12 | Migrations | SeaORM (`sea-orm-migration`); generated from model TOML via `orbiteusd make-migration`; table `kernel_schema_migrations` |
| D13 | Primary keys | UUIDv7 generated in Rust (`uuid` crate, feature `v7`) |
| D14 | Time | `timestamptz`, stored UTC, JSON RFC 3339 with `Z` |
| D15 | Money / decimals | `numeric(18,4)` in DB, JSON **string** (`"12.5000"`) |
| D16 | Soft delete | `active = false`; API never hard-deletes object rows |
| D17 | Email uniqueness | Global per instance: unique index on `lower(email)` |
| D18 | Grants | Loaded from module `security/access.toml` at boot (not editable in DB in 2.0.0) |
| D19 | Role assignment | Per tenant in `kernel_user_roles` |

## Security

| # | Topic | Decision |
|---|-------|----------|
| D20 | Password hash | argon2id (`argon2` crate defaults); verify legacy `$2b$` bcrypt, then rehash |
| D21 | Access token | JWT HS256, 15 min, cookie `orb_at` or Bearer |
| D22 | Refresh token | Opaque 32 bytes base64url, 7 days, SHA-256 hash in `kernel_sessions`, cookie `orb_rt` |
| D23 | CSRF | Cookie `orb_csrf` (not HttpOnly) must equal header `X-CSRF-Token` on cookie-auth mutations |
| D24 | 2FA | TOTP (`totp-rs`), SHA1, 6 digits, 30 s; 10 recovery codes, argon2id-hashed |
| D25 | Secrets at rest | AES-256-GCM (`aes-gcm`), key `SECRETS_KEY` (32 bytes, base64) |
| D26 | AI principal | Assistant acts **as the user**; audit `actor = "ai"` |

## Modules and actions

| # | Topic | Decision |
|---|-------|----------|
| D27 | Module manifest | `modules/<name>/module.toml` |
| D28 | Object schema | `modules/<name>/model/<object>.toml` |
| D29 | RBAC file | `modules/<name>/security/access.toml` |
| D30 | Actions file | `modules/<name>/actions.toml` |
| D31 | Rust runtime | Built-ins (`builtin:search\|get\|create\|update\|connector_call\|mail_send`) **and** `module:` handlers in the module crate |
| D32 | Custom logic | `runtime = "rust"` (default), `handler = "module:<path>"`. **No `runtime = "python"`** (ADR-0033) |
| D33 | Persistence | SeaORM 2 on sqlx for CRUD; raw sqlx only for bulk/`COPY` (ADR-0034) |
| D34 | Destructive actions | `confirm = true` ⇒ two-step call with `confirm_token` |
| D35 | Auto-UI | None. No menus or screens generated from modules |

## Frontend

| # | Topic | Decision |
|---|-------|----------|
| D36 | App | `orbiteus-web/`, Vite + React + TypeScript, pnpm (ADR-0035, CalTraining) |
| D37 | Router | React Router in `src/app/App.tsx`; never generated from modules or ORM |
| D38 | Styling | Tailwind 4 (`@tailwindcss/vite`), shadcn in `src/components/ui/` |
| D39 | HTTP | `openapi-fetch` with `credentials: "include"`; no axios |
| D40 | Server state | TanStack Query; no fetch inside `useEffect` |
| D41 | Forms | react-hook-form + zod on **feature pages**. Never loop SeaORM/TOML fields into inputs. If the request is a kanban/pipeline/calendar, ship that — not a generic object form. |
| D42 | i18n | i18next + react-i18next; JSON in `orbiteus-web/src/locales/<lang>/`. Switch = persist + full document reload (`orb_lang` cookie, `<html lang>`). No in-place `changeLanguage`. |

## Runtime and ports

| # | Topic | Decision |
|---|-------|----------|
| D43 | `orbiteusd` port | `8080` |
| D44 | Web dev | Vite `5173`, proxy `/api` `/mcp` `/health` → `http://127.0.0.1:8080` |
| D45 | Worker port | **Removed.** No Python process. |
| D46 | Config | Environment variables only ([16-config-and-env.md](./16-config-and-env.md)) |
| D47 | Logs | JSON lines via `tracing-subscriber` |
| D48 | Mail | SMTP via `lettre`, executed from the outbox |

## Added by ADR-0030 (scope 2.0.0)

| # | Topic | Decision |
|---|-------|----------|
| D49 | Knowledge layer | In 2.0.0, Rust only, core module `knowledge` ([35](./35-knowledge-layer.md)) |
| D50 | Embeddings | Instance-level OpenAI-compatible `/embeddings`, fixed **1024** dimensions, `vector(1024)` |
| D51 | No embeddings provider | Full-text search (`tsvector`, `simple` config) — knowledge still works |
| D52 | Document formats | txt, md, csv, json, html, pdf (text layer). Others ⇒ 415 |
| D53 | File storage | Local volume `ORB_FILES_PATH`, content-addressed, never auto-deleted |
| D54 | SSO | One OIDC issuer per instance, JIT users, no TOTP for SSO logins |
| D55 | Concurrency | Strong `ETag` from `updated_at`; `If-Match` optional, SPA always sends it |
| D56 | Tenants | Created by operator CLI `orbiteusd create-tenant`; no signup API |
| D57 | Migration order | Unapplied files run in ascending version order even after higher versions |
| D58 | Disabled module | Data and role assignments kept, never dropped automatically |
| D59 | Key rotation | `*_PREVIOUS` env vars (verify/decrypt only) + `orbiteusd rotate-secrets` |
| D60 | Audit retention | Per-tenant `audit.retention_days` ≥ 30; `auth.*`/`admin.*` ≥ 365 days |

## Added by ADR-0031 (full parity with 1.x)

| # | Topic | Decision |
|---|-------|----------|
| D61 | Object definition | Model TOML only; object tables generated by `orbiteusd make-migration`, never dropped automatically |
| D62 | FK labels | `?expand=` ⇒ `<field>__title`, batched, target RBAC applied |
| D63 | Aggregates | `…/aggregate`, ops count/sum/avg/min/max, ≤ 2 group_by, date buckets |
| D64 | Document numbers | `sequence` field pattern, allocated in the create transaction |
| D65 | Seeds | `seed/*.toml`, insert-only, keyed by `source_system='seed'` |
| D66 | Schedules | `[[schedule]]` in `actions.toml`, cron via `croner`, tenant system principal, one run per slot |
| D67 | Webhooks | HMAC-SHA256 over `timestamp.body`, outbox delivery, no sync events unless opted in |
| D68 | Agents and chat | Kernel owns definitions, runs, permissions, **and** the LLM loop; SSE streaming; identity+allowlist+trigger, not a visual workflow canvas ([47](./47-ai-surface.md)) |
| D69 | BYOK | Per-tenant credentials, decrypted in-kernel for the LLM call |
| D70 | Portal | Share links + portal routes in the same SPA, `portal_visible` fields only, actor `portal` |
| D71 | Modules per tenant | Installed via env, enabled per tenant in `kernel_tenant_modules` |
| D72 | Runtime UI | Only the ⌘K action dialog is generated at runtime; object screens come from the scaffolding CLI |

## Added by ADR-0036 (white-label)

| # | Topic | Decision |
|---|-------|----------|
| D73 | App identity | `app.toml` + `ORB_APP_*`; user-facing chrome never hardcodes Orbiteus; F15 is tenant overlay only ([40](./40-white-label.md)) |

## Added by ADR-0037 (methodology)

| # | Topic | Decision |
|---|-------|----------|
| D74 | Delivery | Greenfield: assemble substrate, stitch, write core. Do not transpile 1.x ([41](./41-build-methodology.md)) |

## Added by ADR-0038 (brand)

| # | Topic | Decision |
|---|-------|----------|
| D75 | Product | One Orbiteus. Public = Rust engine. Python 1.x = git tags only, not a second SKU ([ADR-0038](./adr/0038-one-orbiteus-rust-public.md)) |

## Added by ADR-0039 (core ship set)

| # | Topic | Decision |
|---|-------|----------|
| D76 | Core workplace | v2.0.0 ships 1.x core IA and modules (Dashboard, SYSTEM/AI/Settings/Technical, Base+locales+auth) as CalTraining pages ([43](./43-core-ship-set.md)) |

## Added by ADR-0040 (post-quantum)

| # | Topic | Decision |
|---|-------|----------|
| D77 | Public TLS | Hybrid KEM **`X25519MLKEM768`** first, classical fallback; TLS 1.3 at nginx ([45](./45-pqc.md)) |
| D78 | Outbound TLS | rustls ≥ 0.23.27, **aws-lc-rs** provider, prefer post-quantum; never rustls `ring` |
| D79 | Access JWT | Stays **HS256** (symmetric). No engine-issued RS256/ES256. OIDC consume-IdP as-is |
| D80 | Secrets at rest | Stay **AES-256-GCM**; no experimental KEM wrap |
| D81 | PQC libraries | No homemade Kyber, no liboqs in `crates/`; no PQ-only default group |

## Added by ADR-0042–0044 (own intelligence, staff agents)

| # | Topic | Decision |
|---|-------|----------|
| D82 | Staff agents | Every user may create **personal** agents; they run as the owner; tenant agents stay admin ([48](./48-own-intelligence-and-staff-agents.md), ADR-0042) |
| D83 | Intelligence asset | Objects + knowledge + redacted traces + evals; kernel does **not** train models (ADR-0043) |
| D84 | Model host | Same F9 credentials: cloud, private OpenAI-compatible, local Ollama; swap = new credential after evals |
| D85 | LLM egress | Per-credential `egress_class`; default no vendor training; `sensitive` stripped; `restricted_egress` blocks cloud (ADR-0044) |
| D86 | No canvas | Staff builder is identity+allowlist+trigger only ([47](./47-ai-surface.md)) |
| D87 | Cache | No object bodies in Redis/RAM. Roles 60 s + pub/sub; PAT 30 s + revoke. API `no-store`. Hashed SPA assets immutable; `index.html` `no-store`. TanStack 30 s + SSE. ([23](./23-realtime-cache-ratelimit.md) T51) |
