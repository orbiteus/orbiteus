# 01 — Positioning

## What customers already do

Successful deployments use Orbiteus **beside** ERP: a central surface that
ingests satellite systems, then lets staff and management work **through
their own assistants** (MCP/API) and **personal agents**. Built-in agents
run the same tools for scheduled grind without becoming a visual workflow
canvas. The firm **owns** the intelligence (objects, knowledge, evals,
choice of model host) and may still **rent** frontier tokens for the
hardest slice. See [47](./47-ai-surface.md),
[48](./48-own-intelligence-and-staff-agents.md).

Screens (CRM-like lists, kanban) remain available **when the business wants
them**. They are not the product identity.

## What we are / are not

| We are | We are not |
|--------|------------|
| Operational layer for people and AI | ERP, accounting, statutory tax |
| Canonical objects + governed actions | iPaaS-only (pipes without a model) |
| MCP/API workplace on company data | Chat widget bolted on a warehouse |
| Optional dedicated screens (CalTraining style) | Generic “enable module → admin CRUD appears” |

## Closest market analogues (for orientation, not copy)

- Palantir AIP: ontology + actions on source systems (enterprise, heavy).
- ServiceNow: workflow platform beside ERP (ITSM-first).
- Microsoft Dataverse + Copilot: data + apps + AI (ecosystem lock-in).

Orbiteus targets the same **job**: one governed layer, assistants included,
without replacing the ledger.

## Public language

**PL (sales):** Orbiteus to warstwa, w której firma scala systemy i pracuje z
AI — asystent schodzi do ERP z uprawnieniami i audytem. Ekrany tam, gdzie ERP
nie wystarcza.

**EN (site):** Orbiteus sits beside your ERP: one operational layer for
unified data, governed actions, and AI (MCP). Every employee can attach
their assistant or build a personal agent. You own the data and evals;
you choose where the model runs. Build screens only where you need them.

**Stack headline:** development engine on **Axum + SeaORM + Vite / React** (CalTraining SPA).
**TLS:** hybrid post-quantum key exchange (`X25519MLKEM768`) on public HTTPS.
**Rust is the public technical claim.** Not a web framework. Not an ORM.
Not a second Python product on the homepage.

**One product:** Orbiteus. Do not market “Orbiteus Python” vs “Orbiteus
Rust.” The site and default git `main` (2.0 GA) are the Rust engine.
Python 1.x remains **in git** (`v1.1.x`) for existing installs, not as a
twin SKU ([ADR-0038](./adr/0038-one-orbiteus-rust-public.md)).

**White-label:** customers ship **their** named application (logo, title,
mail, MCP name). Orbiteus remains the engine brand in crates and docs, not
the chrome of every install ([ADR-0036](./adr/0036-white-label-app-identity.md)).

**How we build 2.0:** new code on bought components (Axum, SeaORM, Vite/shadcn),
then our engine core. We do not rewrite 1.x Python/Mantine
([ADR-0037](./adr/0037-greenfield-not-a-port.md)).

Do **not** lead with “ERP framework”, “headless ERP”, or “AI OS”.

## Product modes

```mermaid
flowchart LR
  subgraph SoR["Systems of record"]
    ERP[ERP / WMS]
    CRM[CRM / helpdesk]
  end
  subgraph O["Orbiteus 2.0"]
    K[Canonical objects]
    A[Actions + audit]
    UI[Optional SPA screens]
  end
  subgraph People["How work happens"]
    H[Humans in SPA]
    AI[Assistants via MCP]
  end
  ERP --> K
  CRM --> K
  K --> A
  A --> ERP
  A --> UI
  H --> UI
  AI --> A
```

- **Mode A — layer:** SoR stays authoritative; Orbiteus holds projection,
  tasks, knowledge, action log.
- **Mode B — app:** Orbiteus **is** SoR for a process ERP cannot host
  (then screens are first-class, still hand-written in the SPA).
