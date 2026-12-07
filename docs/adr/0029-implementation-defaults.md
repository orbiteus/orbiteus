# ADR-0029: Implementation defaults for 2.0

- **Status:** Accepted; **summary table amended by ADR-0033–0040 /
  [13-implementation-defaults.md](../13-implementation-defaults.md).**
  Do not implement the historical Python worker or Next.js host.
- **Date:** 2026-11-29
- **Deciders:** Engineering on `orbiteus-2.0`
- **Context tags:** backend, frontend, protocols, 2.0

## Context

ADR-0025..0028 fix the direction but left several "X or Y" choices open
(worker RPC, MCP transport, module file formats, migrations, error format).
Open choices make implementers — human or AI — stall or diverge.

## Decision

Every default in [13-implementation-defaults.md](../13-implementation-defaults.md)
is binding for the 2.0 line. Summary:

| Topic | Decision |
|-------|----------|
| Background work | `orbiteusd worker` drains the outbox (no Python RPC) |
| MCP | `rmcp` crate, Streamable HTTP at `/mcp` |
| MCP auth | Phase 1: personal access tokens; phase 2: OAuth 2.1 + PKCE |
| Module files | TOML only: `module.toml`, `model/*.toml`, `security/access.toml`, `actions.toml` |
| Object storage | One typed table per object: `m_{module}_{object}` |
| Migrations | SeaORM (`sea-orm-migration`) from model TOML |
| IDs | UUIDv7 |
| Errors | RFC 9457 `application/problem+json` |
| Passwords | argon2id; legacy 1.x bcrypt verified and rehashed on login |
| Refresh tokens | Opaque, hashed in Postgres, rotated, reuse ⇒ revoke family |
| CSRF | Double-submit cookie `orb_csrf` + header `X-CSRF-Token` |
| Rust handlers | Built-ins + `module:` handlers; **no** `runtime = python` |
| Frontend | Vite + React Router + Tailwind + shadcn (CalTraining); no ORM field-loop forms |
| White-label | `app.toml` instance identity; F15 tenant overlay; no hardcoded Orbiteus chrome |
| Delivery | Greenfield: assemble + stitch + core; do not port 1.x source |
| Public TLS | Hybrid `X25519MLKEM768` (ADR-0040); JWT stays HS256; secrets AES-256-GCM |

## Consequences

- Implementers do not choose protocols or formats; they follow docs 13–34.
- Changing any default requires a new ADR that supersedes this one.

## Alternatives considered

- Leave choices to implementation PRs — rejected: produces inconsistent code.
- gRPC for a Python worker — rejected: there is no Python worker (ADR-0033).
- YAML for access rules (1.x) — rejected: two parsers; TOML is native to the
  Rust toolchain and Python 3.11+ (`tomllib`).

## References

- [13-implementation-defaults.md](../13-implementation-defaults.md)
