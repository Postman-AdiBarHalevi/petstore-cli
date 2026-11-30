---
name: custom-commands
description: Add a hand-written command or a hook to the petstore CLI. Use it when a command cannot be generated from the API spec, or when a generated command needs its output changed or its error answered.
---

# Custom commands for `petstore`

The commands of this CLI are generated from the API spec. A command that cannot be generated is written by hand in
`cli/src/commands/custom/`. The generator never overwrites that folder, as long as it is listed in the `.fernignore` at the root of
the repository (or, when the CLI is generated straight into a folder, its `mod.rs` is listed in `generation.ignoreFiles` of the sdk-config). Do not edit any other file under `cli/src`: the generator writes them again on every run.

## Add a command

1. Write the command in a file of `cli/src/commands/custom/`, for example `whoami.rs`, and declare it in `mod.rs` with `mod whoami;`.
2. List it in `all()` of `mod.rs`: `vec![whoami::command()]`.

```rust
use clap::{Arg, Command};
use serde_json::json;

use crate::custom_command::CustomCommand;
use crate::Output;

pub fn command() -> CustomCommand {
    CustomCommand::new(
        &[],
        Command::new("whoami")
            .about("Print the user")
            .arg(Arg::new("name").long("name").default_value("nobody")),
        |_client, matches| {
            Box::pin(async move {
                let name = matches.get_one::<String>("name").cloned().unwrap_or_default();
                Ok(Output::Json(json!({ "user": name })))
            })
        },
    )
}
```

- The first argument holds the groups the command sits in: `&["owners"]` makes `owners whoami`. A group that does not exist is created.
- A command with the same path as a generated command replaces it. `completion` and `man` cannot be replaced.
- The closure gets the client the generated commands use and the matches of the flags of the command. It returns `Ok(Output::Json(value))`, `Ok(Output::Json(Value::Null))` for nothing, or `Err(CliError::...)`.
- What it returns is printed like the result of a generated command, so `--format`, `--query`, `-q` and the error output work on it. Errors keep their exit codes: `CliError::Validation` for a bad input (3), `CliError::Auth` for a missing credential (2).
- `.hide_flags(&["format", "query"])` hides global flags from the help of the command and of what is beneath it. The command still takes them.
- `.output(&["id", "name"], &[])` declares the fields of the result. The command then takes `--properties`, which picks among them, and its help lists them. The second argument is the columns of `--format table` (`crate::layout::Column`), none for the fields of the result.
- The client carries the credentials of the flags, the environment variables and the stored login.

## Call the API

`use crate::Api;`, then call a method on the client. Each returns the response as JSON. See `cli/src/api.rs` for the signatures.

The client is the typed client of the SDK crate `petstore_sdk` (the `petstore-sdk` folder, beside `cli`), which the CLI depends on. Call its methods directly to get typed requests and typed responses: the arguments of each method are in `cli/src/api.rs`, as in `client.pet.find_pets_by_status(...)`. Turn a typed response into JSON for the output with `serde_json::to_value`:

```rust
use petstore_sdk::FindPetsByStatusQueryRequest;
use crate::error::CliError;

let response = client.pet.find_pets_by_status(/* the arguments of the method */, None).await.map_err(CliError::from)?;
Ok(Output::Json(serde_json::to_value(response).map_err(CliError::from)?))
```

The methods of `Api` do the same calls and hand back JSON (`serde_json::Value`). Use the typed client when the command reads the fields of a response, so that a wrong field is a compile error. A request body that the spec describes as JSON is a `serde_json::Value` on both.

- `pet add`: `Api::pet_add`, POST /pet
- `pet update`: `Api::pet_update`, PUT /pet
- `pet find-pets-by-status`: `Api::pet_find_pets_by_status`, GET /pet/findByStatus
- `pet find-pets-by-tags`: `Api::pet_find_pets_by_tags`, GET /pet/findByTags
- `pet get-pet-by-id`: `Api::pet_get_pet_by_id`, GET /pet/{petId}
- `pet update-pet-with-form`: `Api::pet_update_pet_with_form`, POST /pet/{petId}
- `pet delete`: `Api::pet_delete`, DELETE /pet/{petId}
- `pet upload-file`: `Api::pet_upload_file`, POST /pet/{petId}/uploadImage
- `store get-inventory`: `Api::store_get_inventory`, GET /store/inventory
- `store place-order`: `Api::store_place_order`, POST /store/order
- `store get-order-by-id`: `Api::store_get_order_by_id`, GET /store/order/{orderId}
- `store delete-order`: `Api::store_delete_order`, DELETE /store/order/{orderId}
- `user create`: `Api::user_create`, POST /user
- `user create-users-with-list-input`: `Api::user_create_users_with_list_input`, POST /user/createWithList
- `user login`: `Api::user_login`, GET /user/login
- `user logout`: `Api::user_logout`, GET /user/logout
- `user get-user-by-name`: `Api::user_get_user_by_name`, GET /user/{username}
- `user update`: `Api::user_update`, PUT /user/{username}
- `user delete`: `Api::user_delete`, DELETE /user/{username}

## Credentials

A custom command that declares nothing runs with the credentials the flags, the environment and the stored login give, and the API refuses the request when they are not enough. To stop it before anything is sent, declare the credentials it needs, as the sets it can use (it needs all of one set):

```rust
CustomCommand::new(&[], command, run).credentials(&[&[crate::Credential::Token]])
```

A command that lacks them fails with exit code 2 and the message that names the flag and the environment variable to set.

## Add a hook

Hooks are listed in `hooks()` of `cli/src/commands/custom/mod.rs`. A path is the words of a command, where `*` stands for one word and `**` for any number of words (none too). A path that no command has is refused when the CLI starts.

```rust
Hooks::new()
    .transform_response(&["owners", "list"], |value, _path| Ok(value))
    .recover_error(&["owners", "get"], |_error, _path| None)
```

- `transform_response` changes the JSON a command prints. Hooks run in the order they were added.
- `recover_error` gets the error of a command. `Some(value)` is printed instead of the error. `None` leaves the error as it was. The first hook that answers wins.
- Hooks are plain functions, not closures that capture, and they cannot call the API.

## Check

Run `cargo build` and `cargo clippy --bins` in `cli/`, then run the command with `--help` and with a real call.
