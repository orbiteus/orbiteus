# Orbiteus — documentation

> Specs in this folder are the source of truth for the shipped Rust kernel
> and Vite SPA.

Orbiteus 2.0 is an **AI-agents-first operational layer** and a development
engine one layer above web frameworks: it sits **beside** ERP / CRM / WMS,
unifies data and actions, and is the surface through which **people and
their assistants** work (MCP, REST, built-in agents, hand-built screens).
It is **not** an ERP, **not** a visual workflow canvas, **not** a web
framework, and **not** an ORM. See [47](./47-ai-surface.md).

**Frozen stack (ADR-0033–0040):** `orbiteusd` on **Axum + SeaORM + Tokio**;
`orbiteus-web` is a **hand-written Vite SPA** (React, React Router, Tailwind,
shadcn) — **not** Mantine, **not** Next.js, **not** generic ORM forms.
No Python. Queues = `orbiteusd worker`. Objects = model TOML → SeaORM +
generated REST/MCP; screens are hand-written feature pages. Shipped chrome
is **white-label** (`app.toml`), not Orbiteus after install.

This folder is the source of truth for the shipped 2.0 engine. Do not invent
stack or UX outside these files. Start at [pre-prompt.md](./pre-prompt.md).

## Start here

| If you are… | Read |
|-------------|------|
| An AI agent or developer implementing 2.0 | [pre-prompt.md](./pre-prompt.md), [41-build-methodology.md](./41-build-methodology.md), [44-implementation-tracker.md](./44-implementation-tracker.md), then [32-implementation-plan.md](./32-implementation-plan.md) |
| Product / sales / website | [01-positioning.md](./01-positioning.md) |
| Architect reviewing decisions | [02-architecture.md](./02-architecture.md) and [adr/](./adr/README.md) |

## Part A — Concept (why and what)

| # | Document | Topic |
|---|----------|--------|
| 00 | [00-glossary.md](./00-glossary.md) | Terms |
| 01 | [01-positioning.md](./01-positioning.md) | What we sell; what we are not |
| 02 | [02-architecture.md](./02-architecture.md) | C4 context, containers, kernel components |
| 03 | [03-stack-and-versions.md](./03-stack-and-versions.md) | Verified versions (Rust, npm) |
| 04 | [04-kernel-rust.md](./04-kernel-rust.md) | `orbiteusd` responsibilities, Rust-native bar |
| 05 | [05-worker-python.md](./05-worker-python.md) | Background work: `orbiteusd worker` |
| 06 | [06-frontend.md](./06-frontend.md) | Vite SPA, screens |
| 07 | [07-modules.md](./07-modules.md) | Module folders; no auto-UI |
| 08 | [08-communication.md](./08-communication.md) | Protocol map, sequences |
| 09 | [09-security.md](./09-security.md) | Principals, controls, threat model |
| 10 | [10-mcp-and-ai.md](./10-mcp-and-ai.md) | Tools = actions; where LLMs run |
| 11 | [11-deployment.md](./11-deployment.md) | Compose, nginx, worker profile |
| 12 | [12-optional-data-import.md](./12-optional-data-import.md) | Optional legacy tenant/user import |

## Part B — Implementation specification (how, exactly)

| # | Document | Topic |
|---|----------|--------|
| — | [pre-prompt.md](./pre-prompt.md) | **Read first** — hard rules for agents |
| 13 | [13-implementation-defaults.md](./13-implementation-defaults.md) | Every decided default (D1–D87) |
| 14 | [14-repository-layout.md](./14-repository-layout.md) | Crates, folders, naming |
| 15 | [15-coding-rules.md](./15-coding-rules.md) | Rust / TypeScript rules |
| 16 | [16-config-and-env.md](./16-config-and-env.md) | All environment variables |
| 17 | [17-data-model.md](./17-data-model.md) | Kernel DDL, object tables, type mapping |
| 18 | [18-module-format.md](./18-module-format.md) | `module.toml`, models, access, actions, mappings |
| 19 | [19-api-contract.md](./19-api-contract.md) | REST endpoints, query syntax, status codes |
| 20 | [20-auth-sessions.md](./20-auth-sessions.md) | Login, cookies, CSRF, refresh, TOTP, PAT |
| 21 | [21-rbac-engine.md](./21-rbac-engine.md) | Grants, rules, algorithm, role cache |
| 22 | [22-audit-outbox-idempotency.md](./22-audit-outbox-idempotency.md) | Audit ops, outbox drain, idempotency |
| 23 | [23-realtime-cache-ratelimit.md](./23-realtime-cache-ratelimit.md) | SSE, Redis keys, rate limits, **cache inventory + policy (T51)** |
| 24 | [24-actions-runtime.md](./24-actions-runtime.md) | Invoke pipeline, built-ins, confirmation, effects |
| 25 | [25-mcp-server.md](./25-mcp-server.md) | MCP tools, auth, OAuth 2.1 |
| 26 | [26-worker-protocol.md](./26-worker-protocol.md) | Outbox drain; no extra Python process |
| 27 | [27-connectors.md](./27-connectors.md) | Connector trait, `http_json`, sync |
| 28 | [28-frontend-conventions.md](./28-frontend-conventions.md) | SPA folders, code templates |
| 29 | [29-errors-observability.md](./29-errors-observability.md) | Error codes, logs, metrics |
| 30 | [30-testing.md](./30-testing.md) | Test layers, mandatory themes, CI jobs |
| 31 | [31-recipe-new-module.md](./31-recipe-new-module.md) | How to add a module (not shipped) |
| 32 | [32-implementation-plan.md](./32-implementation-plan.md) | Task cards T00–T40 |
| 33 | [33-definition-of-done.md](./33-definition-of-done.md) | v2.0.0 checklist |
| 34 | [34-scope-and-backlog.md](./34-scope-and-backlog.md) | What is in 2.0.0 vs out of product scope |
| 35 | [35-knowledge-layer.md](./35-knowledge-layer.md) | Documents, chunking, embeddings, semantic search |
| 36 | [36-operations-runbook.md](./36-operations-runbook.md) | Tenants, backup/restore, key rotation, modules, upgrades |
| 37 | [37-parity-map.md](./37-parity-map.md) | Capability map (engine vs prior behaviour catalogue) |
| 38 | [38-parity-features.md](./38-parity-features.md) | Migrations from models, expand, aggregates, sequences, seeds, schedules, webhooks, attachments, modules per tenant |
| 39 | [39-parity-features-product.md](./39-parity-features-product.md) | BYOK, agents and chat, portal, password reset, mail, branding, ⌘K, scaffolding, admin pages |
| 40 | [40-white-label.md](./40-white-label.md) | Instance identity (`app.toml`); tenant overlay; no hardcoded Orbiteus chrome |
| 41 | [41-build-methodology.md](./41-build-methodology.md) | Greenfield: assemble substrate, stitch, write core |
| 42 | [42-licenses.md](./42-licenses.md) | Substrate licenses; what we may sell; Redis pin |
| 43 | [43-core-ship-set.md](./43-core-ship-set.md) | Core modules and screens required at GA |
| 44 | [44-implementation-tracker.md](./44-implementation-tracker.md) | Atomic done/not-done board for 100% of 2.0.0 |
| 45 | [45-pqc.md](./45-pqc.md) | Post-quantum TLS: hybrid ML-KEM (`X25519MLKEM768`) |
| 46 | [46-to-be-solved.md](./46-to-be-solved.md) | Known defects (none open) |
| 47 | [47-ai-surface.md](./47-ai-surface.md) | Agents-first SSOT: MCP, built-in loop, no canvas, T41 |
| 48 | [48-own-intelligence-and-staff-agents.md](./48-own-intelligence-and-staff-agents.md) | Own intelligence + every employee builds agents; T42–T49 |
| 49 | [49-intelligence-implementation.md](./49-intelligence-implementation.md) | Stitch: API, RBAC, SPA views, PR order |

**Decisions:** [adr/](./adr/README.md) (0025–0044). **Diagram sources:** [assets/](./assets/README.md). Licenses: [42](./42-licenses.md). Core ship set: [43](./43-core-ship-set.md). PQC: [45](./45-pqc.md). Own intelligence: [48](./48-own-intelligence-and-staff-agents.md).

**Precedence when documents disagree:** ADRs > Part B (13–48) > Part A (00–12). Tracker ticks do not override specs.

## One-line architecture

```
Assistants (MCP) + built-in agents + Humans (Vite SPA)
        │
        ▼
   orbiteusd      (Rust)   ── PostgreSQL 16 + Redis 7
   orbiteus-web   (Vite + React + shadcn)

   orbiteusd ── connectors ──▶ ERP / WMS / CRM  (systems of record)
```

## Marketing vs engineering (must stay aligned)

| Public phrase | Engineering meaning |
|---------------|---------------------|
| One product, written in Rust | Public Orbiteus **is** this engine (ADR-0038). |
| Hand-written SPA | `orbiteus-web` — Vite + shadcn. No Mantine, no Next.js, no ORM forms. |
| White-label | Shipped UI/mail/MCP title is **your** `app.toml` name, not Orbiteus (ADR-0036). |
| Greenfield | Assemble substrate + stitch + write core (ADR-0037). |
| Single source of truth | Operational + AI SSOT — **not** a replacement of the financial ledger. |

Root `README.md` hero tagline is **locked** (`AGENTS.md`). Website copy may
follow 2.0 positioning before the hero is updated (product-owner approval).
