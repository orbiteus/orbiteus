# 37 — Parity map: 1.x → 2.0

Every 1.x capability and where 2.0 implements it ([ADR-0031](./adr/0031-full-parity-with-1x.md)).
Source of the 1.x side: `backend/orbiteus_core/`, `backend/modules/`,
`docs/34-inventory-and-status.md`.

Legend: **same** = same behaviour, new implementation · **changed** = same
outcome, different mechanism (reason given) · **added in 38** = specified in
[38-parity-features.md](./38-parity-features.md) (engine, data) and
[39-parity-features-product.md](./39-parity-features-product.md) (AI, portal, admin, UI).

## What the engine builds automatically from a model

| 1.x (Python) | 2.0 (Rust kernel) | Status |
|--------------|-------------------|--------|
| `mapping.py` Table + `metadata.create_all` creates tables | `model/<object>.toml` → `orbiteusd make-migration` writes the SQL | added in 38 (F1) |
| `domain.py` dataclass + `schemas.py` Pydantic Read/Write | Same TOML; kernel validates types, required, enum, max_length | same |
| `auto_router.py`: 5 CRUD endpoints per model | `/api/v2/objects/{module}/{object}[/{id}]` — [19](./19-api-contract.md) | same |
| Query operators `__contains`, `__gte`, `__in`, … | Same operators + `__startswith`, `__isnull`, `q=` | same |
| `?expand=` → `<field>__name` | `?expand=` → `<field>__title` | added in 38 (F2) |
| Soft delete (`active=false`) | Same | same |
| FastAPI OpenAPI from Pydantic | OpenAPI 3.1 built at boot from TOML | same |
| `BaseRepository`: tenant filter, RBAC, audit, attribution | Kernel store + RBAC engine — [21](./21-rbac-engine.md), [22](./22-audit-outbox-idempotency.md) | same |
| YAML `access.yaml` → DB + Redis cache | `access.toml` → compiled `PolicySet` in memory | changed (no DB copy needed; grants are code) |
| Realtime publish on record events | Same, post-commit, coalesced for bulk — [23](./23-realtime-cache-ratelimit.md) | same |
| Outbox dispatch on record events (webhooks) | Outbox kind `webhook.deliver` | added in 38 (F7) |
| Embedding dispatcher (`embed_models` in `ai.py`) | `embed_fields` in model TOML → record chunks | added in 38 (F17) |
| AI read tools `read_<model>` per accessible model | MCP/agent tools `orbiteus__search_objects` / `get_object` / `aggregate_objects` | same (generic tools; per-object exposure via `ai_visible`, F16) |
| `ai.py accessible_models` | `ai_visible` in model TOML | added in 38 (F16) |
| `_seed_auto_actions`: `<model>.list` / `<model>.create` in ⌘K | ⌘K lists routes + actions; scaffolded screens replace generic list/create | changed (ADR-0028) |
| `ui-config`, JSON views, menus, catch-all `[module]/[model]` UI | Hand-written screens + `pnpm scaffold` generator | changed (ADR-0028) |
| Module `bootstrap.py` `on_install` seeds | `seed/<object>.toml`, insert-only per tenant | added in 38 (F5) |
| Module `i18n/*.json` catalogs | SPA i18next bundles; object labels in TOML | changed (no runtime UI from modules) |

## Data and engine features

| 1.x | 2.0 | Status |
|-----|-----|--------|
| Aggregate endpoint (`count/sum/avg/min/max`, group_by) | `…/aggregate` + MCP tool, date buckets | added in 38 (F3) |
| Sequences (`base_sequence`, STUB in 1.x) | `sequence` field option | added in 38 (F4) |
| Attachments on any record + Technical page | `kernel_attachments` + `/admin/attachments` | added in 38 (F8) |
| Scheduled jobs (`base_cron`, Celery Beat) | `[[schedule]]` in `actions.toml` + `/admin/schedules` | added in 38 (F6) |
| Webhooks (`base_webhooks`, per-model + per-field filters, HMAC, test) | `kernel_webhooks` + `/admin/webhooks` | added in 38 (F7) |
| Module catalog toggles at runtime | Per-tenant module enablement | added in 38 (F13) |
| Companies, partners (`modules/base`) | Core module `base`: `base.company`, `base.partner` | added in 38 (F21) |
| Demo dataset (`SEED_DEMO_DATA`) | `orbiteusd seed --demo` | added in 38 (F5) |
| Alembic + advisory lock | SQL runner + advisory lock — [17](./17-data-model.md) | same |
| Celery worker + Beat | Kernel outbox drain + scheduler (Rust) | changed (ADR-0026) |

## Security

| 1.x | 2.0 | Status |
|-----|-----|--------|
| JWT 15 min / 7 days, rotation, `jti` revocation | Same TTLs; opaque refresh with reuse detection | same (stronger) |
| Public TLS (classical ECDHE) | Hybrid TLS 1.3 `X25519MLKEM768` at nginx + rustls aws-lc-rs | **added** (45, ADR-0040) |
| httpOnly cookie session (ADR-0017) | Same | same |
| TOTP + recovery codes | Same | same |
| Password reset by email | `/auth/password/forgot` + `/reset` | added in 39 (F12) |
| Rate limits IP / tenant / user | Same + login + MCP buckets | same |
| Share links + portal (portal-ui) | Share links + portal routes in the SPA | added in 39 (F11) |
| Audit actors `user / ai / portal / system` | Same four actors | same |
| — (not in 1.x) | OIDC SSO, PAT, OAuth 2.1 for MCP, ETag | 2.0 addition |

## AI

| 1.x | 2.0 | Status |
|-----|-----|--------|
| BYOK credentials per tenant (Anthropic, OpenAI, Ollama, Gemini) | `kernel_ai_credentials` + `/admin/ai` | added in 39 (F9) |
| `/api/ai/chat` with tool calling + streaming | Chat = agent runs, streamed over SSE | added in 39 (F10) |
| Agent definitions, runs, delegation, scheduled runs (ADR-0018/0019) | `kernel_agents`, `kernel_agent_runs`, LLM loop in `orbiteusd` | added in 39 (F10) |
| AI chat panel, AI dashboard (charts) | SPA `/assistant` page; chart blocks rendered with Recharts | added in 39 (F10) |
| Action registry + fuzzy command palette | `actions.toml` + ⌘K (cmdk) with action dialogs from `input_schema` | added in 39 (F18) |
| pgvector `base_embeddings` | `kernel_doc_chunks` (documents + records) | same |
| — | MCP server, knowledge layer | 2.0 addition |

## Operations and UI

| 1.x | 2.0 | Status |
|-----|-----|--------|
| Mail settings page (SMTP, test connection, send test) | `/admin/mail` | added in 39 (F14) |
| Branding (app name, logo) | Instance `app.toml` (ADR-0036) + tenant overlay `/admin/branding` + public `GET /api/v2/branding` | changed (40) |
| System status page with component versions | `/admin/system` + `components` in status | added in 39 (F15) |
| Audit log page (realtime) | `/admin/audit` + SSE | same |
| Technical pages: models, rules, attachments, webhooks | `/admin/objects`, `/admin/roles`, `/admin/attachments`, `/admin/webhooks` | added in 39 (F20) |
| Backups + restore drill scripts | Runbook — [36](./36-operations-runbook.md) | same |
| Health, metrics, JSON logs | Same — [29](./29-errors-observability.md) | same |
| Welcome page | Public `/welcome` route in the SPA | same |

## Not in 1.x, not added

Activities/chatter, workflow engine, computed fields, onchange, CSV
import/export, PDF reports, currency conversion, field-level RBAC — all
MISSING in 1.x and out of 2.0.0.
