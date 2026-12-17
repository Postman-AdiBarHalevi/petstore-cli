---
name: 'petstore-shared'
description: 'petstore CLI: shared patterns for authentication, global flags and output formats.'
---

# petstore — shared reference

Read this before the skill of any command group of `petstore`: it holds what every command has in common.

## Authentication

The API takes more than one credential, and a command needs the ones it uses. `reference.md` at the root of the repository says which, under the heading of each command. Give the CLI what the commands you run need:

```bash
export PETSTORE_TOKEN="<your token>"
export PETSTORE_API_KEY="<your api key>"
```

Each has a flag as well (`--token`, `--api-key`). `petstore auth login` keeps a credential between runs. Check that the CLI finds the credential before the first command:

```bash
petstore auth status
```

## Global flags

These flags are available on every command:

| Flag                  | Type                                             | Environment variable         | Description                                                                       |
| --------------------- | ------------------------------------------------ | ---------------------------- | --------------------------------------------------------------------------------- |
| `--base-url`          | URL                                              | `PETSTORE_BASE_URL`          | Base URL of the API                                                               |
| `--token`             | string                                           | `PETSTORE_TOKEN`             | Access token                                                                      |
| `--api-key`           | string                                           | `PETSTORE_API_KEY`           | API key                                                                           |
| `--format`            | one of: json, table, yaml, csv, raw, jsonl, http |                              | Output format. Without it: a table on a terminal, JSON when piped                 |
| `--human`             | switch                                           |                              | Print a table, as on a terminal, even when piped                                  |
| `-q, --quiet`         | switch                                           |                              | Print nothing when the command succeeds                                           |
| `--query`             | JMESPath                                         |                              | JMESPath expression that selects the part of the response to print                |
| `--user-agent-suffix` | text                                             | `PETSTORE_USER_AGENT_SUFFIX` | Text added after the user agent of the SDK                                        |
| `--retries`           | integer                                          | `PETSTORE_RETRIES`           | How many times a failed request is tried again, as far as it is safe to repeat it |
| `--no-retry`          | switch                                           |                              | Never try a failed request again                                                  |
| `--debug`             | switch                                           |                              | Write what the CLI decided to standard error, never a secret                      |
| `--dry-run`           | switch                                           |                              | Print the request the command would send, without sending it                      |

## Output formats

```bash
# JSON, which is also what a pipe gets
petstore pet find-pets-by-status --format json

# A table
petstore pet find-pets-by-status --format table

# Only the part of the response you need, as a JMESPath expression
petstore pet find-pets-by-status --query '<expression>'
```

## Dry run

`--dry-run` prints the request a command would send, without sending it:

```bash
petstore pet find-pets-by-status --dry-run
```

## Errors

A failed command writes a JSON error object to standard error and exits with a code that says what kind of failure it was. `petstore errors` lists the codes.
