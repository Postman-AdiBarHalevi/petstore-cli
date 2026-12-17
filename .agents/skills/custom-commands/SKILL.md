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
- `.flags(Flags::new().off(&["profile"]).hidden(&["format", "query"]))` says what the command does with the global flags. `off` turns them off: the CLI forgets what they were given (a flag, a variable or a profile), nothing uses them, and a line that types one is refused unless the command declares a flag of its own with the same long name. Give that flag another id than the global flag's, as `Arg::new("profile_name").long("profile")`: the command then reads only what was typed for its own flag. `hidden` hides them from the help of the command and of what is beneath it, and the command still takes them. A flag it does not list works as for every command, and so does a flag the generator adds later. The flags that may be turned off are `base-url`, `token`, `api-key`, `format`, `human`, `quiet`, `query`, `user-agent-suffix`, `credentials`. `credentials` stands for every credential flag and the stored login. `--debug` and `--dry-run` stay on.
- `.output(&["id", "name"], &[])` declares the fields of the result. The command then takes `--properties`, which picks among them, and its help lists them. The second argument is the columns of `--format table` (`crate::layout::Column`), none for the fields of the result.
- The client carries the credentials of the flags, the environment variables and the stored login.

## Typed flags

Declare the flags with a clap-derive struct and the handler gets the parsed struct, not the matches. A wrong flag name or type is then a compile error:

```rust
use clap::{Command, Parser};

#[derive(Parser)]
struct Invite {
    #[arg(long)]
    user: String,
    #[arg(long, default_value_t = 1)]
    seats: u32,
}

CustomCommand::typed::<Invite>(&["team"], Command::new("invite"), |_client, invite| {
    Box::pin(async move { Ok(Output::Json(json!({ "invited": invite.user, "seats": invite.seats }))) })
})
```

`typed` takes the same arguments as `new`, and the same options (`.flags`, `.output`, and the others below) chain after it. A struct that flattens `crate::paging::PageArgs` (`#[command(flatten)]`) takes the page flags. A bad value is refused like any other flag error: exit code 3 and the usual message.

## Call the API

`use crate::Api;`, then call a method on the client. Each returns the response as JSON. See `cli/src/api.rs` for the signatures.

The client is the typed client of the SDK crate `petstore_sdk` (the `petstore-sdk` folder, beside `cli`), which the CLI depends on. Call its methods directly to get typed requests and typed responses: the arguments of each method are in `cli/src/api.rs`, as in `client.pet.find_pets_by_status(...)`. Turn a typed response into JSON for the output with `serde_json::to_value`:

```rust
use petstore_sdk::FindPetsByStatusQueryRequest;
use crate::error::CliError;

let response = client.pet.find_pets_by_status(/* the arguments of the method */, None).await.map_err(CliError::from)?;
Ok(Output::Json(serde_json::to_value(response).map_err(CliError::from)?))
```

The methods of `Api` do the same calls and hand back JSON (`serde_json::Value`). Use the typed client when the command reads the fields of a response, so that a wrong field is a compile error. A request body that the spec describes as JSON is a `serde_json::Value` on both, so the method does not check its fields. (A body with a date, a union, an allOf or a file, an array of scalars or enums, or a scalar or enum body, is already typed.) For a body that names a schema, get that check by building the body as its model type from `petstore_sdk` (it derives `Serialize`). Build it as a struct literal, so a missing required field is a compile error. The builder's `build()` returns a `Result`, so a missing field there fails at runtime. Then turn it into JSON with `serde_json::to_value(body).map_err(CliError::from)?` and pass that where the method takes the body: as `&…` for a required `&serde_json::Value` argument, inside `Some(&…)` for an optional body, or as the `body` field of the `…Request` struct for a method that also has query parameters (see `cli/src/api.rs`). The names below are placeholders: take the model type and the method from the API's own operation and schema in `cli/src/api.rs` and the `petstore_sdk` crate. For example:

```rust
let body = BodyModel { required_field: ..., optional_field: None };
client.group.method(&serde_json::to_value(body).map_err(CliError::from)?, None).await.map_err(CliError::from)?
```

A body of a free-form object (no properties) or a dictionary has no model type and stays a `Value`. An inline object body has a generated model, named after the operation (for example `CreateThingRequest`), importable from the crate root. The setting that makes the body a `Value` stays on, because the generated commands read their body from JSON flags. (When the spec has a global body parameter, the CLI turns that setting off: the methods then take the body's model type, so pass the model itself (`&body`, `Some(&body)`, or the `body` field of the `…Request` struct) without `serde_json::to_value`. For an optional body on a `…Request` struct, the `body` field takes an owned `Some(value)`, not `Some(&…)`.)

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

A custom command that declares nothing runs with the credentials the flags, the environment and the stored login give, and the API refuses the request when they are not enough. To stop it before anything is sent, declare the credentials it needs in `Flags::needs`, as the sets it can use (it needs all of one set). A command that needs none, such as a login, turns the credentials off with `.off(&["credentials"])`:

```rust
CustomCommand::new(&[], command, run).flags(crate::custom_command::Flags::new().needs(&[&[crate::Credential::Token]]))
```

A command that lacks them fails with exit code 2 and the message that names the flag and the environment variable to set.

## Short flags

The root reserves `-q` (`--quiet`), `-h` and `-V`. A custom command may still declare a short flag of its own that is one of the global ones, as `Arg::new("quick").short('q')`. The command and what is beneath it then take `-q` as their own, and the global flag keeps its long form there (the other commands keep both). Do not use `-h` (help) or `-V` (version).

## Add a hook

Hooks are listed in `hooks()` of `cli/src/commands/custom/mod.rs`. A path is the words of a command, where `*` stands for one word and `**` for any number of words (none too). A path that no command has is refused when the CLI starts.

```rust
Hooks::new()
    .transform_response(&["owners", "list"], |value, _path| Ok(value))
    .recover_error(&["owners", "get"], |_error, _path| None)
```

- `transform_response` changes the JSON a command prints. Hooks run in the order they were added.
- `recover_error` gets the error of a command. `Some(value)` is printed instead of the error. `None` leaves the error as it was. The first hook that answers wins.
- A hook is a closure or a function. It may capture values from its surroundings.
- To call the API from a hook, use `transform_response_async` or `recover_error_async`. They also get the client the commands use, and return a future. `recover_error_async` gets its own copy of the error. For example, with `use crate::Api;` in scope and `owners_list` standing for any method of your API:

```rust
Hooks::new()
    .transform_response_async(&["owners", "get"], |client, mut value, _path| async move {
        let owners = client.owners_list().await?;
        value["known_owners"] = json!(owners.as_array().map_or(0, Vec::len));
        Ok(value)
    })
    .recover_error_async(&["owners", "get"], |client, error, _path| async move {
        if !matches!(error, CliError::Api { code: 500, .. }) {
            return None;
        }
        let owners = client.owners_list().await.ok()?;
        Some(json!({ "fallback_owners": owners.as_array().map_or(0, Vec::len) }))
    })
```

- A failing hook gives the same error output and exit code as a failing command. The plain hooks of earlier versions keep working, and the `Run`, `TypedRun`, `Transform` and `Recover` aliases are kept. An async hook that captures state must clone it before `async move`, as `let tag = tag.clone();`, because the hook may run more than once. Handlers of custom commands may capture values too: `move |client, matches| { let tag = tag.clone(); Box::pin(async move { ... }) }`.

## Change a generated command

To rename, alias, describe, hide or label a generated command without replacing it, list a `CommandEdit` in `edits()` of `cli/src/commands/custom/mod.rs`. The path is the words of the command as generated, with `*` and `**` as in a hook. A path that no command has is refused when the CLI starts.

```rust
vec![
    CommandEdit::new(&["owners", "get"]).rename("fetch"),
    CommandEdit::new(&["owners", "list"]).alias("ls").describe("Show every owner"),
    CommandEdit::new(&["owners", "internal"]).hide(),
    CommandEdit::new(&["owners", "old"]).label(Label::Deprecated, Some("use `owners fetch`")),
]
```

- `rename` keeps the old name as an alias that help lists. Hooks and `--debug` see the new name only. The path of a rename must name one command.
- `alias` adds a name that help does not list. `describe` replaces the help text. `hide` leaves the command out of help and completions, and it still runs.
- `label` takes `Label::Preview` or `Label::Deprecated` and an optional message. Help shows `[PREVIEW]` or `[DEPRECATED]`, and running the command prints a warning on standard error. `preview_warnings()` of the same file returns `false` to turn the warnings off.

## Check

Run `cargo build` and `cargo clippy --bins` in `cli/`, then run the command with `--help` and with a real call.
