# ADR-0038: One product named Orbiteus; public face is this engine

- **Status:** Accepted (Orbiteus 2.0 line)
- **Date:** 2026-12-04
- **Deciders:** Product owner
- **Context tags:** brand, git, communication, 2.0
- **Supersedes (2.0 line):** marketing or git as **two products**
  (“Orbiteus Python” vs “Orbiteus Rust”, dual homepage);
  a second language SKU as a co-equal public product.
- **Does not supersede:** greenfield delivery (ADR-0037); optional data
  import (T25); locked README hero tagline (`AGENTS.md`) until a
  separate written change of that string.

## Context

Shipping Rust as a second named product next to Python would split the
brand. Customers would not know which Orbiteus to pick. We do not
market two language editions.

Archive trees may remain cloneable in git. They must not be a second
thing we promote on the homepage.

Rust is the **strength in communication** (compiled kernel, Axum, SeaORM,
no Python runtime). That is the product story.

## Decision

1. **One product name: Orbiteus.** Never “Orbiteus Py”, “Orbiteus Python”,
   or “Orbiteus Rust” on the site, README, sales decks, or install banners.
2. **Homepage and default git `main` are this engine.**
   Stack headline: Axum + SeaORM + Vite/React. Rust is the public
   technical claim.
3. **No second SKU.** No second product page, no dual hero, no “choose your language.”
4. **Engineering tree is greenfield** (ADR-0037): `crates/`,
   `orbiteus-web/`, `docs/`. A previous Python tree is an archive, not a
   twin brand.
5. Website copy follows [01-positioning.md](../01-positioning.md). The
   root README **hero tagline** stays character-for-character locked until
   the product owner changes it in the same PR as the site cut-over.

## Consequences

- New features ship on this engine only.
- Agents and CI never treat `backend/` as the product.
- `import-v1` remains a **data** bridge, not a second edition.

## Alternatives considered

- Two marketed language editions — rejected: brand chaos at our size.
- Hide the previous tree from git — rejected: existing installs need the history.
- Keep the public default as Python forever — rejected: public default must
  match what we sell.

## References

- [01-positioning.md](../01-positioning.md)
- [12-optional-data-import.md](../12-optional-data-import.md)
- [41-build-methodology.md](../41-build-methodology.md)
