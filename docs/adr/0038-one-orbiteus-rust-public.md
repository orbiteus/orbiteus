# ADR-0038: One product named Orbiteus; public face is Rust; 1.x stays in git

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-04
- **Deciders:** Product owner
- **Context tags:** brand, git, communication, 2.0
- **Supersedes (2.0 line):** marketing or git as **two products**
  (“Orbiteus Python” vs “Orbiteus Rust”, Laravel-style dual homepage);
  Python 1.x as a co-equal public SKU.
- **Does not supersede:** greenfield delivery (ADR-0037); 1.x **tags** and
  data import (T25); locked README hero tagline (`AGENTS.md`) until a
  separate written change of that string.

## Context

Shipping Rust as a second named product next to Python would split the
brand. Customers would not know which Orbiteus to pick. Laravel can afford
“Laravel” and “Laravel Rust”; we cannot.

There is still a Python tree (`v1.1.x`). It must remain **cloneable in
git**. It must not be a second thing we promote on the homepage.

Rust is the **strength in communication** (compiled kernel, Axum, SeaORM,
no Python runtime). That is the product story. Internally we still say
1.x / 2.0 so implementers do not mix trees.

## Decision

1. **One product name: Orbiteus.** Never “Orbiteus Py”, “Orbiteus Python”,
   or “Orbiteus Rust” on the site, README (except historical 1.x docs),
   sales decks, or install banners.
2. **Homepage and default git `main` (at 2.0 GA) are the Rust engine.**
   Stack headline: Axum + SeaORM + Vite/React. Rust is the public
   technical claim.
3. **Python 1.x is git-available, not marketed.** Tags `v1.1.x` (and this
   historical repository) stay cloneable for existing deployments. No
   second product page, no dual hero, no “choose your language.”
4. **Engineering repo for 2.0 is still greenfield** (ADR-0037): a clean
   tree (`crates/`, `orbiteus-web/`, `docs/2.0`). Prefer a **new GitLab
   project that is still called Orbiteus**, then GitHub
   `orbiteus/orbiteus` `main` becomes that tree at GA. The Python tree is
   an archive line, not a twin brand.
5. Website copy follows [01-positioning.md](../01-positioning.md). The
   root README **hero tagline** stays character-for-character locked until
   the product owner changes it in the same PR as the site cut-over.

## Consequences

- Support: 1.x bugs on `v1.1.x`; new features on Rust only (unless a
  paid 1.x exception is written later).
- Agents and CI on the 2.0 tree never treat `backend/` as the product.
- `import-v1` remains a **data** bridge, not a “Python edition.”

## Alternatives considered

- Two marketed products (Laravel PHP + Laravel Rust) — rejected: brand
  chaos at our size.
- Hide 1.x from git — rejected: existing installs need the history.
- Keep GitHub `main` as Python forever — rejected: public default must
  match what we sell.

## References

- [01-positioning.md](../01-positioning.md)
- [12-migration-from-1x.md](../12-migration-from-1x.md)
- [41-build-methodology.md](../41-build-methodology.md)
