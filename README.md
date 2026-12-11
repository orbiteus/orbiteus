<!-- LOCKED: README hero tagline — do not edit the following bold line without product-owner approval -->
**Orbiteus - Rust + React — Full-Stack AI-Native Development Engine. Build custom ERP, CRM & Business Tools, Single source of truth or machine attention platform - in days not months. Start with 80% of the job done.**

![license](https://img.shields.io/badge/license-MIT-green)
![backend](https://img.shields.io/badge/backend-100%25%20Rust-dea584)
![ui](https://img.shields.io/badge/UI-React-61dafb)
![db](https://img.shields.io/badge/db-PostgreSQL%2016-336791)

## What it is

Orbiteus is the engine for **AI-native business systems**: custom ERP and CRM, a **single source of truth** for the firm, or a **machine attention** platform — shipped in **days, not months**. The backend is **100% Rust**, the fastest language class in the market (in published tests on the order of **24× Python**), so the engine is built to **process billions of records** and to sit among the **most performant and most secure** stacks you can put under a company. **You do not need to know Rust.** Light teams add **business logic**; login, permissions, audit, and the AI workplace are already there. AI is how people run what you build — agents on every module, same rules as staff. You start with **80% of the job done**.

> **AI agents** building on this repo: read [`docs/pre-prompt.md`](docs/pre-prompt.md) first.

## What you can build

**Any operator** — from a single team to a group — can put Orbiteus at the centre and grow modules instead of buying another silo. You are not limited to a vertical catalogue.

### 1. AI-native ERP, CRM, and business applications

Ship the systems the company actually runs — CRM, operations, HR, portals, internal tools — **with AI built in from day one**. You encode the process in modules; Orbiteus gives you the guardrails. For every module you add, you can stand up **agents** that work that domain: search, update, escalate, and report, all audited. Humans still own the screens; AI owns the throughput.

### 2. Single source of truth

Put Orbiteus in the **middle of the firm**. Connect the domain systems you already have. Move the board and the floor **out of living inside those tools** and onto **agents and the AI chat window** for their area. You keep **one control plane**: live, serious reporting on the business, and the ability to **push changes into the other systems** through Orbiteus + AI — not another spreadsheet of “who changed what.”

### 3. Machine Attention Engine

Most companies run on **human attention**: nothing moves until someone pulls a report and decides. **Machine attention** is the other way around. You place Orbiteus at the centre of the stack, define **attention areas**, and let the engine **watch continuously** — positive and negative patterns, exceptions, drift. Leadership and operations get **actionable data while the business is still moving**, not after the monthly pack.

## How to use it

**Tell your AI agent to build the app on Orbiteus** — that is the workflow.

You describe who uses it, what you sell, what you track, and what “done” looks like. The agent implements modules, migrations, APIs, tests, and screens **inside** this codebase and its contracts. You are not inventing cookies, RBAC, or audit from scratch.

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
