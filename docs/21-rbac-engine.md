# 21 — RBAC engine

Crate: `orbiteus-rbac`. Inputs: all `security/access.toml` files (boot) and
`kernel_user_roles` (runtime). No grants are stored in the database in 2.0.0.

## Concepts

- **Permission** `<module>.<object>:<op>`, op ∈ `read|create|update|delete`.
- **Grant** role → object → ops.
- **Rule** role → object → ops → filter (row restriction).
- **Kernel role** `kernel.admin` is built in: all `/admin/*` endpoints.
- **Superadmin** (`kernel_users.is_superadmin`) passes every check but stays
  inside its tenant. Every superadmin mutation is audited like any other.

## Compiled structure

```rust
pub struct PolicySet {
    /// (role, object) -> ops granted
    grants: HashMap<(RoleCode, ObjectId), OpSet>,
    /// (role, object, op) -> filters; one Vec<Filter> per rule (AND inside)
    rules: HashMap<(RoleCode, ObjectId, Op), Vec<Vec<Filter>>>,
    roles: HashSet<RoleCode>,
}
```

Built once at boot from the module registry; immutable (`Arc<PolicySet>`).

## Decision algorithm

### `can(principal, object, op) -> bool`

```
if principal.is_superadmin: return true
roles = role_cache.get(principal.tenant_id, principal.user_id)
return any(op in grants[(r, object)] for r in roles)
```

### `row_filter(principal, object, op) -> RowFilter`

```
if principal.is_superadmin: return Unrestricted
allowed_roles = [r for r in roles if op in grants[(r, object)]]
if allowed_roles is empty: return Deny
branches = []
for r in allowed_roles:
    rs = rules[(r, object, op)]
    if rs is empty: return Unrestricted      # this role sees all rows
    for filters in rs: branches.append(AND(filters))
return Or(branches)
```

The object query becomes:

```sql
WHERE tenant_id = $tenant AND active = true AND ( <branch1> OR <branch2> … )
```

`Deny` ⇒ `403` for list/create; for get/update/delete of a single id the
kernel first applies the filter and returns `404` if the row is not visible.

### Create and update

- Create: `can(create)` and, if the role has `create` rules, the **new row**
  must satisfy the filter (evaluated in Rust on the payload) else `403`.
- Update: row must be visible under `row_filter(update)`; after applying the
  patch the row must still satisfy it (no escaping your own scope).

### Actions

`can_invoke(principal, action)` = every permission in `action.requires`
passes `can`. Built-in CRUD handlers additionally apply `row_filter`.

## Variables in filters

| Variable | Value |
|----------|-------|
| `$user_id` | `principal.user_id` |
| `$tenant_id` | `principal.tenant_id` |
| `$now` | current UTC timestamp |
| `$user_roles` | list of the principal's role codes (use with `in` on a string field or `overlaps` on a `json` array field) |
| `$input.<field>` | **actions only** — field from validated action input |

## Filter operators → SQL

| `op` | Field types | SQL (value bound as `$n`) |
|------|-------------|---------------------------|
| `eq` / `ne` | all except `json` | `col = $n` / `col <> $n` |
| `gt` `gte` `lt` `lte` | int, decimal, date, datetime | `col > $n` … |
| `in` | string, enum, uuid, ref, int | `col = ANY($n)` |
| `contains` | string, text | `col ILIKE '%' || $n || '%'` (escape `%`, `_`) |
| `is_null` | all | `col IS NULL` (value `true`) / `IS NOT NULL` (`false`) |
| `overlaps` | json (array of strings) | `col ?| $n::text[]` |

Multiple rules of the **same** role for the same `(object, op)` are OR-ed
(this is how "visibility = all OR shared with my role" is expressed —
see [35-knowledge-layer.md](./35-knowledge-layer.md)).

## Role cache

- Key `(tenant_id, user_id)` → `(Vec<RoleCode>, loaded_at)`, in-process
  `dashmap::DashMap`, TTL **60 s** (reload from `kernel_user_roles` when older).
- On `PUT /admin/users/{id}/roles`: write DB, then `PUBLISH orb:rbac:invalidate "<tenant>:<user>"`.
  Every replica subscribes and evicts the entry.
- Role codes in DB not present in `PolicySet.roles` are ignored and logged
  at `warn` (module was disabled).

## AI and scope

An assistant (MCP) or the worker acts **as the user**. Same `can` /
`row_filter`. There is no AI-only permission and no way to raise rights.

## Required tests (minimum)

1. User without role ⇒ list `403`, get `404`.
2. Role with grant, no rule ⇒ sees all rows of tenant.
3. Role with rule `created_by = $user_id` ⇒ sees only own rows.
4. Two roles, one unrestricted ⇒ unrestricted wins.
5. Two roles, both with rules ⇒ union of rows.
6. Cross-tenant id ⇒ `404`, never `403`.
7. Update that moves a row out of the rule scope ⇒ `403`.
8. Superadmin of tenant A cannot read tenant B.
9. Action with one missing permission ⇒ `403`, audit `outcome = denied`.
10. Role change invalidates cache within one request after publish.
