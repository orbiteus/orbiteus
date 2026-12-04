# ADR-0031: Full functional parity with 1.x

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-11-29
- **Deciders:** Product owner; engineering on `orbiteus-2.0`
- **Context tags:** scope, parity, 2.0
- **Supersedes (2.0 line):** the 2.1 deferrals in ADR-0030 for the partner
  portal / share links, per-tenant BYOK, and outbound webhooks; the
  statement in `10-mcp-and-ai.md` that 2.0.0 hosts no chat UI or agent loop.

## Context

The product owner requires 2.0 to do **everything 1.x does**, rewritten as a
Rust kernel with Python only where it is needed (LLM loops, Python-only
SDKs). A review of the 1.x code (`auto_router.py`, `registry.py`, `api.py`,
`modules/base`, `modules/auth`, `docs/34-inventory-and-status.md`) against
docs 2.0 found capabilities 1.x ships that 2.0 did not specify: aggregates,
FK label expansion, sequences, module seeds, scheduled jobs, webhooks,
record attachments, password reset, per-tenant module toggles, mail
settings UI, branding, BYOK, agents and chat, portal share links, record
embeddings, per-model AI exposure, and the command palette. 1.x also
generates tables from code (`metadata.create_all`), while 2.0 required a
hand-written SQL file next to each model.

## Decision

1. Every capability listed as DONE or PARTIAL in 1.x exists in 2.0.0.
   The full map is [37-parity-with-1x.md](../37-parity-with-1x.md); the
   specifications of the added features are in
   [38-parity-features.md](../38-parity-features.md) and
   [39-parity-features-product.md](../39-parity-features-product.md).
2. **The model TOML is the single definition of an object.** From it the
   kernel builds, automatically: the SQL migration (`orbiteusd make-migration`),
   REST CRUD endpoints, query and filter support, validation, OpenAPI,
   TypeScript types (codegen), RBAC enforcement, audit, realtime events,
   MCP read/aggregate tools, agent tools, webhooks, seeds, and sequences.
3. Python is **not** part of 2.0. Action handlers are `runtime = "rust"`.
   The agent/chat LLM loop runs in the kernel ([ADR-0033](./0033-system-status-rust-next.md)).
4. Deliberate differences that stay (each already decided by an ADR):
   no runtime auto-UI (ADR-0028) — replaced by the screen scaffolding CLI;
   CalTraining Vite SPA (ADR-0035); Axum + SeaORM kernel (ADR-0034) instead of
   FastAPI/SQLAlchemy/Celery.

## Consequences

- Scope of 2.0.0 grows by tasks T29–T40 ([32-implementation-plan.md](../32-implementation-plan.md)).
- `34-scope-and-backlog.md` moves portal, per-tenant BYOK, and webhooks
  into 2.0.0.
- 2.0.0 is releasable only when every row of the parity map is marked done
  ([33-definition-of-done.md](../33-definition-of-done.md)).

## Alternatives considered

- Ship a smaller 2.0.0 and reach parity in 2.1 — rejected by the product
  owner: customers on 1.x must be able to move without losing features.
- Port 1.x auto-UI as well — rejected: ADR-0028 stands; scaffolding gives
  the speed without a second runtime UI paradigm.

## References

- [37-parity-with-1x.md](../37-parity-with-1x.md)
- [38-parity-features.md](../38-parity-features.md)
- [39-parity-features-product.md](../39-parity-features-product.md)
