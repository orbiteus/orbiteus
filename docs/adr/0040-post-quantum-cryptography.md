# ADR-0040: Post-quantum cryptography is a 2.0.0 requirement

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-07
- **Deciders:** Product owner
- **Context tags:** security, TLS, crypto, 2.0
- **Supersedes (2.0 line):** classical-only public TLS as “good enough for
  GA”; inventing a Kyber/Dilithium stack inside the kernel.
- **Does not supersede:** cookies not `localStorage` (ADR-0017 / D21–D23);
  AES-256-GCM secrets at rest (D25); JWT HS256 access tokens (D21);
  white-label (ADR-0036); boring-tech + license policy (03, 42).

## Context

A cryptographically relevant quantum computer breaks **RSA and ECDH/ECDSA
key exchange and signatures** via Shor. Recorded TLS today can be decrypted
later (**harvest now, decrypt later**). Symmetric algorithms (AES-256,
HMAC-SHA-256, SHA-256, argon2id) stay in the Grover regime: 256-bit keys
remain acceptable.

NIST FIPS 203 **ML-KEM** is the standard KEM. Browsers and rustls already
ship the **hybrid** TLS 1.3 group **`X25519MLKEM768`**: ML-KEM-768 plus
X25519 in one handshake. Hybrid is the hedge if either side is later
broken.

Orbiteus terminates public HTTPS at **nginx** (T24) and uses **rustls**
inside `orbiteusd` for outbound HTTPS (`reqwest` connectors, `lettre`
SMTP). `jsonwebtoken` stays on `rust_crypto` (HS256). That split is
intentional: JWT is symmetric; TLS KEM needs **aws-lc-rs**, not `ring`
(`ring` has no ML-KEM).

Homemade PQC (liboqs in our crates, PQ-only groups, ML-DSA inside our
JWTs before IETF JOSE is boring and shipped) would violate the boring-tech
filter and the license bar.

## Decision

1. **v2.0.0 production public TLS is hybrid post-quantum.** The preferred
   key-exchange group is IANA **`X25519MLKEM768`**. Classical groups remain
   as fallback so old clients still connect. Pure ML-KEM without X25519 is
   **not** the default.
2. **Outbound HTTPS from `orbiteusd` uses rustls ≥ 0.23.27 with the
   aws-lc-rs provider and `prefer-post-quantum` (default from 0.23.27).**
   Do not enable `ring` as the rustls provider. `reqwest` / `lettre` /
   sqlx rustls features must resolve to that provider.
3. **Access tokens stay JWT HS256** (D21). HMAC is not Shor-broken.
   `ORB_JWT_SECRET` stays ≥ 32 decoded bytes. Do **not** mint engine
   RS256/ES256 JWTs. OIDC **consumption** of an IdP’s RS256/ES256 tokens
   is allowed (we do not control the IdP).
4. **Secrets at rest stay AES-256-GCM** (D25). Do not wrap them in an
   experimental KEM. TOTP, PAT hashes (SHA-256), refresh hashes, webhook
   HMAC-SHA256 stay as specified.
5. **Do not write a PQC library.** No liboqs, PQClean, or custom Kyber in
   `crates/`. No `rustls-post-quantum` crate for KEM (folded into rustls
   0.23.22+). ML-DSA signatures and PQ JOSE wait for 2.1 unless IETF + a
   boring crate exist and a new ADR says so.
6. **Server certificates may stay ECDSA/RSA** (CA ecosystem). Hybrid KEM
   protects the session even when the cert is classical.
7. **Postgres and Redis** on the compose network are not internet-facing.
   PQ TLS to those services is **not** in 2.0.0.
8. Spec: [45-pqc.md](../45-pqc.md). Defaults D77–D81. Tasks T16 (outbound)
   and T24 (nginx + image).

## Consequences

- T24 nginx image must ship **OpenSSL 3.5+** (or equivalent) with
  `X25519MLKEM768`. If `nginx:stable-alpine` lags, pin a documented tag
  in 03.
- `orbiteusd` Docker build needs a C toolchain for **aws-lc-rs** (cmake).
  Distroless runtime is unchanged.
- CI proves: `cargo tree` has `aws-lc-rs` and no rustls-`ring` provider
  for our TLS clients; a handshake against a hybrid-capable peer
  negotiates `X25519MLKEM768`.
- Marketing may say “hybrid post-quantum TLS (ML-KEM)”. It must not say
  “quantum-proof JWT” or “PQC signatures”.

## Alternatives considered

- **Classical TLS only until 2.1** — rejected: HN-DL is already happening;
  product owner made PQC a 2.0.0 requirement.
- **PQ-only ML-KEM, no X25519** — rejected: no classical hedge; breaks
  clients that do not speak pure ML-KEM.
- **Replace HS256 with ML-DSA JWTs** — rejected: JOSE/PQC is not boring
  yet; HMAC already resists Shor.
- **liboqs / oqs-provider in the kernel** — rejected: extra C surface,
  not the rustls default, easy license/ABI footgun.
- **AWS-LC for jsonwebtoken too** — rejected earlier (D21 / 03); HS256
  via `rust_crypto` stays. TLS is a different crate.
