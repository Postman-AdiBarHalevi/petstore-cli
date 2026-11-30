---
name: 'petstore-pet'
description: 'Commands of `petstore pet`: add, update, find-pets-by-status, find-pets-by-tags, get-pet-by-id, update-pet-with-form…'
---

# petstore pet

> **PREREQUISITE:** Read `../petstore-shared/SKILL.md` for authentication, global flags and output formats.

## Commands

- `POST /pet` → `petstore pet add` — Add a new pet to the store. Needs `--body`.
- `PUT /pet` → `petstore pet update` — Update an existing pet. Needs `--body`.
- `GET /pet/findByStatus` → `petstore pet find-pets-by-status` — Finds Pets by status. Needs `--status`.
- `GET /pet/findByTags` → `petstore pet find-pets-by-tags` — Finds Pets by tags. Needs `--tags`.
- `GET /pet/{petId}` → `petstore pet get-pet-by-id` — Find pet by ID. Needs `--pet-id`.
- `POST /pet/{petId}` → `petstore pet update-pet-with-form` — Updates a pet in the store with form data. Needs `--pet-id`.
- `DELETE /pet/{petId}` → `petstore pet delete` — Deletes a pet. Needs `--pet-id`.
- `POST /pet/{petId}/uploadImage` → `petstore pet upload-file` — Uploads an image. Needs `--pet-id`.

## Discovering commands

Ask the CLI what a command takes instead of guessing: the JSON help is for agents, the plain help is for people.

```bash
petstore pet --help --format json
petstore pet add --help --format json
```
