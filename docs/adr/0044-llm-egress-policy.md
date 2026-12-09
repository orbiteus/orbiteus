# ADR-0044: LLM egress policy

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-08
- **Deciders:** Product owner
- **Context tags:** security, AI, BYOK, MCP
- **Supersedes (2.0 line):** none
- **Does not supersede:** 09 threat model; `sensitive` audit redaction;
  D69 tenant BYOK

## Context

Staff agents and MCP tools must reach day-to-day software **and** send
context to an LLM. Regulated tenants cannot treat “whatever the prompt
stuffed in” as a control. Default cloud BYOK without a policy would
make personal agents a leak.

## Decision

1. Each `kernel_ai_credentials` row has `egress_class`:
   `local` | `private` | `cloud` (default `cloud` for Anthropic/OpenAI/
   Gemini, `local` for Ollama).
2. `allow_vendor_train` default **false**. Documented in Connect/admin
   copy. We cannot cryptographically bind a lab; this is contractual
   + logging of which credential was used.
3. Tool results passed into the kernel LLM loop (and MCP tool payloads)
   drop fields marked `sensitive = true` when `redact_sensitive` is
   true (default).
4. Model TOML may set `restricted_egress = true`. Those objects cannot
   be used as tool results toward `egress_class=cloud`.
5. Caps: `max_tool_result_bytes` per tool message (default 32 KiB).
6. Keys never logged; PAT/SMTP/TOTP never in traces (existing).
7. Personal agents cannot override tenant egress; they use tenant
   credentials.

## Consequences

- T46 schema + loop + MCP redaction + tests (cloud blocked on
  restricted objects; sensitive keys absent from captured LLM HTTP).
- Air-gapped installs set only `local` / `private` credentials.
- External MCP clients still receive whatever tools return after
  redaction; users are told that the client is outside Orbiteus.
