# 00 — Glossary (Orbiteus 2.0)

| Term | Meaning |
|------|---------|
| **Operational layer** | Orbiteus: the place people and AI use to **see and act** across company systems. Not an ERP. |
| **System of record (SoR)** | Source system that remains authoritative for a domain (ERP stock, accounting ledger, WMS). |
| **Canonical object** | Orbiteus entity (`Delivery`, `Shortage`, `Supplier`) projected from SoR and/or stored here when SoR has no place for it. |
| **Ontology** | The set of canonical objects + relations + actions for one tenant. |
| **Action** | Named, RBAC-gated operation (same for UI button and MCP tool). |
| **Connector** | Adapter: sync SoR → ontology and/or execute write-back in SoR. |
| **Kernel (`orbiteusd`)** | Rust process: HTTP, MCP, auth, RBAC, audit, objects, action dispatch. |
| **Web (`orbiteus-web`)** | CalTraining Vite SPA: React Router + shadcn (ADR-0035). One app; portal is an RBAC scope. No Mantine, no ORM field-loop forms. |
| **Sidecar / Python worker** | **Removed.** 2.0 has no Python process ([ADR-0033](./adr/0033-system-status-rust-next.md)). |
| **MCP** | Model Context Protocol — how assistants attach to the company. Interface, not the product name. |
| **Auto-UI** | 1.x behaviour: module registry mounts menus and generic CRUD screens. **Removed in 2.0.** |
| **Module (2.0)** | Directory package: `module.toml`, `model/*.toml`, SeaORM migrations, `security/access.toml`, `actions.toml`, optional connector mappings and optional Rust action crate. **Does not** auto-register frontend routes. |
| **Rust-native** | Allowed in public copy only when the **default** compose path has **zero Python** on MCP/REST. |
| **2.0 freeze** | Day versions in [03-stack-and-versions.md](./03-stack-and-versions.md) are locked to lockfiles. |
| **Permission** | `<module>.<object>:<op>`, op ∈ read, create, update, delete. |
| **Grant / rule** | Grant = role may do ops on an object. Rule = row filter for a role ([21](./21-rbac-engine.md)). |
| **Built-in handler** | Rust action handler shipped with the kernel (`builtin:search`, …). |
| **Effect** | Side effect returned by an action handler, applied by the kernel (`mail.send`, `connector.call`, …). |
| **Action run** | One execution of an action (`kernel_action_runs`), with status and output. |
| **Outbox** | Durable queue table for side effects (`kernel_outbox`), drained by `orbiteusd`. |
| **PAT** | Personal access token `orb_pat_…` — per user, used by MCP clients in phase 1. |
| **Substrate** | Bought libraries the engine sits on: Axum + SeaORM + Vite + React. Not our product. |
| **Connector instance** | One configured connection of a connector type for a tenant. |
| **Collection** | Group of knowledge documents with shared visibility (`all` or selected roles). |
| **Chunk** | ~1,600-character passage of a document, stored with its embedding for search. |
| **Embedding** | 1024-dimension vector from an OpenAI-compatible provider; enables semantic search. |
| **Full-text mode** | Knowledge search without an embeddings provider (Postgres `tsvector`). |
| **ETag** | Version tag of a record (`updated_at`); `If-Match` prevents overwriting newer changes. |
| **SSO / OIDC** | Sign-in through the company identity provider (one issuer per instance). |
| **JIT user** | Account created automatically on first SSO login. |
| **Instance identity** | The shipped application’s name/logo (`app.toml` + `ORB_APP_*`). Not the engine brand ([40](./40-white-label.md), ADR-0036). |
| **White-label** | Building on Orbiteus produces **your** product chrome on first boot; no search-replace of “Orbiteus”. |
| **Tenant branding** | Optional per-tenant overlay (F15) on top of instance identity. |
| **Stitch** | Glue: compose, nginx, cookies, OpenAPI codegen, `app.toml` load. Not a framework. |
| **Core** | What we write: TOML→API, RBAC, actions, MCP, feature pages ([41](./41-build-methodology.md)). |
| **Greenfield (2.0)** | New `crates/` + `orbiteus-web/`. 1.x is a behaviour catalogue, not a port source (ADR-0037). |
| **One product** | Public name is Orbiteus (Rust). 1.x exists in git (`v1.1.x`), not as a marketed twin (ADR-0038). |
| **PQC** | Post-quantum cryptography. In 2.0.0 this means **hybrid TLS** (ML-KEM + X25519), not PQ signatures ([45](./45-pqc.md), ADR-0040). |
| **Harvest now, decrypt later** | Record ciphertext today; decrypt when a CRQC exists. Why public TLS must be hybrid at GA. |
| **`X25519MLKEM768`** | IANA TLS 1.3 hybrid group: X25519 + ML-KEM-768. Preferred key exchange. |
| **CRQC** | Cryptographically relevant quantum computer (Shor on RSA/ECDH). |
| **Personal agent** | Built-in agent owned by one user; always runs as that user (ADR-0042). |
| **Intelligence asset** | Tenant objects + knowledge + redacted traces + evals — what the firm owns (ADR-0043). |
| **Eval suite** | Frozen prompts + expected tool traces; replay must not write (48). |
| **Egress class** | `local` / `private` / `cloud` — where LLM tokens may go (ADR-0044). |
