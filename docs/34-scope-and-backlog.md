# 34 — Scope and backlog

All product questions for 2.0.0 are decided in
[ADR-0030](./adr/0030-scope-2-0-0.md) and
[ADR-0031](./adr/0031-full-parity-with-1x.md) (full parity with 1.x).
White-label is [ADR-0036](./adr/0036-white-label-app-identity.md).
Delivery method is [ADR-0037](./adr/0037-greenfield-not-a-port.md).
Brand is [ADR-0038](./adr/0038-one-orbiteus-rust-public.md) (one product,
public Rust). There
are **no open questions**. If an implementer finds a gap, the rule is:
follow the closest existing decision in docs 13–45, write it down in the
same merge request, and flag it in the MR description. PQC for public TLS
is decided ([ADR-0040](./adr/0040-post-quantum-cryptography.md)).

## In 2.0.0 (beyond the core kernel)

| Capability | Spec | Task |
|------------|------|------|
| Knowledge layer: documents, chunking, embeddings, `orbiteus__search_knowledge` | [35](./35-knowledge-layer.md) | T27 |
| OIDC single sign-on, JIT users | [20](./20-auth-sessions.md) | T28 |
| ETag / `If-Match` on object updates | [19](./19-api-contract.md) | T10 |
| Audit retention per tenant | [22](./22-audit-outbox-idempotency.md) | T14 |
| Tenant creation by operator CLI | [36](./36-operations-runbook.md) | T03 |
| Key rotation (JWT, secrets) | [36](./36-operations-runbook.md) | T04, T16 |
| **Everything 1.x has** — migrations from models, expand, aggregates, sequences, seeds, schedules, webhooks, attachments, per-tenant modules, AI visibility, record embeddings, base companies/partners | [38](./38-parity-features.md) | T29–T35, T39 |
| **Everything 1.x has** — BYOK, agents and chat, portal and share links, password reset, mail settings, branding, ⌘K, scaffolding, admin pages | [39](./39-parity-features-product.md) | T36–T38, T40 |
| **White-label instance identity** — `app.toml`, `orbiteusd init`, no hardcoded Orbiteus chrome | [40](./40-white-label.md) | T01, T03, T20, T35 |
| **Greenfield delivery** — assemble substrate, stitch, write core; do not port 1.x | [41](./41-build-methodology.md) | all T00–T40 |
| **1.x core workplace** — same sidebar, dashboard tiles, Base/locales/auth catalog | [43](./43-core-ship-set.md) | T21, T22, T35, T40 |
| **Post-quantum TLS** — hybrid `X25519MLKEM768` at nginx and rustls clients | [45](./45-pqc.md), ADR-0040 | T16, T24 |

Parity map: [37-parity-with-1x.md](./37-parity-with-1x.md).

## In the 2.0 line after T41 (not a separate SKU)

Own intelligence + staff agent builder: [48](./48-own-intelligence-and-staff-agents.md),
ADR-0042–0044, tasks **T42–T49**. This is additional 2.0-line product work,
not incomplete T00–T41, not a deferred “next major”. In-kernel GPU
training stays **out** (ADR-0043).

## Out of v2.0.0 product scope

These items are **not** incomplete 2.0 work. They are features the 2.0.0
spec never included. Do not treat them as deferred 2.0 bugs.

| Item | Notes |
|------|-------|
| Per-tenant grant editing UI | Overlay table on top of `access.toml` grants |
| SAML, SCIM | After OIDC is proven in production |
| Per-tenant OIDC issuers | Move OIDC config from env to `kernel_settings` |
| MCP resources / prompts | Expose canonical records and saved prompts |
| PWA / offline | — |
| S3-compatible file storage | Replace local volume behind the same `FileStore` trait |
| DOCX / XLSX / PPTX extraction, OCR | Knowledge layer formats |
| ML-DSA / SLH-DSA signatures, PQ JOSE, PQ certs, PQ TLS to Postgres/Redis | After IETF + CAs are boring ([45](./45-pqc.md)) |

## Not planned

Field-level RBAC, custom Rust handlers inside modules, accounting/tax/ERP
features (see ADR-0025, ADR-0030). Also not in 1.x and not added: workflow
engine, computed fields, onchange, CSV import/export, PDF reports,
activities/chatter. In-kernel model training / LoRA / CUDA (ADR-0043).
Visual workflow canvas ([47](./47-ai-surface.md)).
