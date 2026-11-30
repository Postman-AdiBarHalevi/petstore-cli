---
name: 'petstore-store'
description: 'Commands of `petstore store`: get-inventory, place-order, get-order-by-id, delete-order'
---

# petstore store

> **PREREQUISITE:** Read `../petstore-shared/SKILL.md` for authentication, global flags and output formats.

## Commands

- `GET /store/inventory` → `petstore store get-inventory` — Returns pet inventories by status. Auth: api-key.
- `POST /store/order` → `petstore store place-order` — Place an order for a pet.
- `GET /store/order/{orderId}` → `petstore store get-order-by-id` — Find purchase order by ID. Needs `--order-id`.
- `DELETE /store/order/{orderId}` → `petstore store delete-order` — Delete purchase order by identifier. Needs `--order-id`.

## Discovering commands

Ask the CLI what a command takes instead of guessing: the JSON help is for agents, the plain help is for people.

```bash
petstore store --help --format json
petstore store get-inventory --help --format json
```
