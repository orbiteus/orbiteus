# ADR-0039: Release ships the **core** modules and screens (feature pages)

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-04
- **Deciders:** Product owner
- **Context tags:** parity, modules, frontend, 2.0
- **Supersedes (2.0 line):** a 2.0.0 that is kernel-only with a demo
  domain module as the only workplace screen; F21 objects without
  company/partner pages.
- **Does not supersede:** no auto-UI / no JSON views (ADR-0028, ADR-0035);
  greenfield (ADR-0037); one product (ADR-0038). CRM/HR/etc. product
  modules are **not** core of this repository and are not required
  at GA.

## Context

Core in this repo is `modules/base` (auto-install), `modules/auth`,
`modules/locales`, plus the **Settings / Technical / AI** admin-ui
surfaces (users, roles, access, mail, webhooks, modules, system status,
attachments, audit, agents, languages, welcome, login). JSON views
(`base.user.list`, …) are those screens today.

2.0 already mapped capabilities (F20, F21) but could ship a hollow
kernel: APIs without the workplace the operator uses on day one.
Product owner: the Rust product **starts** with the same core modules
and the same views — implemented as Vite SPA feature pages, not as a
field-loop port of the JSON views.

## Decision

1. **GA includes the core ship set** in
   [43-core-ship-set.md](../43-core-ship-set.md): Dashboard tiles Companies /
   Users / Modules; SYSTEM → AI / Settings / Technical (same labels);
   module catalog **Base**, **locales**, **Authentication**.
2. **Same jobs, feature pages.** Not JSON views, not
   `[module]/[model]`.
3. **Recipe 31 is documentation only.** Do not ship a demo `inbound`
   module as a substitute for `base`.
4. **DoD and T22/T40** fail if any row in 43 is missing a route + test.

## Consequences

- First boot of Orbiteus (Rust) is an operator workplace, not an empty
  shell plus OpenAPI.
- Agents implement 43 as feature pages; they do not revive JSON views.

## Alternatives considered

- Kernel + a demo domain module only at GA — rejected: not the core product.
- Keep JSON views for admin, Vite SPA for the rest — rejected
  (ADR-0035).

## References

- [43-core-ship-set.md](../43-core-ship-set.md)
- [06-frontend.md](../06-frontend.md), [38 F21](../38-parity-features.md),
  [39 F20](../39-parity-features-product.md)
