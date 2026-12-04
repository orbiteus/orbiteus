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

`Orbiteus — A Full-Stack Development Framework for AI Agents. Build custom ERP, CRM & Business Tools in days not months. Start with 80% of the job done.`

## Stack

[`docs/03-stack-and-versions.md`](./docs/03-stack-and-versions.md) and
[`docs/pre-prompt.md`](./docs/pre-prompt.md). New runtime dependency → ADR
in [`docs/adr/`](./docs/adr/).

## Boring tech

New components need an ADR against existing alternatives.

## Tests

Every production change includes a matching test. CI green on every MR.
[`docs/20-testing.md`](./docs/30-testing.md) (file is `30-testing.md` on 2.0).

## Documentation

Behaviour change → matching `docs/NN-*.md` in the same MR.

## Spec-first

1. Read `docs/pre-prompt.md` and `docs/41-build-methodology.md`.
2. Open the tracker ID and the 32 card.
3. Run Postgres/Redis via **Docker Compose**.
4. Do not port 1.x `backend/` or `admin-ui/`.
