# 10 — MCP and AI

MCP is **how** external assistants attach. It is not the product name.
Product identity (agents-first SSOT, no visual workflow canvas):
[47-ai-surface.md](./47-ai-surface.md). Server spec:
[25-mcp-server.md](./25-mcp-server.md). Agents and chat inside Orbiteus:
[39 F10](./39-parity-features-product.md#f10--agents-agent-runs-chat).

Most employees should use **their own** assistant over `/mcp` (Connect
screen) **or** a **personal** built-in agent ([48](./48-own-intelligence-and-staff-agents.md)).
Tenant built-in agents remain for shared scheduled analysis, operators
without an external client, and governed write-back with the same tools.

## Tool = action

```mermaid
flowchart LR
  TOML["modules/*/actions.toml"] --> CAT[Kernel action catalogue]
  CAT --> REST["REST POST /api/v2/actions/{id}"]
  CAT --> MCP["MCP tools/call (external assistants)"]
  CAT --> AG["Agent tools (built-in agents and chat)"]
  CAT --> UI["SPA button / ⌘K action dialog"]
```

One declaration, four surfaces. No hidden AI-only tools, no AI-only
permissions.

## Where the LLM runs

| LLM | Runs where | Credentials |
|-----|-----------|-------------|
| The user's own assistant (Claude, ChatGPT, …) | Outside Orbiteus, connected over MCP | User / company subscription |
| Built-in agents and chat (`/assistant`) | Kernel loop in `orbiteusd` (T41); tools = MCP tools ∩ allowlist | Tenant BYOK (F9) |
| LLM inside an action (`needs_llm = true`) | Rust action + kernel provider adapters | Tenant BYOK (F9) |
| Embeddings (knowledge, record search) | `orbiteusd` → OpenAI-compatible `/embeddings` | Instance config `ORB_EMBEDDINGS_*` |

Both paths — external MCP assistants and built-in agents — use the same
tools and the same user RBAC, and both are audited with `actor = ai`.

## Knowledge layer

Documents, chunking, embeddings, `orbiteus__search_knowledge`, and record
semantic search (`embed_fields`) — [35](./35-knowledge-layer.md),
[38 F17](./38-parity-features.md#f17--semantic-search-over-records-embed_fields).

## AI feature map

| Feature | Implementation |
|---------|----------------|
| Built-in AI chat panel | `/assistant` chat page backed by agent runs (F10) |
| `base.agent` / agent runs / delegation / scheduled runs (ADR-0018/0019) | `kernel_agents`, `kernel_agent_runs`, delegation, `schedule_cron` (F10) |
| BYOK credentials (ADR-0004) | `kernel_ai_credentials` per tenant (F9) |
| AI dashboard (charts) | `orbiteus-chart` blocks in chat + `orbiteus__aggregate_objects` |
| Embeddings / pgvector (ADR-0005) | Knowledge layer + record embeddings |
| Command palette actions | ⌘K over `actions.toml` with generated action dialogs (F18) |

Full parity map: [37-parity-map.md](./37-parity-map.md).
