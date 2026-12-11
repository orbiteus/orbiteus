# 48 — Own intelligence and staff agents

**Binding product thesis** for the 2.0 line after T41. Technical loop:
[47](./47-ai-surface.md), [39 F9–F10](./39-parity-features-product.md).
MCP: [25](./25-mcp-server.md). Knowledge: [35](./35-knowledge-layer.md).
Decisions: [ADR-0042](./adr/0042-staff-owned-agents.md),
[ADR-0043](./adr/0043-intelligence-ownership-plane.md),
[ADR-0044](./adr/0044-llm-egress-policy.md). Tasks: [32 T42–T49](./32-implementation-plan.md).

This document answers two market problems with **one** Orbiteus product.
It does not add a visual workflow canvas, an ERP, a GPU trainer inside
`orbiteusd`, or a second SKU.

Do **not** name competing modular ERPs, demo hubs, or visual automation
products in tracked files.

---

## 1. The two problems (jobs to be done)

### 1.1 Own the intelligence the business runs on

Today most companies **rent** frontier intelligence: tokens go to a lab,
answers come back, the bill is paid. That was a good trade while frontier
models were years ahead of everything a firm could run itself.

That gap is closing on many tasks. Open-weight models are competitive on
meaningful work. Boards in regulated industries now treat “all reasoning
leaves the building” as a **governance cost**, not a convenience.

Owning intelligence is **not** “download weights and hope”:

| Renting a model | Owning intelligence |
|-----------------|---------------------|
| Prompt in, text out | Workflows become **evals** |
| Vendor decides when the model changes | The firm decides **when** to change model, host, or prompt |
| Expertise lives in people’s heads and Slack | Expertise becomes **training and retrieval data** |
| Production failures are forgotten | Failures become **the next eval set** |
| Data gravity is at the lab | Data gravity is at the **tenant** |

The remaining gap is operational: someone must turn how the company works
into objects, actions, retrieval, evals, and a place where a specialized
model (or a frontier model on a short leash) actually **improves the
business**. That someone is Orbiteus.

Frontier rental **stays** for the hardest problems (BYOK). Specialized,
on-prem, or open-weight models encode **how this firm works** and get
more valuable as the firm learns. Both hang off the same kernel.

### 1.2 Every employee builds agents for the boring parts of their job

The second job: staff will not wait for a central automation team to draw
a graph. Each person will want an agent that:

1. Does the repetitive slice of **their** role.
2. Reaches the software they already use (ERP, mail, files, WMS, CRM).
3. Carries **their** permissions, not a god token.
4. Sends sensitive context to an LLM **without** becoming a leak.

That is an **internal agent builder**: identity + tools + permissions +
secure model access. It is not a node canvas. It is not “give everyone
a chatbot with the production database.”

YC-style internal use (term sheets, repetitive ops) is the same pattern:
agents eat the mundane so humans keep judgment. Orbiteus is the
**foundational infrastructure** for that inside an operating company —
canonical objects, governed actions, MCP, RBAC, audit, connectors —
not a founder-tooling studio.

### 1.3 Why these are one product

```
Staff agent  →  needs tools on real work
                 →  tools are actions on canonical objects
                 →  objects + knowledge + audit are the firm’s intelligence
                 →  that corpus is what you own, eval, and (optionally) train on
```

If you only ship a chat box, you rent intelligence and never encode the
business. If you only ship a data lake, nobody builds agents. Orbiteus is
the **governed loop** between them.

---

## 2. Product identity (additions to 47)

[47](./47-ai-surface.md) stays: agents-first operational layer, MCP/API
strength, built-in agent = prompt + allowlist + trigger, no canvas.

This document **adds** two claims:

1. **Intelligence ownership.** The tenant owns the objects, knowledge,
   run traces, evals, and the choice of where the LLM runs. The kernel
   never trains a foundation model. It **makes ownership possible**.
2. **Staff-owned agents.** Every authenticated user may create agents
   that run **as themselves**. Tenant-wide agents stay an admin job.
   External assistants (Connect / MCP) remain first-class: many people
   already pay for a frontier client; Orbiteus is the **safe hands** into
   company data.

Screens stay first-class for confirm, lists, and exception handling.

---

## 3. How the stack maps to the jobs

### 3.1 Map — own intelligence

| Job fragment | Orbiteus mechanism | Spec |
|--------------|-------------------|------|
| Canonical facts of how we work | Module objects + connectors (SoR stays SoR) | 07, 18, 27 |
| Expertise as data | Knowledge collections, chunks, embeddings, `ai_visible` | 35, 38 F16–F17 |
| Production failures → improvement | Agent runs + confirmations + explicit **eval cases** | this doc, T45 |
| Workflows → evals | Golden prompts, expected tool traces, expected writes | T45 |
| Run where we choose | BYOK: Anthropic, OpenAI, Gemini, **Ollama**, OpenAI-compatible (vLLM, etc.) | 39 F9 |
| Decide when the model changes | Credential + `model` on the agent; no silent vendor swap in-kernel | F10 |
| Rent frontier for the hard slice | Same loop, different `credential_id` | F9 |
| Own a specialized model | Export eval/corpus; host via Ollama / OpenAI-compatible; point the credential | ADR-0043 |
| Data does not become the lab’s training set by accident | Egress policy per credential (T46) | ADR-0044 |
| Regulated / air-gap | Ollama or compatible on private network; embeddings optional full-text | F9, 35 |
| Hybrid TLS on the public path | `X25519MLKEM768` | 45, ADR-0040 |
| Audit of every AI write | `kernel_audit_log` `actor=ai` + `agent_run_id` | 22, 47 |

**Kernel is not a GPU farm.** Fine-tunes, LoRA, and distillation happen
**outside** `orbiteusd` (customer cluster, vendor fine-tune API, local
trainer). Orbiteus **exports** a documented corpus and **imports** a new
OpenAI-compatible endpoint. That is boring, reversible, and matches
[ADR-0034](./adr/0034-axum-seaorm-substrate.md): do not invent a training
framework.

### 3.2 Map — staff agent builder

| Job fragment | Orbiteus mechanism | Spec |
|--------------|-------------------|------|
| I create an agent for my job | Personal agent: `owner_user_id = me`, visibility `personal` | ADR-0042, T42 |
| It uses the software I use | Connectors + actions + MCP tools; allowlist ∩ **my** RBAC | 24, 25, 27 |
| Permissions | Intersection: agent allowlist **and** run user’s grants **and** row rules | 21, 47 |
| Sensitive data to LLMs | Egress policy, `sensitive` fields stripped from prompts, on-prem option | ADR-0044, T46 |
| I already have ChatGPT / Claude | Connect: MCP URL + PAT / OAuth; staff keep that client | 47 Connect |
| Scheduled grind | `schedule_cron` + `run_as_user_id` **must be owner** for personal agents | F10 |
| Human keeps judgment | `confirm=true` actions stop the loop; SPA confirm | 24, 47 |
| Team reuse | Visibility `team` / `tenant` with extra grant; still no canvas | T43 |
| See what it did | Agent runs ledger + SSE | 23, F10 |
| Don’t become a DAG product | Identity + allowlist + trigger only | 47 |

### 3.3 What we refuse (hard)

| Refuse | Why |
|--------|-----|
| Visual workflow canvas | 47; composition is prompt + tools + cron/chat |
| Superuser MCP / agent token | Confused deputy; 09 |
| Shipping weights or CUDA in the kernel | Not boring; not our product |
| Silent fine-tune of tenant data at a lab | Egress policy default: **no vendor training** |
| Auto-UI of every object as an “agent skill” | ADR-0028 / 0035 |
| Employee agent that runs as another user | Personal agents run as owner only |
| Python training process | ADR-0033 |

---

## 4. Planes (architecture)

```
                    ┌─────────────────────────────────────┐
                    │  Staff (SPA) / External assistant     │
                    │  Connect MCP · Console · My agents    │
                    └──────────────────┬──────────────────┘
                                       │ cookie / PAT / OAuth
                    ┌──────────────────▼──────────────────┐
                    │  Agent plane                          │
                    │  identity · allowlist · trigger       │
                    │  personal / team / tenant             │
                    └──────────────────┬──────────────────┘
                                       │ tools = MCP ∩ RBAC
          ┌────────────────────────────┼────────────────────────────┐
          ▼                            ▼                            ▼
 ┌─────────────────┐        ┌─────────────────┐          ┌─────────────────┐
 │ Control plane   │        │ Data plane      │          │ Model plane     │
 │ RBAC, confirm,  │        │ objects,        │          │ BYOK, Ollama,   │
 │ audit, egress   │        │ knowledge,      │          │ compatible URL, │
 │                 │        │ evals, traces   │          │ never the key   │
 └─────────────────┘        └────────┬────────┘          └────────▲────────┘
                                     │ export corpus              │
                                     └──────▶ customer trainer ───┘
                                              (out of process)
```

Satellite ERP/WMS/CRM remain systems of record. Connectors pull/push.
Orbiteus is the **operational + AI SSOT surface**, not the ledger
([ADR-0025](./adr/0025-operational-layer.md)).

---

## 5. Agent ownership model

### 5.1 Three visibilities

| Visibility | Who creates | Who runs | Who edits | Default tools |
|------------|-------------|----------|-----------|---------------|
| **personal** | Any user | Owner only (`run_as` = owner) | Owner | Reads the owner can already do; writes empty until the owner adds actions they may invoke |
| **team** | User with `kernel.agent.share` | Users in a named role list | Owner + kernel.admin | Same intersection rules |
| **tenant** | `kernel.admin` | Any user the admin sets (`run_as_user_id` for cron) | kernel.admin | Today’s T41 agents |

`kernel_agents.is_system` (`assistant`) stays tenant-scoped, not deletable
by staff.

### 5.2 Schema additions (normative)

```sql
ALTER TABLE kernel_agents
  ADD COLUMN owner_user_id uuid REFERENCES kernel_users(id),
  ADD COLUMN visibility text NOT NULL DEFAULT 'tenant'
    CHECK (visibility IN ('personal','team','tenant')),
  ADD COLUMN shared_roles text[] NOT NULL DEFAULT '{}';

-- personal ⇒ owner_user_id NOT NULL and run_as_user_id = owner_user_id
```

List APIs:

- `GET /api/v2/agents` — agents the caller may **use** (personal owned +
  team shared with a role they have + tenant active).
- `GET /api/v2/admin/agents` — full tenant catalogue (admin).

Create:

- `POST /api/v2/agents` (staff) always `visibility=personal`.
- `POST /api/v2/admin/agents` may set tenant/team.

### 5.3 Workplace IA

Keep the workplace rail ([43](./43-core-ship-set.md)). Add **jobs**:

| Route | Job |
|-------|-----|
| `/admin/ai` | Connect + **egress policy** per credential (where tokens go) |
| `/assistant` | Run any agent the user may use; default `assistant` |
| `/admin/agents` | Admin: tenant/team agents |
| `/agents` (new) | **My agents**: staff builder (create, instructions, allowlist, cron on me) |
| `/admin/agent-runs` | Admin ledger |
| `/agent-runs` or filter | My runs |
| `/admin/evals` (new) | Eval suites from production (admin) |

No extra “AI OS” rail. No canvas page.

---

## 6. Intelligence ownership plane

### 6.1 What the tenant owns (the asset)

| Asset | Store | Who can export |
|-------|--------|----------------|
| Canonical objects | Postgres `m_*` | RBAC + existing REST |
| Knowledge chunks | files + embeddings | collection ACL |
| Agent instructions | `kernel_agents` | owner / admin |
| Run traces (prompts, tool names, not raw secrets) | `kernel_agent_runs` | owner / admin; **redact `sensitive`** |
| Confirm decisions (accepted / rejected write) | run metadata | eval builder |
| Eval suites | `kernel_eval_suites` / `kernel_eval_cases` | admin |
| Credential choice (where the model lives) | `kernel_ai_credentials` | admin |

This **is** the specialized intelligence of the firm. A weights file
without this loop is a download, not ownership.

### 6.2 Eval loop (workflows → evals)

An eval case is a frozen snapshot:

1. `prompt` (or `schedule_prompt`)
2. `agent_code` (instructions version hash)
3. expected **tool names** (optional)
4. expected **object ids / action ids** (optional)
5. `must_not_call` actions
6. source: `manual` | `from_run` | `from_confirm_reject`

Runner (worker): replay with **mock tools** or live read-only tools;
compare traces; never auto-write. Result rows feed a simple pass rate
on `/admin/evals`. When the firm swaps Ollama ↔ frontier, they re-run
the suite **before** changing the default credential.

### 6.3 Corpus export (for trainers outside the kernel)

`POST /api/v2/admin/intelligence/export` (admin):

- Format: JSONL `{ "messages": [...], "tools": [...] }` (OpenAI-compatible
  chat + tool traces), plus a manifest (tenant, date, redaction policy).
- Includes only runs the policy allows; `sensitive` fields already
  stripped at ingest.
- Does **not** include API keys, PAT hashes, SMTP passwords.
- Download is audited.

Import path for a new model: admin adds an `openai_compatible` credential
pointing at the firm’s vLLM / Ollama / fine-tune host. No kernel change.

### 6.4 Improving on own data (without training in-process)

| Signal | Becomes |
|--------|---------|
| Human rejects a confirm | Eval `must_not_call` + negative example |
| Human edits the agent instructions | New version; old evals still run |
| Knowledge upload (SOP, playbook) | Retrieval for the next run |
| Connector sync | Fresh objects for tools |
| “This answer was wrong” on a run | Eval case `from_run` |

That is the “production failures into improvements” loop. Weights catch
up **offline**.

---

## 7. Secure LLM egress (sensitive data)

Staff agents are useless if they cannot see work, and illegal if they
spray the ledger to a lab. Policy is **per credential**, not per prompt
hope.

### 7.1 Credential policy (normative)

On `kernel_ai_credentials`:

```text
egress_class     = 'cloud' | 'private' | 'local'
allow_vendor_train = false          -- default; cloud only, contractual
redact_sensitive   = true           -- strip model.sensitive fields from tool results before LLM
max_tool_result_bytes = 32768
```

| Class | Meaning | Typical provider |
|-------|---------|------------------|
| `local` | Process on the same host/network; no key | Ollama |
| `private` | Customer VPC OpenAI-compatible | vLLM, gated proxy |
| `cloud` | Public lab | Anthropic, OpenAI, Gemini |

Built-in loop **refuses** to send a run to `cloud` when the agent’s
allowlist includes objects tagged `restricted_egress = true` in model
TOML (opt-in per object). Default objects are allowed with
`redact_sensitive`.

MCP external assistants: Orbiteus does not see the user’s ChatGPT
context. We still enforce **tool RBAC**. Egress of tool results to that
client is the user’s client problem; Connect copy must say so. Optional
later: MCP tool results honour `redact_sensitive` the same way (T46
must include MCP).

### 7.2 What is never sent

- `ORB_SECRETS_KEY`, PAT plaintext, SMTP password, TOTP seeds
- Audit diffs already redacted (`sensitive = true`)
- Files as raw bytes (knowledge search returns **chunks**, not originals,
  unless a dedicated download tool exists and is allowlisted)

### 7.3 Prompt injection

Unchanged 09: tools capped by RBAC; writes need confirm; every call
audited. Personal agents cannot widen the owner’s grants.

---

## 8. Connect vs built-in builder

| Path | Who | When |
|------|-----|------|
| **Connect (MCP)** | Staff who already live in an external assistant | Default for knowledge work and Q&A |
| **Built-in agents** | Staff who need cron, confirm-in-SPA, no extra client | Grind + governed write-back. One `/agents` list; `GET /api/v2/agents` returns the usable set. |
| **Tenant agents** | Ops / admin | Same list, more rows (`visibility=tenant`). Not a second menu. |

Both paths: same tools, same RBAC, `actor=ai`.

---

## 9. Worked examples

### 9.1 Clerk — personal agent

Maria in finance hates copying overdue company names into a weekly note.

- Creates **My agent** `overdue_nag`, instructions in her language.
- `allowed_tools`: search, get, aggregate on `base.company` (she already
  has read).
- `allowed_actions`: `base.search_companies` and optionally
  `base.flag_company` (confirm) if her role has `base.company:update`.
- Cron Monday 07:00, `run_as` = Maria.
- Credential: tenant default, or she is forced to tenant default (staff
  do not paste their own lab keys into the kernel — **D69 stays
  tenant BYOK**; personal agents use tenant credentials + egress class).

### 9.2 Firm — own a specialized model

After 90 days of evals, the firm fine-tunes an open-weight model on
exported JSONL **in their cluster**. They stand up vLLM, add
`openai_compatible` credential `egress_class=private`, switch the
`overdue_nag` agent (or tenant default) after the eval suite is green.
Frontier credential remains for the legal assistant agent.

### 9.3 External assistant

CTO uses a desktop MCP client. Connect screen: URL `{public}/mcp`, PAT,
snippet. Client never gets a tenant-wide token. Tools are Maria’s or the
CTO’s grants, not each other’s.

---

## 10. Non-goals (this increment)

- Training / LoRA / GPU scheduling in `orbiteusd`
- Multi-tenant model marketplace
- Per-user BYOK keys (keys stay tenant-admin; staff must not dump
  personal lab keys into the shared kernel)
- MCP resources/prompts (still out of 2.0.0 in [34](./34-scope-and-backlog.md)
  unless pulled in by T47)
- Visual canvas, field-level RBAC, accounting

---

## 11. Gap vs T41 (closed in T42–T49)

T41 is the engine. T42–T49 ship the product plane:

| Job | Mechanism |
|-----|-----------|
| Personal / team visibility | `owner_user_id`, `visibility`, `shared_roles` |
| Staff builder | `POST /api/v2/agents` + SPA `/agents` |
| Egress | Credential class + `restricted_egress`; MCP treated as **cloud** (client outside kernel) |
| Evals + export | Suites, `eval-draft`, reject-confirm → `must_not_call`, JSONL |
| My runs | `?mine=true` + SPA `/agents/runs` |

Still out of kernel (by design): training weights, per-user lab keys, canvas.

---

## 12. Documentation and tracker

| Artefact | Role |
|----------|------|
| This file | Product + technical SSOT |
| ADR-0042 | Staff-owned agents |
| ADR-0043 | Intelligence plane; no in-kernel trainer |
| ADR-0044 | LLM egress |
| [49](./49-intelligence-implementation.md) | API / RBAC / screens stitch |
| [32](./32-implementation-plan.md) T42–T49 | Task cards |
| [44](./44-implementation-tracker.md) | Tick boxes |
| [30](./30-testing.md) | Tests per card |

Precedence: ADRs > this file > 47 for **ownership and staff builder**
conflicts; 47 still wins on “no canvas”.
