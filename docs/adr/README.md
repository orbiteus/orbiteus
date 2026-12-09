# Orbiteus 2.0 ADRs

Binding for the **2.0 line only**. 1.x ADRs in [`docs/adr/`](../../adr/) stay
Accepted for `v1.1.x`. Where a 2.0 ADR supersedes a 1.x ADR, that applies
**after 2.0 GA** on the 2.0 codebase, not by rewriting history of 1.x tags.

| # | Title | Status | Supersedes (2.0 line) |
|---|--------|--------|------------------------|
| 0025 | [Operational layer, not ERP](./0025-operational-layer.md) | Accepted | 0001 (positioning), 0021 (product identity) |
| 0026 | [Rust kernel (HTTP/MCP)](./0026-rust-kernel-python-worker.md) | Binding as amended by 0033/0034; no Python worker | 0011 (public HTTP), 0013 (Celery as default) |
| 0027 | [CalTraining UI kit](./0027-caltrain-frontend-stack.md) | Binding; host = Vite (ADR-0035) | 0002 (Mantine), 0007 (second Next app) |
| 0028 | [Module dirs without auto-UI](./0028-modules-without-auto-ui.md) | Accepted | 0022 (JSON views as the UI contract) |
| 0029 | [Implementation defaults](./0029-implementation-defaults.md) | Accepted; table matches 13 / 0033–0036 | — |
| 0030 | [Scope of release 2.0.0](./0030-scope-2-0-0.md) | Accepted, partly superseded by 0031 | — (knowledge layer + OIDC in) |
| 0031 | [Full functional parity with 1.x](./0031-full-parity-with-1x.md) | Accepted; no Python | 0030 deferrals of portal, BYOK, webhooks |
| 0032 | [Rust kernel; no Python](./0032-rust-react-python-sidecar.md) | Binding as amended by 0033–0036 | 0026 Python worker identity |
| 0033 | [No Python; engine System status](./0033-system-status-rust-next.md) | Accepted; Next.js host void (0035); tiles 0034/0035 | 0032 Python sidecar |
| 0034 | [Axum + SeaORM substrate; do not invent ORM](./0034-axum-seaorm-substrate.md) | Accepted | sqlx-only / no-ORM |
| 0035 | [CalTraining Vite SPA; no Mantine/ORM forms](./0035-caltrain-frontend-not-mantine.md) | Accepted | 0033 Next.js host; generic ORM forms |
| 0036 | [White-label application identity](./0036-white-label-app-identity.md) | Accepted | F15 as the only place the app is named |
| 0037 | [Greenfield assembly, not a 1.x port](./0037-greenfield-not-a-port.md) | Accepted | transpile `backend/` / `admin-ui/` |
| 0038 | [One Orbiteus; public is Rust; 1.x in git](./0038-one-orbiteus-rust-public.md) | Accepted | dual-product marketing |
| 0039 | [Core ship set = 1.x core modules and screens](./0039-core-ship-set-matches-1x.md) | Accepted | kernel-only GA |
| 0040 | [Post-quantum TLS (hybrid ML-KEM)](./0040-post-quantum-cryptography.md) | Accepted | classical-only public TLS at GA |
| 0041 | [Recharts for agent chart fences](./0041-recharts-agent-charts.md) | Accepted | F10 charts without a BI module |
| 0042 | [Staff-owned agents](./0042-staff-owned-agents.md) | Accepted | admin-only agent create |
| 0043 | [Intelligence ownership plane](./0043-intelligence-ownership-plane.md) | Accepted | in-kernel trainer |
| 0044 | [LLM egress policy](./0044-llm-egress-policy.md) | Accepted | unconstrained BYOK payloads |

Template: [`docs/adr/_template.md`](../../adr/_template.md).
