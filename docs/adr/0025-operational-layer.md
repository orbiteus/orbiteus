# ADR-0025: Operational layer (not ERP)

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-11-29
- **Deciders:** Product owner; engineering on `orbiteus-2.0`
- **Context tags:** strategy, positioning, 2.0
- **Supersedes (2.0 line):** ADR-0001 (engine vs ERP product identity),
  ADR-0021 (domain-app-as-headline)

## Context

Deployments use Orbiteus **beside** ERP: unify systems, let staff work via
AI (MCP/API), optionally build screens. Calling it an ERP/ERP framework
makes buyers reject it (“we already have ERP”).

## Decision

Orbiteus 2.0 is an **operational layer**: canonical objects, governed
actions, audit, connectors to systems of record, MCP + REST + optional
SPA. ERP remains SoR for ledgers and stock unless a process has **no**
home there (then Orbiteus may be SoR for that process).

Public language: operational layer / warstwa operacyjna — not ERP,
headless ERP, or “AI OS”.

SSOT means **operational and AI SSOT**, not replacement of the
financial books.

## Consequences

- Docs, website, and agent pre-prompt on this branch follow `docs/2.0/`.
- Showcase CRM is an **example app**, not the definition of Orbiteus.
- Connectors, ontology, and MCP are first-class; generic admin CRUD is not.

## Alternatives considered

- Stay “engine for ERP-class apps” — rejected: contradicts production use.
- Rebrand as iPaaS — rejected: we keep a model, RBAC, UI, and actions.
- Rebrand as data warehouse — rejected: we write back and act.

## References

- [01-positioning.md](../01-positioning.md)
- [00-glossary.md](../00-glossary.md)
