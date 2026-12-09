# 47 — AI surface (agents-first SSOT)

**Binding for product language and T41.** Technical loop details remain in
[39 F9–F10](./39-parity-features-product.md). MCP wire protocol:
[25-mcp-server.md](./25-mcp-server.md). Tools = actions: [10](./10-mcp-and-ai.md).

This document is the SSOT for **what Orbiteus is for AI**, what we refuse to
become, the workplace IA, and the gap vs the mock loop. **Own intelligence**
and **staff-owned agents** (every employee builds):
[48](./48-own-intelligence-and-staff-agents.md) (ADR-0042–0044). 48 wins on
ownership/egress/personal agents; this file still wins on **no canvas**.

## Product identity

Orbiteus is an **AI-agents-first operational layer** beside ERP/CRM/WMS, and
a full-stack development framework for that layer.

Strength is **API + MCP**, not a visual workflow canvas:

- Satellite systems (WMS, shop, finance) **push or pull into** canonical
  objects and actions.
- Employees and management talk to company data through **their own
  assistants**, attached over MCP with the user's RBAC and audit.
- Built-in agents exist for **repeatable analysis and governed write-back**
  (prompt + allowlist + trigger). They are not a node graph.

Screens stay first-class when a human must confirm, scan a list, or operate
a warehouse. They are not the product identity.

Do **not** name competing modular ERPs, demo hubs, or visual automation
products in tracked files. Say **visual workflow canvas** when contrasting.

## What we are not

| Not this | Because |
|----------|---------|
| Visual workflow canvas (drag nodes, branches, retries as the authoring UX) | Agents are identities with instructions, tool allowlists, and triggers. Composition is prompt + tools + cron/chat, not a DAG editor. |
| Chat widget bolted on a warehouse | Tools are the same actions as REST/MCP, with RBAC and `actor = ai`. |
| Replacement of the financial ledger | Connectors keep source systems as systems of record. |
| Hidden AI-only APIs | One `actions.toml` catalogue; four surfaces (REST, MCP, built-in agent, SPA). |

A built-in agent **may** call `connector.call` (or a module action that does)
when that action is on its allowlist and the user could invoke it. That is
an action, not a canvas.

## Who talks to Orbiteus

```
Employees' assistants  ──MCP (PAT / OAuth)──▶  /mcp
Management assistants  ──MCP / REST─────────▶  actions + reads
Built-in agents        ──kernel LLM loop────▶  same tools, actor=ai
Humans                 ──CalTraining SPA─────▶  confirm, lists, My agents
Satellite systems      ──connectors─────────▶  objects (inbound, partners, …)
```

Prefer **Connect** (MCP URL + token + client snippet) so staff keep the
assistant they already pay for. Built-in console is for operators who have
no external client, for scheduled jobs, and for demos.

## Workplace IA (AI group)

Rail labels stay the 1.x tree in [43](./43-core-ship-set.md). **Jobs** of
those four screens:

| Rail label (43) | Route | Job |
|-----------------|-------|-----|
| AI Integration | `/admin/ai` | **Connect**: BYOK providers, monthly token budget, MCP URL, PAT pointer, copy-paste MCP client config. |
| Agent Console | `/assistant` | Chat / run the `assistant` (or another) agent; stream status; show output and tool steps. |
| Agents | `/admin/agents` | Agent **identity**: code, instructions, credential/model, `allowed_tools`, `allowed_actions`, cron, `run_as_user_id`. Not a graph. |
| Agent runs | `/admin/agent-runs` | Ledger: status, prompt, output, tokens, cancel. |

## Agent = identity, not a canvas

A row in `kernel_agents` is:

1. **Who** — `code`, `name`, `instructions` (system prompt).
2. **Which model** — `credential_id` (null = tenant default) + optional `model`.
3. **What it may touch** — `allowed_tools` (read MCP tools) and
   `allowed_actions` (action ids). Intersection with the **run user's** RBAC.
   Empty `allowed_actions` ⇒ no writes.
4. **When** — chat/manual, `schedule_cron` + `schedule_prompt` +
   `run_as_user_id`, or delegation (`can_delegate_to`).

No node editor, no branches-as-UI, no “wait N minutes” boxes. Retries are
outbox TTL. Human confirmation is F10: confirm-required actions stop the
loop with a summary; the user confirms in the SPA or by re-invoking with
`confirm_token`.

## Tools (same as MCP)

Built-in loop tools are the MCP names:

- Reads: `orbiteus__list_objects`, `orbiteus__search_objects`,
  `orbiteus__get_object`, `orbiteus__aggregate_objects`,
  `orbiteus__search_knowledge`, `orbiteus__semantic_search_objects`
  (when `embed_fields` exist).
- Writes: action id with `.` → `__` (same as MCP).
- `orbiteus__delegate` only if `can_delegate_to` is non-empty.

`ai_visible = false` objects are absent. Audit `actor = ai` and
`metadata.agent_run_id` on action invokes.

## Worked example — inbound discrepancy

**Job:** “Today’s inbound receipts vs purchase orders vs supplier returns;
draft a discrepancy note and, after a human confirms, write it back.”

Not a canvas of fetch → join → email nodes. One agent, for example
`inbound_discrepancy`:

| Field | Value |
|-------|--------|
| instructions | Compare today's receipts to open orders and return lines. Cite record ids. Propose a discrepancy summary. Do not write unless the user confirmed. |
| allowed_tools | search, get, aggregate |
| allowed_actions | module action that creates a discrepancy note and/or `connector.call` to the WMS — **only** those ids |
| schedule_cron | optional `0 7 * * 1-5` with `run_as_user_id` of an inbound clerk |
| trigger | chat (“what is short today?”) or the cron prompt |

Loop: aggregate/search receipts, orders, returns → LLM narrative → if a
write action is `confirm`, run ends with the summary; clerk confirms in UI.

Satellite WMS remains system of record; Orbiteus is the governed SSOT
**surface** for the question and the action.

## Shipped (T41 + F10 close-out)

| Spec | Code |
|------|------|
| Kernel LLM loop, BYOK, tokens, mock fallback | `execute_run` in `orbiteus-http` |
| Tools = MCP ∩ allowlist ∩ RBAC; `actor = ai` | `agent_tools` + audit metadata `agent_run_id` |
| Worker + cron | `deliver_agent` + `tick_agents` |
| SSE `text_delta` / `tool_*` / `done` | Redis + in-process hub; Console `EventSource` |
| Conversations, charts, tables | `/assistant` + Recharts (`orbiteus-chart` / `orbiteus-table`) |
| `needs_llm` | Kernel decrypts BYOK into the handler; never logs the key |
| Connect / Agents / Runs | MCP URL, allowlist, cron, `run_as_user_id`, `can_delegate_to` |

HTTP `POST …/runs` returns `queued` and executes on the replica (claimed once so the worker cannot double-run). Canvas / DAG editor remains out of product.

## Gap (before T41)

| Spec (F9/F10) | Code before T41 |
|---------------|-----------------|
| Kernel LLM loop, BYOK, tokens | `execute_run` echoed `(mock) I received: {prompt}`; `tokens_*` stayed 0 |
| `POST …/credentials/{id}/test` hits provider | `{ ok, mock: true }` |
| `allowed_actions` / `allowed_tools` / cron | Columns exist; CRUD and worker ignored them |
| Worker `agent.run` | `deliver_agent` had pool+redis only — no registry/handlers |
| SSE text deltas | Status envelopes only |
| Connect UX | Credentials form only; no MCP URL |
| Agents UX | code/name/instructions only |

MCP `/mcp` for **external** assistants was already production-shaped.
Built-in agents were the hole.

## Implementation plan (T41)

See [32 T41](./32-implementation-plan.md#t41--ai-surface-real-loop). Tracker:
[44](./44-implementation-tracker.md).

1. Persist this document; point 10, 39, 43, 06, 01, pre-prompt here.
2. `reqwest` OpenAI-compatible + Anthropic Messages adapters (no extra SDK).
3. `execute_run` real loop: credential, tools, RBAC, budget, mock fallback
   when no key (CI).
4. Wire worker `AgentLoopEnv`; tick `schedule_cron`.
5. Credential test = 1-token provider call.
6. Agent CRUD for allowlists, cron, credential.
7. SPA: Connect copy + MCP snippet; agent form fields; console + tokens.
8. Tests: mock HTTP LLM, allowlist deny, budget, mock fallback.

## Providers

Same enum as F9. HTTP via existing `reqwest` (rustls aws-lc-rs). Keys from
`kernel_ai_credentials` AES-GCM. No key and not Ollama ⇒ **mock** completion
so CI and fresh installs still run chat.

Monthly budget: tenant setting `ai.monthly_token_budget` (integer, null =
unlimited). Exceeded ⇒ run `failed`, error `ai.budget_exceeded`.
