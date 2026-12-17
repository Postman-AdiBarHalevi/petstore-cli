# petstore CLI reference

Every command of `petstore` that the spec gives it, and the flags it takes. `petstore <command> --help` says the same on the command line. A required flag can also be given in `--params`, and a required body on standard input.

## Commands

- [`petstore pet`](#petstore-pet)
- [`petstore store`](#petstore-store)
- [`petstore user`](#petstore-user)
<!-- cli:start -->
- [`petstore`](#petstore)
<!-- cli:end -->

<!-- cli:start -->
- [`petstore auth`](#petstore-auth)
<!-- cli:end -->


---

### `petstore pet`

#### `petstore pet add`

Add a new pet to the store

`POST /pet`

| Flag           | Type                             | Required | Description                                                             |
| -------------- | -------------------------------- | -------- | ----------------------------------------------------------------------- |
| `--body`       | JSON                             | Yes      | Create a new pet in the store (`-` reads standard input) Also `--json`. |
| `--id`         | integer                          | No       |                                                                         |
| `--name`       | string                           | No       |                                                                         |
| `--category`   | JSON                             | No       |                                                                         |
| `--photo-urls` | string, repeated                 | No       |                                                                         |
| `--tags`       | JSON                             | No       |                                                                         |
| `--status`     | one of: available, pending, sold | No       | pet status in the store                                                 |
| `--params`     | JSON                             | No       | Additional parameters as JSON (overrides individual flags)              |
| `--properties` | fields, comma-separated          | No       | Fields to print                                                         |

Output fields: `id`, `name`, `category`, `category.id`, `category.name`, `photoUrls`, `tags`, `status`.

#### `petstore pet update`

Update an existing pet

`PUT /pet`

| Flag           | Type                             | Required | Description                                                                   |
| -------------- | -------------------------------- | -------- | ----------------------------------------------------------------------------- |
| `--body`       | JSON                             | Yes      | Update an existent pet in the store (`-` reads standard input) Also `--json`. |
| `--id`         | integer                          | No       |                                                                               |
| `--name`       | string                           | No       |                                                                               |
| `--category`   | JSON                             | No       |                                                                               |
| `--photo-urls` | string, repeated                 | No       |                                                                               |
| `--tags`       | JSON                             | No       |                                                                               |
| `--status`     | one of: available, pending, sold | No       | pet status in the store                                                       |
| `--params`     | JSON                             | No       | Additional parameters as JSON (overrides individual flags)                    |
| `--properties` | fields, comma-separated          | No       | Fields to print                                                               |

Output fields: `id`, `name`, `category`, `category.id`, `category.name`, `photoUrls`, `tags`, `status`.

#### `petstore pet find-pets-by-status`

Finds Pets by status

`GET /pet/findByStatus`

| Flag           | Type                             | Required | Description                                                |
| -------------- | -------------------------------- | -------- | ---------------------------------------------------------- |
| `--status`     | one of: available, pending, sold | No       | Status values that need to be considered for filter        |
| `--params`     | JSON                             | No       | Additional parameters as JSON (overrides individual flags) |
| `--properties` | fields, comma-separated          | No       | Fields to print                                            |

Output fields: `id`, `name`, `category`, `category.id`, `category.name`, `photoUrls`, `tags`, `status`.

#### `petstore pet find-pets-by-tags`

Finds Pets by tags

`GET /pet/findByTags`

| Flag           | Type                    | Required | Description                                                |
| -------------- | ----------------------- | -------- | ---------------------------------------------------------- |
| `--tags`       | string, repeated        | No       | Tags to filter by                                          |
| `--params`     | JSON                    | No       | Additional parameters as JSON (overrides individual flags) |
| `--properties` | fields, comma-separated | No       | Fields to print                                            |

Output fields: `id`, `name`, `category`, `category.id`, `category.name`, `photoUrls`, `tags`, `status`.

#### `petstore pet get-pet-by-id`

Find pet by ID

`GET /pet/{petId}`

| Flag           | Type                    | Required | Description                                                |
| -------------- | ----------------------- | -------- | ---------------------------------------------------------- |
| `--pet-id`     | integer                 | Yes      | ID of pet to return                                        |
| `--params`     | JSON                    | No       | Additional parameters as JSON (overrides individual flags) |
| `--properties` | fields, comma-separated | No       | Fields to print                                            |

Output fields: `id`, `name`, `category`, `category.id`, `category.name`, `photoUrls`, `tags`, `status`.

#### `petstore pet update-pet-with-form`

Updates a pet in the store with form data

`POST /pet/{petId}`

| Flag       | Type    | Required | Description                                                |
| ---------- | ------- | -------- | ---------------------------------------------------------- |
| `--pet-id` | integer | Yes      | ID of pet that needs to be updated                         |
| `--name`   | string  | No       | Name of pet that needs to be updated                       |
| `--status` | string  | No       | Status of pet that needs to be updated                     |
| `--params` | JSON    | No       | Additional parameters as JSON (overrides individual flags) |

#### `petstore pet delete`

Deletes a pet

`DELETE /pet/{petId}`

| Flag          | Type    | Required | Description                                                        |
| ------------- | ------- | -------- | ------------------------------------------------------------------ |
| `--pet-id`    | integer | Yes      | Pet id to delete                                                   |
| `--api-key-2` | string  | No       | --api-key is reserved by the CLI, so this parameter is --api-key-2 |
| `--params`    | JSON    | No       | Additional parameters as JSON (overrides individual flags)         |

#### `petstore pet upload-file`

uploads an image

`POST /pet/{petId}/uploadImage`

| Flag                    | Type                    | Required | Description                                                 |
| ----------------------- | ----------------------- | -------- | ----------------------------------------------------------- |
| `--pet-id`              | integer                 | Yes      | ID of pet to update                                         |
| `--additional-metadata` | string                  | No       | Additional Metadata                                         |
| `--file`                | file                    | No       | Sent as application/octet-stream. `-` reads standard input. |
| `--params`              | JSON                    | No       | Additional parameters as JSON (overrides individual flags)  |
| `--properties`          | fields, comma-separated | No       | Fields to print                                             |

Output fields: `code`, `type`, `message`.

---

### `petstore store`

#### `petstore store get-inventory`

Returns pet inventories by status

`GET /store/inventory`

Credentials: set `PETSTORE_API_KEY` or `--api-key`. A stored login also works.

| Flag       | Type | Required | Description                                                |
| ---------- | ---- | -------- | ---------------------------------------------------------- |
| `--params` | JSON | No       | Additional parameters as JSON (overrides individual flags) |

#### `petstore store place-order`

Place an order for a pet

`POST /store/order`

| Flag           | Type                                | Required | Description                                                |
| -------------- | ----------------------------------- | -------- | ---------------------------------------------------------- |
| `--body`       | JSON                                | No       | (`-` reads standard input) Also `--json`.                  |
| `--id`         | integer                             | No       |                                                            |
| `--pet-id`     | integer                             | No       |                                                            |
| `--quantity`   | integer                             | No       |                                                            |
| `--ship-date`  | string                              | No       |                                                            |
| `--status`     | one of: placed, approved, delivered | No       | Order Status                                               |
| `--complete`   | boolean                             | No       |                                                            |
| `--params`     | JSON                                | No       | Additional parameters as JSON (overrides individual flags) |
| `--properties` | fields, comma-separated             | No       | Fields to print                                            |

Output fields: `id`, `petId`, `quantity`, `shipDate`, `status`, `complete`.

#### `petstore store get-order-by-id`

Find purchase order by ID

`GET /store/order/{orderId}`

| Flag           | Type                    | Required | Description                                                |
| -------------- | ----------------------- | -------- | ---------------------------------------------------------- |
| `--order-id`   | integer                 | Yes      | ID of order that needs to be fetched                       |
| `--params`     | JSON                    | No       | Additional parameters as JSON (overrides individual flags) |
| `--properties` | fields, comma-separated | No       | Fields to print                                            |

Output fields: `id`, `petId`, `quantity`, `shipDate`, `status`, `complete`.

#### `petstore store delete-order`

Delete purchase order by ID

`DELETE /store/order/{orderId}`

| Flag         | Type    | Required | Description                                                |
| ------------ | ------- | -------- | ---------------------------------------------------------- |
| `--order-id` | integer | Yes      | ID of the order that needs to be deleted                   |
| `--params`   | JSON    | No       | Additional parameters as JSON (overrides individual flags) |

---

### `petstore user`

#### `petstore user create`

Create user

`POST /user`

| Flag            | Type    | Required | Description                                                   |
| --------------- | ------- | -------- | ------------------------------------------------------------- |
| `--body`        | JSON    | No       | Created user object (`-` reads standard input) Also `--json`. |
| `--id`          | integer | No       |                                                               |
| `--username`    | string  | No       |                                                               |
| `--first-name`  | string  | No       |                                                               |
| `--last-name`   | string  | No       |                                                               |
| `--email`       | string  | No       |                                                               |
| `--password`    | string  | No       |                                                               |
| `--phone`       | string  | No       |                                                               |
| `--user-status` | integer | No       | User Status                                                   |
| `--params`      | JSON    | No       | Additional parameters as JSON (overrides individual flags)    |

#### `petstore user create-users-with-list-input`

Creates list of users with given input array

`POST /user/createWithList`

| Flag           | Type                    | Required | Description                                                |
| -------------- | ----------------------- | -------- | ---------------------------------------------------------- |
| `--body`       | JSON                    | No       | (`-` reads standard input) Also `--json`.                  |
| `--params`     | JSON                    | No       | Additional parameters as JSON (overrides individual flags) |
| `--properties` | fields, comma-separated | No       | Fields to print                                            |

Output fields: `id`, `username`, `firstName`, `lastName`, `email`, `password`, `phone`, `userStatus`.

#### `petstore user login`

Logs user into the system

`GET /user/login`

| Flag         | Type   | Required | Description                                                |
| ------------ | ------ | -------- | ---------------------------------------------------------- |
| `--username` | string | No       | The user name for login                                    |
| `--password` | string | No       | The password for login in clear text                       |
| `--params`   | JSON   | No       | Additional parameters as JSON (overrides individual flags) |

#### `petstore user logout`

Logs out current logged in user session

`GET /user/logout`

| Flag       | Type | Required | Description                                                |
| ---------- | ---- | -------- | ---------------------------------------------------------- |
| `--params` | JSON | No       | Additional parameters as JSON (overrides individual flags) |

#### `petstore user get-user-by-name`

Get user by user name

`GET /user/{username}`

| Flag           | Type                    | Required | Description                                                |
| -------------- | ----------------------- | -------- | ---------------------------------------------------------- |
| `--username`   | string                  | Yes      | The name that needs to be fetched.                         |
| `--params`     | JSON                    | No       | Additional parameters as JSON (overrides individual flags) |
| `--properties` | fields, comma-separated | No       | Fields to print                                            |

Output fields: `id`, `username`, `firstName`, `lastName`, `email`, `password`, `phone`, `userStatus`.

#### `petstore user update`

Update user

`PUT /user/{username}`

| Flag            | Type    | Required | Description                                                                    |
| --------------- | ------- | -------- | ------------------------------------------------------------------------------ |
| `--username`    | string  | Yes      | name that needs to be updated                                                  |
| `--body`        | JSON    | No       | Update an existent user in the store (`-` reads standard input) Also `--json`. |
| `--id`          | integer | No       |                                                                                |
| `--username-2`  | string  | No       |                                                                                |
| `--first-name`  | string  | No       |                                                                                |
| `--last-name`   | string  | No       |                                                                                |
| `--email`       | string  | No       |                                                                                |
| `--password`    | string  | No       |                                                                                |
| `--phone`       | string  | No       |                                                                                |
| `--user-status` | integer | No       | User Status                                                                    |
| `--params`      | JSON    | No       | Additional parameters as JSON (overrides individual flags)                     |

#### `petstore user delete`

Delete user

`DELETE /user/{username}`

| Flag         | Type   | Required | Description                                                |
| ------------ | ------ | -------- | ---------------------------------------------------------- |
| `--username` | string | Yes      | The name that needs to be deleted                          |
| `--params`   | JSON   | No       | Additional parameters as JSON (overrides individual flags) |

<!-- cli:start -->
---

### `petstore`

#### `petstore errors`

List the exit codes and what they mean

#### `petstore completion`

Turn on tab completion for your shell

| Flag | Type | Required | Description |
|------|------|----------|-------------|
| `<SHELL>` | string | Yes | Target shell (bash, zsh, fish, powershell, elvish), or `install` |
| `<INSTALL_SHELL>` | string | No | With `install`: the shell to turn it on for, by default the one you are using |

#### `petstore man`

Generate a man page (roff format)

<!-- cli:end -->

<!-- cli:start -->
---

### `petstore auth`

#### `petstore auth login`

Store a credential, so that later runs use it

| Flag | Type | Required | Description |
|------|------|----------|-------------|
| `--with-token` | boolean | No | Read the credential from standard input, one value to a line |
| `--from-env` | boolean | No | Store the credential that the flags and the environment give |
| `--scheme` | string | No | Which credential to store, when the CLI takes several |
| `--no-verify` | boolean | No | Store the credential without checking it with a request of the API |

#### `petstore auth logout`

Remove stored credentials

| Flag | Type | Required | Description |
|------|------|----------|-------------|
| `--scheme` | string | No | Which credential to remove. Without it every stored credential goes |

#### `petstore auth status`

Show where each credential comes from

<!-- cli:end -->

---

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

## Environment variables

These variables have no flag. The variable of a flag is in the table of global flags above:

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

## Exit codes

`petstore errors` lists the exit codes and what they mean.
