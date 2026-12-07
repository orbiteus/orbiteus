# knowledge — spec
Layer: core module · depends_on: [] · status: implemented (T27)

## Problem
People and assistants need RBAC-scoped search over company documents.

## Objects
- knowledge.collection — visibility (`all` or `roles`)
- knowledge.document — upload / inline; kernel copies visibility from the collection

## Roles
- knowledge.reader — read collections and documents visible to them
- knowledge.editor — full tenant access, no row rules

## Screens
- /knowledge — collections, upload, status, test search
