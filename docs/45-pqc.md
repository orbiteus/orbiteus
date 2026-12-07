# 45 — Post-quantum cryptography (binding)

**ADR:** [0040](./adr/0040-post-quantum-cryptography.md).
**Defaults:** D77–D81 in [13](./13-implementation-defaults.md).
**Tasks:** T16 (outbound rustls), T24 (nginx hybrid TLS).
**Tests:** [30](./30-testing.md) theme “PQC”.

This is a **2.0.0 ship requirement**.

## What we protect

| Asset | Quantum-relevant attack | 2.0.0 control |
|-------|-------------------------|---------------|
| Public HTTPS (browser, MCP, API) | Harvest TLS records now, decrypt later (Shor on ECDH) | Hybrid KEM **`X25519MLKEM768`** at nginx + rustls clients |
| Access JWT, refresh, PAT, CSRF | Forgery | HS256 / SHA-256 / random tokens — **symmetric**, stay |
| Passwords | Offline brute force | argon2id (unchanged) |
| TOTP / connector secrets at rest | Disk theft | AES-256-GCM (unchanged) |
| Webhooks | Tamper in transit | HMAC-SHA256 over TLS (unchanged MAC; TLS is hybrid) |
| Engine-issued signatures | Shor on RSA/ECDSA | **We do not issue RSA/ECDSA JWTs** |
| IdP OIDC tokens | Their algorithm | Consume whatever the IdP signs (usually RS256). We cannot PQ-upgrade their IdP. |
| Postgres / Redis on compose network | Not on the public Internet | Classical TLS optional; **not** in 2.0.0 |

## Public TLS (ingress) — T24

nginx terminates TLS for the SPA, `/api`, `/mcp`.

1. Image: OpenSSL **≥ 3.5** (or BoringSSL/aws-lc with the same IANA group).
   Record the image tag in [03](./03-stack-and-versions.md) “Locked at freeze”.
   If `nginx:stable-alpine` is older, **pin a newer tag**; do not ship
   classical-only nginx as production.
2. TLS 1.3. Disable TLS 1.0/1.1. TLS 1.2 may remain for broken clients but
   **must not** be the only offered protocol.
3. Groups, preferred first:

   ```nginx
   ssl_protocols TLSv1.3;
   ssl_conf_command Groups X25519MLKEM768:X25519:P-256;
   ```

   Exact `ssl_conf_command` syntax follows the OpenSSL in that image; the
   **group names** above are the requirement.
4. Certificates: ECDSA P-256 or RSA from the operator’s CA / Let’s Encrypt
   are allowed. Hybrid KEM does not require a PQ certificate.
5. `ORB_PUBLIC_URL` in production is `https://…`. Cookies `Secure`.
6. HTTP between nginx and `orbiteusd:8080` on the compose network may stay
   cleartext.

## Outbound TLS (`orbiteusd`) — T16 / stitch

Connectors (`reqwest`), SMTP (`lettre`), and any other rustls client:

| Rule | Detail |
|------|--------|
| rustls | **≥ 0.23.27** (`prefer-post-quantum` is default) |
| Provider | **aws-lc-rs only**. Never `ring` as the rustls CryptoProvider |
| Groups | Default list (hybrid first, classical fallback). Do not replace with a classical-only `kx_groups` |
| `jsonwebtoken` | Stays `rust_crypto` / HS256. Do not switch it to AWS-LC |
| Build | `orbiteusd` image compile stage has cmake/C compiler for aws-lc-rs |

CI: `cargo tree -e features -i rustls` and `-i aws-lc-rs`; fail if a
**direct** TLS client of ours depends on rustls `ring` provider.

## Algorithms we keep (not “pre-quantum leftovers”)

These are **in scope and correct** under Grover:

- AES-256-GCM (`ORB_SECRETS_KEY` 32 bytes)
- HMAC-SHA-256, SHA-256 (PAT / refresh hashes, webhooks)
- JWT **HS256** with ≥ 32-byte secret, 15 min access TTL
- argon2id passwords and recovery codes
- TOTP SHA1 (RFC 6238 interoperability; not a Shor target)

Do not “upgrade” them to Kyber wrappers without a new ADR.

## Forbidden

- Homemade Kyber/Dilithium/SPHINCS in `crates/`
- liboqs, PQClean, oqs-provider **linked into orbiteusd**
- `rustls-post-quantum` as a KEM crate (obsolete for KEX; rustls core)
- Default **PQ-only** KEM (no X25519 hedge)
- Engine-issued **RS256 / ES256 / EdDSA** JWTs
- Nightly Rust, experimental ML-DSA in cookies
- Advertising “quantum-safe JWT” or “PQC signatures” in 2.0.0 copy
- GPL PQC stacks

## Not in v2.0.0 (ML-DSA / PQ certs / PQ to Postgres)

- ML-DSA / SLH-DSA for signed exports, plugins, or JOSE
- PQ certificates from the CA ecosystem when they are boring
- PQ TLS to Postgres/Redis
- Replacing HMAC webhooks with a PQ signature scheme

## Operator notes

Rotation of `ORB_JWT_SECRET` / `ORB_SECRETS_KEY` is unchanged ([36](./36-operations-runbook.md)).
PQC does not replace key rotation. Backup of `ORB_SECRETS_KEY` stays
separate from database dumps.
