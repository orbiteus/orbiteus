# 42 — Licenses (2.0 substrate)

**Not legal advice.** This is the engineering policy for what 2.0 may
depend on, and what that means for **selling Orbiteus** (engine or
white-label apps). Counsel reviews before a paid SKU.

## Policy (binding)

Runtime and test dependencies: **MIT, Apache-2.0, BSD, ISC, Zlib,
Unicode-3.0, PostgreSQL License**. **MPL-2.0** only file-level (do not
mix MPL code into our files). **No GPL, AGPL, LGPL, SSPL as a library
we link.** Enforce with `cargo deny` and the Node license script
([03](./03-stack-and-versions.md), [33](./33-definition-of-done.md)).

Until there is a lockfile, this chapter covers **direct** crates/npm
from 03. Transitive crates are unknown until `cargo deny` / `pnpm` audit
on T00.

## What we own vs what we license

| Thing | Who owns it | What we may do |
|-------|-------------|----------------|
| Orbiteus **core** (TOML engine, RBAC, actions, MCP wiring, our screens) | Us | License to customers as we choose (OSS or paid), including white-label ([40](./40-white-label.md)). |
| Substrate (Axum, SeaORM, React, Vite, shadcn copies, …) | Upstream authors | Use, modify, distribute **under their licenses**. We do **not** own React/SeaORM. Commercial closed-source Orbiteus is allowed by these permissive licenses if we keep notices. |
| CalTraining **app** (`ladiesgym-app-caltraining`) | That product’s copyright | **Not** a dependency. We copy **architecture**, not their TSX/domain. |
| PostgreSQL, nginx | Upstream | Run beside us (compose). We do not rebrand them as Orbiteus. |
| Redis image `redis:7` | See below | Use as **our** cache/pubsub in the customer’s deploy. We do not sell “Redis hosting.” |

Trademarks (React, PostgreSQL, Vite, …) are **not** granted by the
software license. Product chrome uses instance identity, not those marks
as our brand.

## Direct kernel crates (declared in 03)

Typical SPDX from crates.io (dual MIT/Apache-2.0 is the Rust default):

| Crate | License (declared) |
|-------|-------------------|
| `tokio`, `axum`, `axum-extra`, `tower`, `tower-http` | MIT |
| `sea-orm`, `sea-orm-migration`, `sqlx` | MIT OR Apache-2.0 |
| `redis` (client) | MIT |
| `serde`, `toml`, `uuid`, `time`, `thiserror`, `anyhow` | MIT OR Apache-2.0 / MIT |
| `tracing`, `jsonwebtoken`, `argon2`, `bcrypt`, `totp-rs` | MIT / Apache-2.0 |
| `aes-gcm`, `sha2`, `hmac`, `rand`, `base64`, `secrecy` | MIT OR Apache-2.0 |
| `jsonschema` | MIT |
| `schemars`, `utoipa`, `utoipa-axum` | MIT / Apache-2.0 |
| `rmcp` | Apache-2.0 (MCP SDK; keep NOTICE/Apache terms) |
| `reqwest`, `async-trait`, `dashmap`, `lettre` | MIT OR Apache-2.0 / MIT |
| `rustls` | Apache-2.0 OR ISC OR MIT |
| `aws-lc-rs` (rustls provider; **required for ML-KEM**) | Apache-2.0 AND ISC (keep notices; C compile in the image) |
| `prometheus` | Apache-2.0 |
| `opentelemetry*` | Apache-2.0 |
| `clap`, `dotenvy`, `futures` | MIT OR Apache-2.0 |
| `pgvector` (Rust) | MIT OR Apache-2.0 |
| `pdf-extract` | MIT (pure Rust; not Poppler/GPL) |
| `html2text` | MIT |
| `openidconnect` | MIT |
| `croner` | MIT |

## Direct web packages (declared in 03)

| Package | License (declared) |
|---------|-------------------|
| `vite`, `@vitejs/plugin-react`, `react`, `react-dom` | MIT |
| `react-router`, `tailwindcss`, `lucide-react` | MIT / ISC |
| shadcn CLI + generated `components/ui` | MIT (copied into our tree; keep file headers) |
| Radix primitives (via shadcn) | MIT |
| TanStack Query / Table / Virtual | MIT |
| `@dnd-kit/*`, `cmdk`, `recharts` | MIT |
| `react-hook-form`, `zod`, `openapi-fetch`, `openapi-typescript` | MIT |
| `i18next`, `react-i18next`, `sonner` | MIT |
| `typescript`, `vitest`, `eslint*` | Apache-2.0 / MIT |
| `@playwright/test` | Apache-2.0 (dev) |
| `pnpm` | MIT (dev tooling) |

## Data-plane images

| Image | License | Selling Orbiteus |
|-------|---------|------------------|
| PostgreSQL 16 | PostgreSQL License (permissive) | OK to ship in compose. |
| `pgvector/pgvector` | PostgreSQL License | Same. |
| nginx | BSD-2-Clause | OK. |
| distroless / Debian | Mix; ship third-party notices in the image | Do not strip copyright files. |
| **`redis:7-alpine`** | Redis **7.2 and older**: BSD-3. **7.4+**: RSALv2 / SSPL (not OSI). | **On-prem:** Redis as our cache inside the customer’s stack is the intended use. **Do not** offer Redis-as-a-service. Prefer pinning **7.2-alpine** or switching to **Valkey** (BSD) at T24 if legal wants OSI-only. Record the pin in 03 “Locked at freeze.” |

## “Sell as ours” — allowed / not allowed

**Allowed (with notices):** closed-source or paid Orbiteus; white-label
customer apps; modifying our core; vendoring shadcn components; linking
Axum/SeaORM/React.

**Not allowed / not true:** claiming we hold copyright on Tokio/React;
removing LICENSE/NOTICE of Apache crates; copying the CalTraining
product; using GPL (e.g. Poppler) instead of `pdf-extract`; relicensing
an MPL file as proprietary without complying with MPL.

## CI

T00 adds `deny.toml` (`cargo deny check licenses`) and a Node license
allowlist matching this chapter. A new crate/package without an allowed
SPDX fails the merge.
