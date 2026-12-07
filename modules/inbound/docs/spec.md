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
