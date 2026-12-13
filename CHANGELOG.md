# Changelog

## Unreleased

## 2.0.1 — 2026-12-14

Cap Cargo `target/` so debug artefacts cannot fill a laptop disk. Slim
dev/test debuginfo (`.cargo/config.toml`). Default
`ORB_BUILD_CACHE_MAX_GB=3` (`0` disables); `ORB_BUILD_CACHE_AUTO` and
compose interpolation. `orbiteusd check`/`serve`/`migrate`/`worker` prune
when over the cap. Does not touch Postgres or uploads.

## 2.0.0 — 2026-12-10

General availability of the 2.0 line. Rust kernel + Vite SPA.
Cookie sessions, RBAC, MCP, staff agents, knowledge (vector with an
OpenAI-compatible provider or full-text fallback), portal, PQC hybrid TLS
at nginx. Cache policy T51. Nginx re-resolves `orbiteusd` via Docker DNS
so kernel recreate does not 502 on stale keepalive.

## 2.0.0-rc.1 — 2026-12-10

Release candidate of the 2.0 line. Not GA.

T51 cache: API/MCP/OAuth `Cache-Control: no-store`; public branding
`max-age=60`; SPA hashed assets immutable; `index.html` `no-store`; SSE
query keys cover workplace agents/runs/evals; status `cache` tile is
Redis PING. Dead admin Agents page removed; nginx reload after kernel
recreate is in the runbook.

Removed the `inbound` recipe module from the product tree (no
`modules/inbound`, no `/inbound` screen). Recipe 31 remains documentation
for teams adding their own modules.

Workplace SPA keeps one SSE connection (`object:*`, `agent-run:*`) and
refetches lists when another session writes — no full page reload. Kernel
restart reconnects and refetches.

Swagger UI at `/api/v2/docs` and ReDoc at `/api/v2/redoc`. Spec remains
`/api/v2/openapi.json`. Kernel paths come
from `#[utoipa::path]` + `utoipa-axum` `routes!()` (not a hand-written JSON
map); object/action paths still expand from the module registry.

Staff agents and own intelligence (T42–T49): personal/team visibility,
My agents SPA, eval suites, credential egress (`restricted_egress` on
`knowledge.document`), redacted JSONL export. Connect UX vs My agents.
MCP tool payloads use cloud egress. Rejected confirms seed eval
`must_not_call`. Worker replays eval suites. My runs + mark-as-eval.
No visual workflow canvas.

## 2.0.0-alpha.1 — 2026-12-08

Pre-release of the 2.0 line (`2.0.0-alpha.1`, SemVer prerelease after
`2.0.0-alpha`). Not GA.

Kernel LLM loop (T41 / F10): BYOK, MCP-shaped tools, `actor = ai`, cron
`run_as_user_id`, `needs_llm`, Agent Console (SSE, conversations,
`orbiteus-chart` / Recharts). Workplace CRUD and compose host autodetect
from the same working tree.

GitLab tag expected: `v2.0.0-alpha.1`.

## 2.0.0-alpha — 2026-12-07

First greenfield 2.0 kernel (`orbiteusd` Axum + Tokio + SeaORM/sqlx) and
Vite SPA (`orbiteus-web`). Cookie sessions, RBAC, generic objects,
actions/outbox, MCP Streamable HTTP, OAuth 2.1 PKCE, OIDC JIT, knowledge
layer, inbound reference module, Docker compose (nginx + kernel + worker +
web + Postgres + Redis). No Python runtime in the default stack.

GitLab tag `v2.0.0-alpha`.
