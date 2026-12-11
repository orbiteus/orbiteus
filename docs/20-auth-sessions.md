# 20 — Authentication and sessions

Crate: `orbiteus-auth`. HTTP glue: `orbiteus-http`.

## Credential types

| Type | Transport | Who | Lifetime |
|------|-----------|-----|----------|
| Access JWT | cookie `orb_at` or `Authorization: Bearer <jwt>` | SPA, M2M | 15 min |
| Refresh token | cookie `orb_rt` (opaque) | SPA | 7 days, rotating |
| PAT | `Authorization: Bearer orb_pat_<random>` | MCP clients, scripts | until revoked / `expires_at` |
| OAuth access token (phase 2) | Bearer JWT | MCP clients | 1 h |
| SSO session | same cookies as password login | SPA via OIDC | refresh 12 h (`ORB_OIDC_SESSION_TTL_SECS`) |

## Principal resolution (middleware order)

1. `Authorization: Bearer` header present:
   - starts with `orb_pat_` ⇒ PAT lookup by SHA-256 hash; reject revoked/expired.
     `actor = ai` when the path starts with `/mcp`, else `user`.
   - otherwise ⇒ JWT verify (HS256 — **symmetric, kept under PQC**, [45](./45-pqc.md);
     `ORB_JWT_SECRET`, `exp`, `iss = ORB_PUBLIC_URL`;
     if the signature fails and `ORB_JWT_SECRET_PREVIOUS` is set, retry with it —
     key rotation, [36-operations-runbook.md](./36-operations-runbook.md)).
2. Else cookie `orb_at` ⇒ JWT verify; `auth = Cookie`.
3. Else unauthenticated (only `/auth/login`, `/auth/refresh`, health,
   openapi allowed).

User must be `active`, tenant must be `active`, else `401 auth.unauthenticated`.

## JWT claims

```json
{
  "iss": "https://app.example.com",
  "sub": "<user uuid>",
  "tid": "<tenant uuid>",
  "sid": "<session uuid or null>",
  "act": "user",
  "iat": 1764400000,
  "exp": 1764400900,
  "jti": "<uuidv7>"
}
```

Roles are **not** in the JWT — they are resolved per request from the
role cache ([21-rbac-engine.md](./21-rbac-engine.md)), so role changes apply
within seconds without re-login.

## Cookies

| Cookie | Value | Path | HttpOnly | SameSite | Max-Age |
|--------|-------|------|----------|----------|---------|
| `orb_at` | access JWT | `/` | yes | Lax | 900 |
| `orb_rt` | refresh token | `/api/v2/auth` | yes | Lax | 604800 |
| `orb_csrf` | 32 random bytes base64url | `/` | **no** | Lax | 604800 |

`Secure` when `ORB_COOKIE_SECURE=true`. No `Domain` attribute (host-only).

## CSRF

For requests authenticated **by cookie** with method `POST`, `PUT`, `PATCH`,
`DELETE`: header `X-CSRF-Token` must equal cookie `orb_csrf` (constant-time
compare). Mismatch ⇒ `403 auth.csrf`. Bearer-authenticated requests skip
this check. `POST /auth/login` is exempt (no session yet).

## Login

`POST /api/v2/auth/login`

```json
{ "email": "anna@example.com", "password": "…", "totp_code": "123456", "tenant": "acme" }
```

Steps:

1. Rate limit: 10/min per email and 30/min per IP ⇒ `429`.
2. Load user by `lower(email)`; if missing, still run a dummy argon2 verify
   (timing) and return `401 auth.invalid_credentials`. Optional `tenant`
   (slug) must match the user’s tenant or the same 401 is returned (no
   enumeration). Email is globally unique (`kernel_users_email_uq`).
3. Verify password: `$argon2id$` ⇒ argon2; `$2b$`/`$2a$` ⇒ bcrypt, then
   rehash to argon2id and update the row.
4. If `totp_enabled` and no `totp_code` ⇒ `200 {"requires_totp": true}`,
   **no cookies**.
5. If `totp_code` present: accept a valid TOTP (±1 step) or an unused
   recovery code (mark used).
6. Create `kernel_sessions` row (new `family_id`), set three cookies,
   update `last_login_at`, audit `operation = "auth.login"`.
7. Response `200`:

```json
{ "requires_totp": false, "user": { "id": "…", "email": "…", "name": "…",
  "tenant": { "id": "…", "slug": "default", "name": "…" },
  "roles": ["inbound.clerk"], "is_superadmin": false,
  "language": "en", "timezone": "Europe/Warsaw" } }
```

Failures audit `operation = "auth.login_failed"`, `outcome = "denied"`.

## Refresh (rotation + reuse detection)

`POST /api/v2/auth/refresh` (cookie `orb_rt` only, CSRF required).

1. Hash token; find session row.
2. Not found or expired ⇒ `401 auth.session_expired`, clear cookies.
3. Row has `rotated_at` or `revoked_at` set ⇒ **reuse detected**: revoke all
   rows with the same `family_id`, audit `auth.refresh_reuse`, `401`.
4. Else insert a new row (same `family_id`), set old `rotated_at = now()`,
   issue new `orb_at` + `orb_rt`. Response `204`.

## Logout

`POST /api/v2/auth/logout` — revoke current session family, clear cookies,
`204`. Cookie `orb_at` JWT `sid` is checked on every request against a
**non-revoked** `kernel_sessions` row, so logout is immediate (not only
access TTL). PAT/Bearer callers without `sid` get `204` with no effect.

## TOTP

- `POST /auth/totp/enroll` ⇒ `{ "secret_base32": "…", "otpauth_url": "otpauth://totp/Orbiteus:anna@…?secret=…&issuer=Orbiteus" }`.
  Secret stored encrypted in `totp_secret_enc`, `totp_enabled` still false.
- `POST /auth/totp/confirm { "code": "123456" }` ⇒ enables, returns
  `{ "recovery_codes": ["xxxx-xxxx", … 10] }` once. Codes stored argon2id.
- `POST /auth/totp/disable { "password": "…", "code": "123456" }`.

## Personal access tokens (MCP phase 1)

- `POST /auth/tokens { "name": "Claude desktop", "expires_in_days": 90 }`
  ⇒ `201 { "id": "…", "token": "orb_pat_<43 chars base64url>", "prefix": "orb_pat_AbCd" }`.
  Token is shown **once**; only SHA-256 hash stored.
- `GET /auth/tokens` lists name, prefix, created/last used, expiry.
- `DELETE /auth/tokens/{id}` revokes.
- Cookie session required for these endpoints (a PAT cannot mint PATs).

Other credentials specified in the parity docs: password reset tokens
([39 F12](./39-parity-features-product.md#f12--password-reset-by-email)) and
portal share links / `orb_portal` cookie
([39 F11](./39-parity-features-product.md#f11--portal-and-share-links)).

## Single sign-on (OIDC)

One OpenID Connect issuer per instance (Entra ID, Google Workspace, Okta,
Keycloak, …). Enabled when `ORB_OIDC_ISSUER` is set. Crate: `openidconnect`.
Per-tenant issuers, SAML, and SCIM are out of v2.0.0 scope ([ADR-0030](./adr/0030-scope-2-0-0.md)).

### Configuration

| Variable | Default | Meaning |
|----------|---------|---------|
| `ORB_OIDC_ISSUER` | empty (off) | Issuer URL; discovery via `/.well-known/openid-configuration` at startup |
| `ORB_OIDC_CLIENT_ID` / `ORB_OIDC_CLIENT_SECRET` | — | Confidential client registered at the IdP |
| `ORB_OIDC_TENANT_SLUG` | — | Tenant that SSO users belong to |
| `ORB_OIDC_ALLOWED_DOMAINS` | empty = any | Comma list of email domains |
| `ORB_OIDC_JIT` | `true` | Create unknown users on first login |
| `ORB_OIDC_DEFAULT_ROLES` | empty | Roles given to JIT users, e.g. `knowledge.reader` |
| `ORB_OIDC_SESSION_TTL_SECS` | `43200` | Refresh lifetime for SSO sessions (12 h, so IdP offboarding applies fast) |
| `ORB_OIDC_LABEL` | `Sign in with SSO` | Login button text |

Redirect URI to register at the IdP: `{ORB_PUBLIC_URL}/api/v2/auth/oidc/callback`.
Scopes: `openid email profile`.

### Table — `crates/orbiteus-store/migrations/0004_oidc.sql`

```sql
CREATE TABLE kernel_user_identities (
  id             uuid PRIMARY KEY,
  user_id        uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  issuer         text NOT NULL,
  subject        text NOT NULL,
  email          text NOT NULL,
  created_at     timestamptz NOT NULL DEFAULT now(),
  last_login_at  timestamptz,
  UNIQUE (issuer, subject)
);
```

### Endpoints

| Method | Path | Behaviour |
|--------|------|-----------|
| GET | `/api/v2/auth/oidc/config` | Public: `{ "enabled": true, "label": "Sign in with SSO" }` |
| GET | `/api/v2/auth/oidc/start?next=/admin/users` | 302 to IdP authorize URL with `state`, `nonce`, PKCE S256. Stores them in cookie `orb_oidc` (HttpOnly, Path `/api/v2/auth/oidc`, Max-Age 600, value encrypted with `ORB_SECRETS_KEY`) |
| GET | `/api/v2/auth/oidc/callback?code&state` | Completes login (below), then 302 to `next` |

### Callback algorithm

1. Read and delete `orb_oidc`; `state` must match ⇒ else `400 auth.oidc_state`.
2. Exchange `code` with PKCE verifier; verify ID token (`iss`, `aud`,
   `exp`, `nonce`, signature via discovered JWKS).
3. Require claim `email`. If `email_verified` is present and `false` ⇒
   `403 auth.oidc_email_unverified`. Domain must be in
   `ORB_OIDC_ALLOWED_DOMAINS` when set ⇒ else `403 auth.oidc_domain`.
4. Find user: by `(issuer, sub)` in `kernel_user_identities`; else by
   `lower(email)` (then insert the identity row = account link); else if
   `ORB_OIDC_JIT` create the user in `ORB_OIDC_TENANT_SLUG` with
   `password_hash = "!sso"`, name from `name` claim, roles from
   `ORB_OIDC_DEFAULT_ROLES`, plus the identity row; else
   `403 auth.oidc_no_account`.
5. User or tenant inactive ⇒ `403 auth.unauthenticated`.
6. TOTP is **not** asked (MFA is the IdP's job).
7. Create a session exactly like password login, but with
   `expires_at = now + ORB_OIDC_SESSION_TTL_SECS`; audit `auth.login` with
   `metadata.method = "oidc"`.
8. Redirect to `next` only if it is a relative path starting with `/` and
   not `//`; otherwise `/`. On any error redirect to
   `/login?error=<code>` (the SPA shows a translated message).

Password login for a user whose hash is `!sso` always fails with
`401 auth.invalid_credentials` (SSO-only account).

## Passwords

- argon2id with crate defaults (m=19456 KiB, t=2, p=1), run in
  `spawn_blocking`.
- Minimum length 12. No composition rules.
- `orbiteusd create-admin --email … --tenant default` prompts on stdin.
