# 46 — To-be-solved

Problems found in **already-done** tracker cards. When an item is fixed,
delete it in the same change as the code. **Do not park working 2.0
behaviour for a later release.** There is no 2.1 train.

Tracker snapshot: **155 / 155** (`docs/44`). Features the spec never
included (SAML, SCIM, PWA, per-tenant grant UI, S3 backend) live in
[34](./34-scope-and-backlog.md) “Out of v2.0.0 product scope”.

---

Closed in this close-out:

- Connector `deactivate_missing` full-sync soft-delete + 429 / kill-mid-run tests
- `builtin:search` `q` merged from action input; HTTP `Idempotency-Key` on invoke
- rustls HTTP client fails startup instead of falling back to `Client::new()`
- inbound `0002_trgm_active.sql` (`pg_trgm`, `WHERE active`)
- SPA `apiFetch` CSRF on remaining screens; sonner `Toaster`
- nginx `1.30-alpine` TLS 1.3 + `X25519MLKEM768` on `:8443`
- docs/03 web pins = `package.json`
