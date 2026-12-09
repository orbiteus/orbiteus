# ADR-0042: Staff-owned agents

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-08
- **Deciders:** Product owner
- **Context tags:** agents, RBAC, workplace
- **Supersedes (2.0 line):** “only kernel.admin creates agents” implied by
  T37/T41 admin routes
- **Does not supersede:** no canvas ([47](../47-ai-surface.md)); D68
  identity+allowlist+trigger; D69 tenant BYOK

## Context

T41 ships tenant agents behind `AdminUser`. The product job is: **every
employee** builds an agent for the repetitive slice of their role, with
**their** permissions, on **their** software, without a node editor.

External MCP (Connect) already lets staff attach an assistant they pay
for. That is not enough for cron, confirm-in-SPA, and staff who have no
external client.

## Decision

1. Agents have `visibility`: `personal` | `team` | `tenant`.
2. Any authenticated user may create **personal** agents. They always
   run as the owner. Allowlists still intersect the owner’s RBAC.
   Empty `allowed_actions` ⇒ no writes.
3. **Team** agents require a share grant and `shared_roles`.
4. **Tenant** agents remain admin-only (`/api/v2/admin/agents`).
5. Staff do **not** attach personal lab API keys. Built-in loop uses
   tenant credentials (D69) plus egress policy (ADR-0044).
6. Authoring UX is the existing identity form (instructions, tools,
   actions, cron). **No visual workflow canvas.**
7. New SPA `/agents` (“My agents”). Admin catalogue stays `/admin/agents`.

## Consequences

- Schema + list/create split (staff vs admin) — [48](../48-own-intelligence-and-staff-agents.md), T42–T43.
- Prompt injection cannot grant extra tools: intersection with owner RBAC.
- Personal cron cannot impersonate another user.
- Connect/MCP remains the default for people who already have a client.
