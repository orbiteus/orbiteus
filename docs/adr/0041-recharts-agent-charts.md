# ADR-0041: Recharts for agent chart fences

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-08
- **Deciders:** Product owner
- **Context tags:** SPA, agents, F10
- **Supersedes (2.0 line):** “recharts not installed” in [03](../03-stack-and-versions.md)
- **Does not supersede:** no auto-UI (ADR-0028/0035); no visual workflow canvas ([47](../47-ai-surface.md))

## Context

[39 F10](../39-parity-features-product.md) requires fenced `orbiteus-chart`
blocks in agent output (bar / line / pie) as the 1.x AI dashboard replacement.
The stack table listed Recharts as unused. Implementing charts with a
one-off SVG kit would diverge from the frozen F10 contract.

## Decision

Add **`recharts` 2.15** (MIT) to `orbiteus-web` only for rendering those
fences and `orbiteus-table` stays shadcn. No node canvas, no extra chart
product.

## Consequences

- `package.json` + docs/03 pin Recharts.
- Agents emit JSON inside fences; the SPA does not invent a BI module.
