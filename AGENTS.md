# Agent / contributor policy

> **AI agents must read [`docs/pre-prompt.md`](./docs/pre-prompt.md) first**
> before any other file. Map: [`docs/README.md`](./docs/README.md).
> Tick [`docs/44-implementation-tracker.md`](./docs/44-implementation-tracker.md)
> in the same MR as the code.

## Vendor-neutral copy and links

In **all** tracked content: do **not** name, link, or allude to **any**
competing modular ERP / "demo installation hub" product used as a layout
reference. Orbiteus-only facts; no competitor trademarks.

## README hero tagline (locked)

In root `README.md`, the HTML comment `<!-- LOCKED: README hero tagline … -->`
is immediately followed by **one** Markdown bold line. Inner text must remain
character-for-character:

`Orbiteus - Rust + React — Full-Stack AI-Native Development Engine. Build custom ERP, CRM & Business Tools, Single source of truth or machine attention platform - in days not months. Start with 80% of the job done.`

## Stack

[`docs/03-stack-and-versions.md`](./docs/03-stack-and-versions.md) and
[`docs/pre-prompt.md`](./docs/pre-prompt.md). New runtime dependency → ADR
in [`docs/adr/`](./docs/adr/).

## Boring tech

New components need an ADR against existing alternatives.

## Tests

Every production change includes a matching test. CI green on every MR.
[`docs/30-testing.md`](./docs/30-testing.md). `target/` is capped at
`ORB_BUILD_CACHE_MAX_GB` (default 3); `orbiteusd` prunes on check/serve/migrate.
`ORB_BUILD_CACHE_MAX_GB=0` or `ORB_BUILD_CACHE_AUTO=false` leaves cache alone.

## Documentation

Behaviour change → matching `docs/NN-*.md` in the same MR.

## Spec-first

1. Read `docs/pre-prompt.md` and `docs/41-build-methodology.md`.
2. Open the tracker ID and the 32 card.
3. Run Postgres/Redis via **Docker Compose**.
4. Do not transpile other trees into `crates/` or `orbiteus-web/`.
