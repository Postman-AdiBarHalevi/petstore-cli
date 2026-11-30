//! Your own commands and hooks for `petstore`. Keep this folder in your `.fernignore`: the generator writes this file
//! again on every run, and what you list here is lost unless the ignore file protects it. When the CLI is generated straight
//! into a folder (`files` delivery), nothing reads the `.fernignore`: list `cli/src/commands/custom/mod.rs` in
//! `generation.ignoreFiles` of the sdk-config instead, and the generator leaves the file out of its output.
//!
//! To add a command, write it in a file of this folder and list it in `all`:
//!
//! ```ignore
//! use clap::Command;
//! use serde_json::json;
//!
//! use crate::Output;
//! use crate::custom_command::CustomCommand;
//!
//! CustomCommand::new(&[], Command::new("hello").about("Say hello"), |_client, _matches| {
//!     Box::pin(async move { Ok(Output::Json(json!({ "hello": "world" }))) })
//! })
//! ```
//!
//! `parent` names the groups the command sits in. A command of the same path as a generated one replaces it, and a group
//! that does not exist is created. `completion` and `man` cannot be replaced. `.hide_flags(&["format"])` hides global flags
//! from the help of the command, which still takes them. `.output(fields, columns)` declares the fields of the result, which
//! `--properties` may pick, and the columns of the table. In a CLI that checks credentials, `.credentials(sets)` declares
//! the ones the command needs. The page flags of a paginated command are in `crate::paging::PageArgs`.
//!
//! The command gets the client the generated commands use, with the credentials of the flags, the environment and the
//! stored login. To call the API, `use crate::Api;` and call its methods on the client, as the generated commands do.
//! The client is the typed client of the SDK crate `petstore_sdk` (the `petstore-sdk` folder, beside `cli`): call `client.<group>.<method>(...)`
//! for typed requests and typed responses, as `cli/src/api.rs` does, and use `serde_json::to_value` to print a response. The methods of
//! `Api` do the same calls and give JSON.
//! What the command returns is printed like their results, so `--format`, `--query` and the error output work on it.
//!
//! To change what commands print, or to answer for their errors, list hooks in `hooks`. A path is the words of a command,
//! where `*` stands for one word and `**` for any number:
//!
//! ```ignore
//! Hooks::new()
//!     .transform_response(&["pets", "**"], |value, _path| Ok(value))
//!     .recover_error(&["pets", "get"], |_error, _path| None)
//! ```

use crate::custom_command::CustomCommand;
use crate::hooks::Hooks;

pub fn all() -> Vec<CustomCommand> {
    vec![]
}

pub fn hooks() -> Hooks {
    Hooks::new()
}
