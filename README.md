# petstore CLI

[![fern shield](https://img.shields.io/badge/%F0%9F%8C%BF-CLI%20generated%20by%20Fern-brightgreen)](https://buildwithfern.com?utm_source=github&utm_medium=github&utm_campaign=readme&utm_source=https%3A%2F%2Fgithub.com%2FPostman-AdiBarHalevi%2Fpetstore-cli)

Command-line interface for the petstore API.

## Table of contents

- [Installation](#installation)
- [Authentication](#authentication)
- [Quick start](#quick-start)
- [Usage](#usage)
- [Documentation](#documentation)
- [Advanced](#advanced)

## Installation

### Shell (macOS / Linux)

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Postman-AdiBarHalevi/petstore-cli/releases/latest/download/petstore-installer.sh | sh
```

### PowerShell (Windows)

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://github.com/Postman-AdiBarHalevi/petstore-cli/releases/latest/download/petstore-installer.ps1 | iex"
```

### Build from source

Install the [Rust toolchain](https://rustup.rs/), then:

```bash
cargo build --release
./target/release/petstore --help
```

## Authentication

Give the CLI the credential your API takes, with a flag, an environment variable, a `.env` file or a stored login. Each of these is one way to give one; [reference.md](./reference.md) says which a command needs:

```bash
export PETSTORE_TOKEN="<your token>"
export PETSTORE_API_KEY="<your api key>"
```

`petstore auth login` keeps a credential between runs, `petstore auth status` shows where each one comes from, and `petstore auth logout` removes the stored ones.

## Quick start

List the commands:

```bash
petstore --help
```

Run a command, and see what it takes:

```bash
petstore pet find-pets-by-status
petstore pet find-pets-by-status --help
```

## Usage

Each parameter of a command is a flag. `--params` gives them all as one JSON object, and wins over the flags:

```bash
petstore <command> --params '{"key": "value"}'
```

A command with a JSON request body takes it as `--json`, or from standard input with `--json -`:

```bash
petstore <command> --json '{"key": "value"}'
```

A result is a table on a terminal and JSON when piped. `--format` picks another, `--query` selects a part of it with JMESPath, and `-q` prints nothing:

```bash
petstore <command> --format json --query '[0].id'
```

`petstore errors` lists the exit codes and what they mean.

## Documentation

See [reference.md](./reference.md) for every command and the flags it takes.

## Advanced

### Environment variables

The variables with no flag of their own. The variable of a flag is in [reference.md](./reference.md#global-flags).

| Variable                    | Description                                                                                                                          |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `PETSTORE_TIMEOUT_SECS`     | Total time, in seconds, a request may take                                                                                           |
| `PETSTORE_PROXY`            | An http or https proxy URL for this CLI, instead of `HTTPS_PROXY`, `HTTP_PROXY` and `ALL_PROXY`, which it reads when this is not set |
| `PETSTORE_NO_PROXY`         | Hosts that go direct, past the proxy of this CLI, before `NO_PROXY`                                                                  |
| `PETSTORE_CA_BUNDLE`        | A PEM file whose certificates are trusted as well as the ones of the operating system, before `SSL_CERT_FILE`                        |
| `PETSTORE_INSECURE`         | Set to `1`, `true` or `yes` to skip the check of the certificate of the server, for debugging only                                   |
| `PETSTORE_LOG`              | A filter such as `debug` or `app=trace`: the lines of `--debug` go to standard error when it names `debug` or `trace`                |
| `PETSTORE_LOG_FILE`         | A directory: the lines of `--debug` also go there, one JSON object to a line, a file for each day                                    |
| `PETSTORE_CREDENTIAL_STORE` | Set to `file` to keep credentials in a file instead of the operating system store                                                    |

### Debugging

`--debug` writes what the CLI decided to standard error, never a secret. The two variables above turn it on without the flag and keep a log file.

### Shell completion

```bash
petstore completion <bash|zsh|fish|powershell|elvish>
```

`petstore man` prints a man page.
