# base — companies and partners

Core module (F21). Always enabled. Objects: `base.company`, `base.partner`.
Roles: `base.reader`, `base.editor`.

## Company follow-up

`follow_up` (bool) and `follow_up_note` mark a company that staff (or a
personal agent) should chase. This is operational attention, not
accounting.

## Actions

Invocable by anyone with the listed grants (superadmin sees all).

| Id | Handler | Confirm | Purpose |
|----|---------|---------|---------|
| `base.search_companies` | `builtin:search` | no | List companies (`q`) |
| `base.get_company` | `builtin:get` | no | Load one company (`id`, object picker) |
| `base.search_partners` | `builtin:search` | no | List partners |
| `base.get_partner` | `builtin:get` | no | Load one partner |
| `base.flag_company` | `module:base.flag_company` | yes | Set `follow_up` + note |
| `base.note_company` | `module:base.note_company` | yes | Staff comment on the company |

Worked loop (docs/48 §9.1): search companies → flag those that need a
chase → cron personal agent with `allowed_actions` including
`base.search_companies` and `base.flag_company`.

## Schedule (F6)

`base.weekday_company_scan` runs `base.search_companies` weekdays at 07:00
`Europe/Warsaw` (confirm skipped, `actor = system`).

## Semantic search (F17)

`base.company` `embed_fields = ["name", "city", "follow_up_note"]`. Without
an embeddings URL the kernel ignores the key; `q=` full-text still works.
`name` and `follow_up_note` are `searchable`; GIN trigram indexes live in
`0005_company_trgm.sql`.
