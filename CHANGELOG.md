# Changelog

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
CalTraining SPA (`orbiteus-web`). Cookie sessions, RBAC, generic objects,
actions/outbox, MCP Streamable HTTP, OAuth 2.1 PKCE, OIDC JIT, knowledge
layer, inbound reference module, Docker compose (nginx + kernel + worker +
web + Postgres + Redis). No Python runtime in the default stack.

GitLab tag `v2.0.0-alpha`.
