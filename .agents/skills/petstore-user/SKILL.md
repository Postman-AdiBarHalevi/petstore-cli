---
name: 'petstore-user'
description: 'Commands of `petstore user`: create, create-users-with-list-input, login, logout, get-user-by-name, update, delete'
---

# petstore user

> **PREREQUISITE:** Read `../petstore-shared/SKILL.md` for authentication, global flags and output formats.

## Commands

- `POST /user` → `petstore user create` — Create user.
- `POST /user/createWithList` → `petstore user create-users-with-list-input` — Creates list of users with given input array.
- `GET /user/login` → `petstore user login` — Logs user into the system.
- `GET /user/logout` → `petstore user logout` — Logs out current logged in user session.
- `GET /user/{username}` → `petstore user get-user-by-name` — Get user by user name. Needs `--username`.
- `PUT /user/{username}` → `petstore user update` — Update user resource. Needs `--username`.
- `DELETE /user/{username}` → `petstore user delete` — Delete user resource. Needs `--username`.

## Discovering commands

Ask the CLI what a command takes instead of guessing: the JSON help is for agents, the plain help is for people.

```bash
petstore user --help --format json
petstore user create --help --format json
```
