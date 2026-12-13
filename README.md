<div align="center">
  <img src="docs/assets/symbol-readme.svg" alt="Orbiteus" width="160" />

  <h1>
    Orbiteus<br /><br />
    Rust + React Full-Stack AI-Native Development Engine. Start with 80% of the job done.
  </h1>

  ---

  <!-- LOCKED: README hero tagline — do not edit the following bold line without product-owner approval -->
  **This is the fastest and most secure development engine on the market. Build custom ERP, CRM & Business Tools, Single source of truth or machine attention platform - in days not months. Start with 80% of the job done.**

  ![version](https://img.shields.io/badge/version-v2.0.0-4c6ef5)
  ![license](https://img.shields.io/badge/license-MIT-40c057)
  ![PRs](https://img.shields.io/badge/PRs-welcome-be4bdb)
  ![backend](https://img.shields.io/badge/backend-100%25%20Rust-ffa94d)
  ![frontend](https://img.shields.io/badge/frontend-React%20%2B%20Vite-22b8cf)
  ![db](https://img.shields.io/badge/db-PostgreSQL%2016%20%2B%20pgvector-339af0)
  ![redis](https://img.shields.io/badge/cache-Redis-ff6b6b)
  ![crm](https://img.shields.io/badge/CRM-ready-f06595)
  ![erp](https://img.shields.io/badge/ERP-ready-845ef7)
  ![ssot](https://img.shields.io/badge/single%20source%20of%20truth-20c997)
  ![attention](https://img.shields.io/badge/machine%20attention-fcc419)
</div>

**Contents:** [What it is](#what-it-is) · [Why](#why) · [What you can build](#what-you-can-build) · [How to use it](#how-to-use-it) · [Screenshots](#screenshots) · [Engine matrix](#engine-matrix) · [Capabilities](#capabilities-proof-not-philosophy) · [Architecture](#architecture-at-a-glance) · [What ships](#what-ships-in-the-box-summary) · [Run](#run-docker) · [Tests](#tests) · [Docs](#docs) · [For engineers](#for-engineers-stack--modules) · [Documentation map](#documentation-map) · [Contributing](#contributing) · [Versioning](#versioning) · [License](#license)

<br /><br />

<p align="center">
  <a href="https://orbiteus.com">
    <img src="docs/assets/cta-start-building-now.svg" alt="START BUILDING NOW" width="560" />
  </a>
</p>

## What it is

- <b><font color="#2563eb">A framework for building high-performance, secure applications</font></b>
- <b><font color="#2563eb">An engine for a single source of truth — one database that unifies data that was never integrated</font></b>
- <b><font color="#2563eb">An AI Machine Attention platform that moves company management and operations from people onto the system</font></b>

Orbiteus is the engine for **AI-native business systems**: custom ERP and CRM, a **single source of truth** for the firm, or a **machine attention** platform — shipped in **days, not months**. The backend is **100% Rust**, the fastest language class in the market (in published tests on the order of **24× Python**), so the engine is built to **process billions of records** and to sit among the **most performant and most secure** stacks you can put under a company. **You do not need to know Rust.** Light teams add **business logic**; login, permissions, audit, and the AI workplace are already there. AI is how people run what you build — agents on every module, same rules as staff. You start with **80% of the job done**.

> **AI agents** building on this repo: read [`docs/pre-prompt.md`](docs/pre-prompt.md) first.

## Why

- <b><font color="#6200ff">Safest &amp; fastest stack in the world</font></b>
- <b><font color="#6200ff">No need to know Rust to build apps with it</font></b>
- <b><font color="#6200ff">Most complete Rust stack in the world. Build apps in days, not months.</font></b>

Coding agents made writing code cheap. Software should be built with **state-of-the-art** technology.

**Rust** is the fastest and most secure language for this job. With AI on the team you can ship small tools and the largest systems — including the ones the largest firms run.

**React** is the most flexible frontend. The same stack covers the smallest screens and the most powerful workplaces.

## What you can build

**Any operator** — from a single team to a group — can put Orbiteus at the centre and grow modules instead of buying another silo. You are not limited to a vertical catalogue.

### 1. AI-Native ERP, CRM, And Business Applications

Ship the systems the company actually runs — CRM, operations, HR, portals, internal tools — **with AI built in from day one**. You encode the process in modules; Orbiteus gives you the guardrails. For every module you add, you can stand up **agents** that work that domain: search, update, escalate, and report, all audited. Humans still own the screens; AI owns the throughput.

<p align="center">
  <img src="docs/assets/fig-erp-crm.svg" alt="Modules you build sit on Orbiteus Engine; people keep the screens, agents run search, update, and escalate under the same rules." width="920" />
</p>

### 2. Single Source Of Truth (SSOT)

Put Orbiteus in the **middle of the firm**. Connect the domain systems you already have. Move the board and the floor **out of living inside those tools** and onto **agents and the AI chat window** for their area. You keep **one control plane**: live, serious reporting on the business, and the ability to **push changes into the other systems** through Orbiteus + AI — not another spreadsheet of “who changed what.”

<p align="center">
  <img src="docs/assets/fig-ssot-violet.svg" alt="Company systems connect through APIs into Orbiteus Engine; assistants reach the same source of truth over MCP, API, and OAuth." width="920" />
</p>

### 3. Machine Attention Engine

Most companies run on **human attention**: nothing moves until someone pulls a report and decides. **Machine attention** is the other way around. You place Orbiteus at the centre of the stack, define **attention areas**, and let the engine **watch continuously** — positive and negative patterns, exceptions, drift. Leadership and operations get **actionable data while the business is still moving**, not after the monthly pack.

<p align="center">
  <img src="docs/assets/fig-attention.svg" alt="Human attention waits on reports; Orbiteus Engine watches attention areas and surfaces live signals to leadership and operations." width="920" />
</p>

## How to use it

**Tell your AI agent to build the app on Orbiteus** — that is the workflow.

You describe who uses it, what you sell, what you track, and what “done” looks like. The agent implements modules, migrations, APIs, tests, and screens **inside** this codebase and its contracts. You are not inventing cookies, RBAC, or audit from scratch.

## Screenshots

<p align="center">
  <img src="docs/assets/readme-screenshots/system-status.png" alt="System status" />
</p>

<p align="center"><strong>System status</strong></p>

---

## Engine matrix

What ships in the repo, in four layers. Icons: [`docs/assets/emx/`](docs/assets/emx/).

### Backend

| ![PostgreSQL](docs/assets/emx/backend-postgres.svg) | ![HTTP API](docs/assets/emx/backend-fastapi.svg) | ![Redis & workers](docs/assets/emx/backend-redis-jobs.svg) |
|:---:|:---:|:---:|
| **PostgreSQL + pgvector**<br/>Tenant-scoped data, embeddings, migrations from your models. | **100% Rust HTTP**<br/>REST + OpenAPI, structured logs, cookies, the same process for API and background work. | **Redis + workers**<br/>Cache, rate limits, outbox, scheduled jobs, signed webhooks, live updates. |

### Workplace (React)

| ![Admin shell](docs/assets/emx/frontend-shell.svg) | ![Views](docs/assets/emx/frontend-views.svg) | ![Command palette](docs/assets/emx/frontend-command.svg) |
|:---:|:---:|:---:|
| **React + Vite**<br/>Internal workplace, cookie session, white-label chrome. | **Hand-built screens**<br/>List, form, and domain pages you (or your agent) write — not generic field-loop forms. | **Command palette**<br/>`⌘K` wired to engine actions. |

### Portal

| ![External users](docs/assets/emx/portal-external.svg) | ![Share links](docs/assets/emx/portal-share.svg) | ![API path](docs/assets/emx/portal-api.svg) |
|:---:|:---:|:---:|
| **Partner-facing access**<br/>Same app, portal scope for external users. | **Share links**<br/>Scoped access for customers or vendors. | **Same-origin API**<br/>Browser talks to `/api` on the same host — no CORS theatre. |

### Built-in AI layer

| ![BYOK](docs/assets/emx/ai-byok.svg) | ![Tools](docs/assets/emx/ai-tools.svg) | ![Streaming](docs/assets/emx/ai-stream.svg) |
|:---:|:---:|:---:|
| **Bring your own keys**<br/>Your provider, encrypted credentials, model + budget in admin. | **Tools under the same rules**<br/>Agents call actions with the same permissions and audit as people. | **Chat + retrieval**<br/>Streaming assistant, knowledge, embeddings when you attach a provider. |

---

## Capabilities (proof, not philosophy)

| | |
|---|---|
| **Modules as the unit of work** | One folder: models, access, actions, screens. Register it; APIs and audit come with it. |
| **AI on every module** | Staff agents and chat use the same rules as humans. |
| **Multi-tenant by default** | Data does not leak across companies. |
| **Permissions that stick** | Who can see, who can change, who can invoke an action — including AI. |
| **Audit** | Creates, updates, auth, AI calls — with secrets stripped. |
| **Events and webhooks** | Reliable outbound delivery when something changes. |
| **Realtime** | Live lists and notifications without a second product. |
| **Infra in one command** | Docker Compose: database, cache, engine, workplace, nginx. |
| **CI gate** | Docs, Rust tests, web tests, live browser against compose. |

---

## Architecture at a glance

```
+----------------------------+
|  React workplace (Vite)    |
|  staff + portal scope      |
+-------------+--------------+
              |  /api  /mcp  /health
              v
+----------------------------------------------+
|  nginx (public HTTPS, hybrid PQC TLS)        |
+----------------------+-----------------------+
                       |
                       v
+----------------------------------------------+
|  orbiteusd  (100% Rust)                      |
|  objects, auth, permissions, audit,          |
|  actions, agents, knowledge, outbox          |
+----------+------------------+----------------+
           |                  |
+----------v---------+  +-----v------+
|  PostgreSQL 16     |  |  Redis     |
|  + pgvector        |  |  cache,    |
|                    |  |  pub/sub   |
+--------------------+  +------------+
```

---

## What ships in the box (summary)

Release notes: [`CHANGELOG.md`](CHANGELOG.md). In one breath:

- **Identity** — cookie sessions, optional SSO, personal access tokens, portal share links.
- **Data & rules** — your models, tenant isolation, permissions, audit.
- **AI** — BYOK providers, staff agents, chat, knowledge / embeddings.
- **Ops** — structured logs, health, backups in the runbook, hybrid TLS at nginx.
- **Quality gate** — automated tests and live browser checks on compose.

## Run (Docker)

```bash
cp .env.example .env
# Replace JWT / secrets / Redis password before any network other than localhost.
./scripts/compose-host-env.sh
docker compose --env-file .env.host up --build -d
```

Open **http://127.0.0.1:18080** (HTTPS **18443**). Log in with
`ORB_BOOTSTRAP_EMAIL` / `ORB_BOOTSTRAP_PASSWORD` from `.env`.

Nginx is the public listener. The kernel binds **8080 only inside Compose**.
Postgres **55432** and Redis **56379** are loopback-only. LAN bind:
`ORB_HTTP_BIND=0.0.0.0`.

`compose-host-env.sh` sizes memory from Docker Engine (80%) and leaves CPU
uncapped so request traffic is not CFS-throttled.

```bash
docker compose --env-file .env.host ps
docker compose --env-file .env.host logs -f nginx orbiteusd
```

## Tests

```bash
docker compose -f docker-compose.test.yml up -d
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
pnpm --dir orbiteus-web test
```

SPA (`orbiteus-web`): Vite **5173** proxies `/api`, `/mcp`, `/health`, `/oauth`,
and `/.well-known` to `orbiteusd` on **8080**.

`pnpm --dir orbiteus-web gen:api` regenerates `src/shared/api/schema.ts` from
`orbiteus-web/openapi.json`. CI fails if that file drifts.

## Docs

| Start | File |
|-------|------|
| Agents / new contributors | [`docs/pre-prompt.md`](docs/pre-prompt.md) |
| Map | [`docs/README.md`](docs/README.md) |
| Env | [`docs/16-config-and-env.md`](docs/16-config-and-env.md) |
| Operations | [`docs/36-operations-runbook.md`](docs/36-operations-runbook.md) |
| Core workplace | [`docs/43-core-ship-set.md`](docs/43-core-ship-set.md) |

## For engineers (stack & modules)

Binding list: [`docs/pre-prompt.md`](docs/pre-prompt.md). In short: **Rust** (Axum, SeaORM, Tokio), **Vite + React** SPA, **PostgreSQL 16 + pgvector**, **Redis**, **nginx** (hybrid PQC). One binary (`orbiteusd`) for HTTP, MCP, and workers. **No Python runtime.** Screens are **hand-written** feature pages — not generic field-loop forms.

### Module layout

Convention: [`docs/18-module-format.md`](docs/18-module-format.md). Skeleton:

```
modules/<name>/
  module.toml
  model/*.toml
  security/access.toml
  actions.toml
  migrations/
  seed/
  docs/spec.md
```

Workplace screens for that domain live in `orbiteus-web/` (explicit routes). Register the module in the engine; you get REST + OpenAPI, MCP tools, audit, permissions, and jobs against the declared objects. You still write the screens.

### Tests

See **Tests** above and [`docs/30-testing.md`](docs/30-testing.md).

## Documentation map

Numbered specs: [`docs/README.md`](docs/README.md). Decision records: [`docs/adr/`](docs/adr/).

| If you need… | Open |
|--------------|------|
| What we are / are not | [`docs/01-positioning.md`](docs/01-positioning.md) |
| Architecture | [`docs/02-architecture.md`](docs/02-architecture.md) |
| Stack versions | [`docs/03-stack-and-versions.md`](docs/03-stack-and-versions.md) |
| Module format | [`docs/18-module-format.md`](docs/18-module-format.md) |
| API | [`docs/19-api-contract.md`](docs/19-api-contract.md) |
| Auth / sessions | [`docs/20-auth-sessions.md`](docs/20-auth-sessions.md) |
| Permissions | [`docs/21-rbac-engine.md`](docs/21-rbac-engine.md) |
| AI / MCP | [`docs/10-mcp-and-ai.md`](docs/10-mcp-and-ai.md), [`docs/47-ai-surface.md`](docs/47-ai-surface.md) |
| Testing | [`docs/30-testing.md`](docs/30-testing.md) |
| Operations | [`docs/36-operations-runbook.md`](docs/36-operations-runbook.md) |
| Core workplace | [`docs/43-core-ship-set.md`](docs/43-core-ship-set.md) |
| Licenses | [`docs/42-licenses.md`](docs/42-licenses.md) |

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`AGENTS.md`](AGENTS.md). One change ≈ one merge request. Tests and matching `docs/` in the same change.

## Versioning

Semantic versioning. Current line: **v2.0.0**. History: [`CHANGELOG.md`](CHANGELOG.md). Tags on `main`.

## License

MIT. See [`LICENSE`](LICENSE). Third-party notices: [`docs/42-licenses.md`](docs/42-licenses.md).
