# 12 — Optional data import

Operators who already run an Orbiteus database can import **tenants,
users, and role assignments** into this engine. This is not a second
product SKU and not a source-code port
([ADR-0038](./adr/0038-one-orbiteus-rust-public.md),
[41](./41-build-methodology.md)).

## What is imported

- Tenants, users (bcrypt hashes kept), role assignments via a TOML map
- Audit semantics and `tenant_id` stay the model
- RBAC maps into `access.toml`

## What is not imported automatically

Object rows from product modules (for example CRM) are **not** migrated
by `import-v1`. Write a one-off script per deployment if needed.

## Command

`orbiteusd import-v1 --from <DATABASE_URL> --roles-map roles.toml [--dry-run]`

Task card: **T25** in [32-implementation-plan.md](./32-implementation-plan.md).
Capability map: [37-parity-map.md](./37-parity-map.md).

## Cut-over

One public origin. Nginx fronts **this** `orbiteusd` — not two kernels
interpreting `/api` with different RBAC.
