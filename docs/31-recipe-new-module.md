# 31 — Recipe: build a module end-to-end

**Not shipped.** This is a copy-paste guide for **customer / product
modules you add**. The public Orbiteus tree ships `base` and `knowledge`
only — there is no `modules/inbound` and no `/inbound` screen.

Worked example name: **`inbound`** (warehouse shortages). Copy the
structure into `modules/<your_name>/`. Do not add a demo module to the
product rail.

## Step 0 — spec first

`modules/inbound/docs/spec.md`:

```markdown
# inbound — spec
Layer: product module · depends_on: [] · status: draft

## Problem
Warehouse staff need shortages on inbound deliveries and supplier returns
without opening the ERP.

## Objects
- inbound.supplier — synced from ERP (readonly)
- inbound.delivery — synced from ERP (readonly)
- inbound.shortage — synced from ERP; one row per SKU line with missing qty

## Roles
- inbound.clerk — read all, no ERP writes
- inbound.manager — read all, create returns in ERP

## Actions
- inbound.query_shortages (rust, builtin:search)
- inbound.draft_return_proposals (rust, module:)
- inbound.create_erp_return (rust, connector_call, confirm)
- inbound.email_shortage_report (rust, builtin:mail_send)

## Screens
- /inbound — shortages for a date + "draft returns" button
```

## Step 1 — `modules/inbound/module.toml`

```toml
name        = "inbound"
version     = "0.1.0"
title       = "Inbound logistics"
description = "Inbound deliveries, shortages and supplier returns."
depends_on  = []
```

## Step 2 — objects (`modules/inbound/model/`)

`supplier.toml`

```toml
object      = "supplier"
label       = "Supplier"
description = "Supplier of goods, synced from the ERP."
title_field = "name"

[[field]]
name = "name"
type = "string"
required = true
max_length = 200
searchable = true
readonly = true

[[field]]
name = "email"
type = "string"
max_length = 200
readonly = true
```

`delivery.toml`

```toml
object      = "delivery"
label       = "Delivery"
description = "Inbound delivery document (goods receipt) from a supplier."
title_field = "number"

[[field]]
name = "number"
type = "string"
required = true
unique = true
max_length = 64
searchable = true
readonly = true

[[field]]
name = "supplier_id"
type = "ref"
ref = "inbound.supplier"
required = true
readonly = true

[[field]]
name = "received_on"
type = "date"
readonly = true

[[field]]
name = "status"
type = "enum"
values = ["expected", "received", "closed"]
default = "expected"
readonly = true
```

`shortage.toml`

```toml
object      = "shortage"
label       = "Shortage"
description = "Missing quantity of one SKU on an inbound delivery."
title_field = "sku"

[[field]]
name = "delivery_id"
type = "ref"
ref = "inbound.delivery"
required = true
readonly = true

[[field]]
name = "supplier_id"
type = "ref"
ref = "inbound.supplier"
required = true
readonly = true

[[field]]
name = "received_on"
type = "date"
required = true
readonly = true

[[field]]
name = "sku"
type = "string"
required = true
max_length = 64
searchable = true
readonly = true

[[field]]
name = "expected_qty"
type = "decimal"
required = true
readonly = true

[[field]]
name = "missing_qty"
type = "decimal"
required = true
readonly = true

[[field]]
name = "return_status"
type = "enum"
values = ["none", "proposed", "created"]
default = "none"
```

## Step 3 — migration `modules/inbound/migrations/0001_init.sql`

Do not write it by hand. Generate it from the model files
([38 F1](./38-parity-features.md#f1--model-first-migrations-orbiteusd-make-migration)):

```bash
orbiteusd make-migration inbound --name init
```

Expected output (review it, add extra indexes if needed, commit it):

```sql
CREATE TABLE m_inbound_supplier (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  name text NOT NULL,
  email text,
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_inbound_supplier (tenant_id, created_at DESC);

CREATE TABLE m_inbound_delivery (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  number text NOT NULL,
  supplier_id uuid NOT NULL REFERENCES m_inbound_supplier(id),
  received_on date,
  status text NOT NULL DEFAULT 'expected' CHECK (status IN ('expected','received','closed')),
  UNIQUE (tenant_id, source_system, source_id),
  UNIQUE (tenant_id, number)
);
CREATE INDEX ON m_inbound_delivery (tenant_id, created_at DESC);
CREATE INDEX ON m_inbound_delivery (supplier_id);

CREATE TABLE m_inbound_shortage (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  delivery_id uuid NOT NULL REFERENCES m_inbound_delivery(id),
  supplier_id uuid NOT NULL REFERENCES m_inbound_supplier(id),
  received_on date NOT NULL,
  sku text NOT NULL,
  expected_qty numeric(18,4) NOT NULL,
  missing_qty numeric(18,4) NOT NULL,
  return_status text NOT NULL DEFAULT 'none' CHECK (return_status IN ('none','proposed','created')),
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_inbound_shortage (tenant_id, created_at DESC);
CREATE INDEX ON m_inbound_shortage (tenant_id, received_on);
CREATE INDEX ON m_inbound_shortage (delivery_id);
CREATE INDEX ON m_inbound_shortage (supplier_id);
```

## Step 4 — `modules/inbound/security/access.toml`

```toml
[[role]]
code = "inbound.clerk"
title = "Inbound clerk"

[[role]]
code = "inbound.manager"
title = "Inbound manager"

[[grant]]
role = "inbound.clerk"
object = "inbound.supplier"
ops = ["read"]

[[grant]]
role = "inbound.clerk"
object = "inbound.delivery"
ops = ["read"]

[[grant]]
role = "inbound.clerk"
object = "inbound.shortage"
ops = ["read"]

[[grant]]
role = "inbound.manager"
object = "inbound.supplier"
ops = ["read"]

[[grant]]
role = "inbound.manager"
object = "inbound.delivery"
ops = ["read"]

[[grant]]
role = "inbound.manager"
object = "inbound.shortage"
ops = ["read", "update"]
```

## Step 5 — `modules/inbound/actions.toml`

```toml
[[action]]
id = "inbound.query_shortages"
title = "Query inbound shortages"
description = "Lists SKU shortages on deliveries received on the given date (YYYY-MM-DD)."
runtime = "rust"
handler = "builtin:search"
object = "inbound.shortage"
requires = ["inbound.shortage:read"]

[action.input_schema]
type = "object"
required = ["date"]
properties.date = { type = "string", format = "date" }

[action.params]
filter = [{ field = "received_on", op = "eq", value = "$input.date" }]
sort = "supplier_id,sku"
limit = 500

[[action]]
id = "inbound.draft_return_proposals"
title = "Draft supplier return proposals"
description = "Groups the shortages of one delivery into return proposals per supplier."
runtime = "rust"
handler = "module:inbound.draft_return_proposals"
requires = ["inbound.shortage:read", "inbound.shortage:update"]   # handler updates return_status

[action.input_schema]
type = "object"
required = ["delivery_id"]
properties.delivery_id = { type = "string", format = "uuid" }

[[action]]
id = "inbound.email_shortage_report"
title = "Email shortage report"
description = "Emails a shortage report for a date to the given addresses."
runtime = "rust"
handler = "builtin:mail_send"
requires = ["inbound.shortage:read"]

[action.input_schema]
type = "object"
required = ["date", "to"]
properties.date = { type = "string", format = "date" }
properties.to = { type = "array", items = { type = "string", format = "email" }, minItems = 1 }

[action.params]
subject_template = "Inbound shortages {{input.date}}"
text_template = "Shortage report for {{input.date}} is available in Orbiteus: /inbound?date={{input.date}}"

[[action]]
id = "inbound.create_erp_return"
title = "Create supplier return in ERP"
description = "Creates a supplier return document in the ERP for the given lines."
runtime = "rust"
handler = "builtin:connector_call"
requires = ["inbound.shortage:update"]
confirm = true
timeout_ms = 15000

[action.input_schema]
type = "object"
required = ["supplier_id", "lines"]
properties.supplier_id = { type = "string", format = "uuid" }
properties.lines = { type = "array", minItems = 1, items = { type = "object", required = ["sku", "qty"], properties = { sku = { type = "string" }, qty = { type = "string" } } } }

[action.params]
connector_type = "http_json"
operation = "create_return"
mode = "async"
```

## Step 6 — connector mapping `modules/inbound/connectors/http_json.toml`

```toml
connector_type = "http_json"

[[sync]]
object = "inbound.supplier"
remote = "suppliers"
id_field = "id"
fields.name = "name"
fields.email = "email"

[[sync]]
object = "inbound.delivery"
remote = "deliveries"
id_field = "id"
fields.number = "doc_no"
fields.received_on = "received_date"
fields.status = "state"
refs.supplier_id = { object = "inbound.supplier", remote_field = "supplier_id" }

[[sync]]
object = "inbound.shortage"
remote = "delivery_shortages"
id_field = "line_id"
fields.received_on = "received_date"
fields.sku = "sku"
fields.expected_qty = "qty_expected"
fields.missing_qty = "qty_missing"
refs.delivery_id = { object = "inbound.delivery", remote_field = "delivery_id" }
refs.supplier_id = { object = "inbound.supplier", remote_field = "supplier_id" }
```

`refs.<field>` resolves a remote id to the canonical row id by
`(tenant_id, source_system, source_id)`. Missing target ⇒ the record is
skipped and counted as `unresolved` in the sync audit. Sync order = order
of `[[sync]]` blocks.

## Step 7 — Rust handler `modules/inbound/src/actions.rs`

Group shortages by `supplier_id` with SeaORM, set `return_status = proposed`,
return `{ proposals: [...] }`. Empty set ⇒ `inbound.no_shortages`. Every
read/write uses the caller's `Principal` so `requires` on the action must
cover those permissions.

## Step 8 — screen `orbiteus-web/src/features/inbound/routes/InboundPage.tsx`

```tsx
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { useInvokeAction } from "@/features/inbound/api";

type ShortageRow = { id: string; sku: string; missing_qty: string; supplier_id: string };

export function Component() {
  const { t } = useTranslation("inbound");
  const [date, setDate] = useState(() => new Date().toISOString().slice(0, 10));
  const query = useInvokeAction("inbound.query_shortages");
  const rows = (query.data?.output?.items ?? []) as ShortageRow[];

  return (
    <div className="space-y-4">
      <h1 className="text-xl font-semibold">{t("title")}</h1>
      <div className="flex gap-2">
        <Input type="date" value={date} onChange={(e) => setDate(e.target.value)} className="w-48" />
        <Button onClick={() => query.mutate({ date })} disabled={query.isPending}>
          {t("load")}
        </Button>
      </div>
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>{t("sku")}</TableHead>
            <TableHead>{t("missing")}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map((r) => (
            <TableRow key={r.id}>
              <TableCell>{r.sku}</TableCell>
              <TableCell>{r.missing_qty}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  );
}
```

Then: register `/inbound` in `src/app/App.tsx`, nav entry in `nav.ts`, strings in
`locales/en/inbound.json` and `locales/pl/inbound.json`.

## Step 9 — tests

| Test | Where |
|------|-------|
| `orbiteusd check` passes with `inbound` enabled | CI `modules-check` |
| Clerk can run `query_shortages`, cannot `create_erp_return` (403) | `crates/orbiteus-http/tests/inbound.rs` |
| `create_erp_return` returns 409 then 200 with token; outbox row created | same |
| Sync from mock ERP upserts 3 suppliers, 2 deliveries, 5 shortages; second run no duplicates | `crates/orbiteus-connectors/tests/inbound_sync.rs` |
| Handler groups by supplier; empty ⇒ `inbound.no_shortages` | `crates/orbiteus-actions/tests/inbound.rs` |
| Page renders rows from mocked mutation | `orbiteus-web/src/features/inbound/routes/InboundPage.test.tsx` |

## Step 10 — what the assistant sees (MCP)

`tools/list` for a manager includes:
`inbound__query_shortages`, `inbound__draft_return_proposals`,
`inbound__email_shortage_report`, `inbound__create_erp_return`
(destructive), plus `orbiteus__list_objects`, `orbiteus__search_objects`,
`orbiteus__get_object`.
