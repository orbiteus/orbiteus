# 09 — Security

Details live in [20-auth-sessions.md](./20-auth-sessions.md) (identity),
[21-rbac-engine.md](./21-rbac-engine.md) (authorization), and
[22-audit-outbox-idempotency.md](./22-audit-outbox-idempotency.md) (audit).

## Principals

| Principal | Enters via | Credential | `actor` |
|-----------|------------|-----------|---------|
| Human (SPA) | password login or OIDC SSO | cookies `orb_at` + `orb_rt` | `user` |
| Assistant | PAT (phase 1) / OAuth 2.1 (phase 2) | Bearer | `ai` |
| Sync / outbox | kernel internal | none | `system` |
| Script / M2M | PAT or JWT | Bearer | `user` |

AI **never** gets a superuser path. Same RBAC as the human who connected the
assistant.

## Controls

- Tenant isolation on every object query (`tenant_id = principal.tenant_id`).
- `security/access.toml` → compiled `PolicySet` in the kernel.
- Audit on every mutation and every action call, same transaction.
- Rate limits per IP, user, tenant, login email, MCP user.
- CSRF double-submit for cookie-authenticated mutations.
- Secrets: env vars; connector secrets and TOTP secrets AES-256-GCM at rest.
- Default kernel image: distroless, non-root, rustls **aws-lc-rs** (hybrid
  ML-KEM), no Python.
- Public TLS: hybrid post-quantum key exchange **`X25519MLKEM768`**
  ([45](./45-pqc.md), ADR-0040). Classical groups as fallback only.
- Response headers from nginx: `Strict-Transport-Security`,
  `X-Content-Type-Options: nosniff`, `Referrer-Policy: same-origin`,
  `Content-Security-Policy: default-src 'self'; frame-ancestors 'none'`.

## Cookies, not localStorage

1.x ADR-0017 stays: the SPA is first-party behind nginx.
`localStorage` JWT is rejected on the 2.0 line.

## Threat model

| Threat | Mitigation |
|--------|------------|
| Prompt injection makes the assistant call an extra tool | Tools limited to the user's RBAC; destructive actions use `confirm = true` (user must approve the summary) |
| Personal agent used as confused deputy | Personal agents always `run_as` owner; allowlist ∩ owner grants (ADR-0042) |
| Tenant data trained at a lab by accident | Credential `allow_vendor_train` default false; `egress_class`; `restricted_egress` blocks cloud (ADR-0044) |
| Sensitive fields in LLM payloads | `sensitive` stripped when `redact_sensitive` (default); keys/PAT/SMTP never in traces |
| Prompt injection exfiltrates data | Assistant only sees what the user may read; audit records every tool call with `mcp_client` |
| Stolen refresh token | Rotation + reuse detection revokes the whole session family |
| Stolen PAT | Revocable, shown once, hashed at rest, `last_used_at` visible to the user |
| SQL injection via field names | Identifiers only from the module registry; values always bound |
| Cross-tenant access | Tenant filter in every query; cross-tenant id returns 404 |
| Confused deputy (MCP) | Tokens are per user; no tenant-wide service tokens in 2.0.0 |
| Brute-force login | Per-email and per-IP limits; argon2id; TOTP optional per user; SSO moves MFA to the IdP |
| Employee leaves the company | Disabled in the IdP ⇒ no new SSO logins; SSO sessions expire within 12 h; admin deactivation revokes sessions, PATs, OAuth grants immediately |
| Document leaks through AI | Knowledge search applies the reader's record rules (collection visibility); chunks of documents the user cannot read are never returned |
| Malicious upload | Size limit, allow-listed formats, text extraction only (no execution); files served as `attachment` with `X-Content-Type-Options: nosniff` |
| Lost encryption key | `ORB_SECRETS_KEY` backed up separately from DB dumps (36); rotation procedure with previous-key fallback |
| Harvest-now / decrypt-later (recorded HTTPS) | Hybrid TLS 1.3 `X25519MLKEM768` at nginx and rustls clients (45). JWT/HMAC/AES-256 stay (not Shor targets) |
| Two editors overwrite each other (incl. AI) | ETag / `If-Match` ⇒ 412 instead of silent overwrite |
