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
//! To take typed flags, derive a clap struct and use `CustomCommand::typed::<Args>(parent, Command::new("hello"), |_client, args| ...)`:
//! the handler gets the parsed struct, and every option below works on it as well.
//!
//! `parent` names the groups the command sits in. A command of the same path as a generated one replaces it, and a group
//! that does not exist is created. `completion` and `man` cannot be replaced. `.flags(Flags::new()...)` says what the command does
//! with the global flags: `.off(&["profile"])` turns flags off for it (the CLI forgets what they were given, and the command may declare
//! a flag of its own with the same long name and another id, such as `Arg::new("profile_name").long("profile")`), and `.hidden(&["format"])` hides flags from its help, which still takes them. A flag it does
//! not list works as it does for every command, and so does a flag added later. The global flags are `base-url`, `token`, `api-key`, `format`, `human`, `quiet`, `query`, `user-agent-suffix`, `credentials`.
//! `.output(fields, columns)` declares the fields of the result, which `--properties` may pick, and the columns of the table.
//! In a CLI that checks credentials, `Flags::needs(sets)` declares the credentials the command needs. The page flags of a
//! paginated command are in `crate::paging::PageArgs`.
//!
//! The command gets the client the generated commands use, with the credentials of the flags, the environment and the
//! stored login. To call the API, `use crate::Api;` and call its methods on the client, as the generated commands do.
//! The client is the typed client of the SDK crate `petstore_sdk` (the `petstore-sdk` folder, beside `cli`): call `client.<group>.<method>(...)`
//! for typed requests and typed responses, as `cli/src/api.rs` does, and use `serde_json::to_value` to print a response. The methods of
//! `Api` do the same calls and give JSON.
//! What the command returns is printed like their results, so `--format`, `--query` and the error output work on it.
//!
//! To change a generated command without replacing it, list a `CommandEdit` in `edits`. Its path is the words of the command,
//! where `*` stands for one word and `**` for any number. A path that no command has is refused when the CLI starts:
//!
//! ```ignore
//! CommandEdit::new(&["pets", "get-pet"]).rename("fetch")      // the old name stays as an alias
//! CommandEdit::new(&["pets", "list"]).alias("ls")             // another name, not listed in help
//! CommandEdit::new(&["pets", "list"]).describe("Show pets")   // the text help shows
//! CommandEdit::new(&["pets", "internal"]).hide()              // out of help and completions, still runs
//! CommandEdit::new(&["pets", "**"]).label(Label::Preview, None)
//! CommandEdit::new(&["pets", "old"]).label(Label::Deprecated, Some("use `pets fetch`"))
//! ```
//!
//! A label puts `[PREVIEW]` or `[DEPRECATED]` in front of the help text, and running the command prints a warning on
//! standard error. Return `false` from `preview_warnings` to turn the warnings off. Hooks and `--debug` use the new name
//! of a renamed command, and the old one is not matched.
//!
//! To change the command line before the parser reads it, for example to run the command an old name moved to, list a hook in
//! `hooks()` with `Hooks::new().rewrite_args(|cli, args| ...)`. It answers `None` to leave the arguments alone, or the arguments
//! to parse instead with a notice for standard error (`router::Rewritten`); `router::words(args)` finds the words typed.
//! What the hook knows about old names, dates or colons is yours: the generator has no such rule.
//!
//! To write the errors of the CLI your own way, list `Hooks::new().format_error(|error| ...)`. It gets what the CLI knows of the
//! error (`error::ErrorReport`: the kind, message, status, missing flags, exit code) and answers `None` to leave the error as it is,
//! or `error::Formatted` with the JSON for standard error, the text for a person and the exit code; a part left unset stays as it is.
//!
//! To end the run your own way when a signal arrives, for example Ctrl+C, list `Hooks::new().on_signal(&[Signal::Interrupt], |report| ...)`
//! with a plain function (`fn(&error::SignalReport) -> Option<error::Ended>`): it runs on a thread of its own while the command may
//! wait for a key. It gets the signal and the HTTP method of the request that is on its way, if there is one, so that it can say a
//! run was stopped before anything was sent, or that a write may have been done. It answers the text for standard error, the
//! JSON and the exit code, or `None` to end the run as the signal does without the CLI (128 plus its number). A signal that no hook
//! names is not caught. To stop a run from a command, for example when a person declines a question, return
//! `CliError::Cancelled("...")`: the hook for the errors sees it as the kind `cancelled`.
//!
//! To have Tab offer a command that is not in the tree yet, for example a feature downloaded on first use, return a stub
//! of it from `completion_stubs`: a `Command` with its subcommands. A stub never runs, and one named like a command of the
//! tree is ignored.
//!
//! To change what commands print, or to answer for their errors, list hooks in `hooks`. A path is the words of a command,
//! where `*` stands for one word and `**` for any number:
//!
//! ```ignore
//! Hooks::new()
//!     .transform_response(&["pets", "**"], |value, _path| Ok(value))
//!     .recover_error(&["pets", "get"], |_error, _path| None)
//! ```
//!
//! Some features run by themselves around a command. `Hooks::restrict` limits one of them to the commands you list, with the
//! same paths, and an empty list turns it off. A path that no command has is refused when the CLI starts. Today the feature is
//! `Feature::CompletionOffer`, the question on the first run that offers to turn tab completion on. A command can still ask
//! it at a moment of its own by calling `completion_setup::offer()`:
//!
//! ```ignore
//! Hooks::new().restrict(Feature::CompletionOffer, &[&["login"]])
//! ```
//!
//! A hook may capture values. To call the API from a hook, use `transform_response_async` or `recover_error_async`, which
//! also get the client and return a future: `|client, value, path| async move { Ok(value) }`. The handler of a custom
//! command may capture values as well.

use clap::Command;

use crate::custom_command::{CommandEdit, CustomCommand};
use crate::hooks::Hooks;

pub fn all() -> Vec<CustomCommand> {
    vec![]
}

pub fn hooks() -> Hooks {
    Hooks::new()
}

pub fn edits() -> Vec<CommandEdit> {
    vec![]
}

/// Commands that only the completion offers, as stubs. Return nothing when every command is in the tree.
pub fn completion_stubs() -> Vec<Command> {
    vec![]
}

/// Whether a command labelled `preview` or `deprecated` warns on standard error when it runs.
pub fn preview_warnings() -> bool {
    true
}
