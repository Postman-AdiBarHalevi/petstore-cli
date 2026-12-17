//! The router reads the command line before clap does and lets the hooks of the owner rewrite it. It rewrites nothing itself:
//! a CLI whose owner lists no `rewrite_args` hook parses the command line as it was typed.
//!
//! The owner lists a hook in `hooks()` of `commands/custom`. It gets the command tree and the arguments, and answers `None` to
//! leave them alone, or the arguments to parse instead, with a notice for standard error when there is one:
//!
//! ```ignore
//! Hooks::new().rewrite_args(|cli, args| {
//!     let typed = router::words(args);
//!     // ... find an old command path, put the command it moved to in its place ...
//!     None
//! })
//! ```
//!
//! The hooks run in the order they were listed, each on the arguments the one before answered. Help and completion are built
//! from the command tree, so a path that only a hook knows is not offered by either, and a request for completions is
//! answered on the line as the shell sent it: no hook runs and no notice is printed.
//!
//! A hook cannot add `--dry-run` to a line that did not have it: the proxies of a dry run are set aside before the hooks
//! run, so such a line is refused.

use std::ffi::OsString;

use clap::Command;

use crate::builtin::{completing, positionals};
use crate::dry_run;
use crate::error::CliError;
use crate::hooks::Hooks;

/// What a `rewrite_args` hook answers: the arguments to parse, and a notice for standard error.
pub struct Rewritten {
    pub args: Vec<OsString>,
    pub notice: Option<String>,
}

/// The arguments the CLI parses, after the `rewrite_args` hooks of the owner. Their notices go to standard error. A request
/// for completions comes back as it was, and so does a line the hooks give a `--dry-run` it did not have: that is an error.
pub fn apply(hooks: &Hooks, cli: &Command, args: Vec<OsString>) -> Result<Vec<OsString>, CliError> {
    if completing() {
        return Ok(args);
    }
    let dry = dry_run::asked(args.iter().cloned());
    let (args, notices) = run(hooks, cli, args);
    if !dry && dry_run::asked(args.iter().cloned()) {
        return Err(CliError::Validation(
            "a `rewrite_args` hook added `--dry-run`, which hooks cannot do: the proxies of a dry run are set aside before they run".to_string(),
        ));
    }
    for notice in notices {
        eprintln!("{notice}");
    }
    Ok(args)
}

fn run(hooks: &Hooks, cli: &Command, mut args: Vec<OsString>) -> (Vec<OsString>, Vec<String>) {
    let mut notices = Vec::new();
    for rewrite in hooks.rewriters() {
        if let Some(done) = rewrite(cli, &args) {
            notices.extend(done.notice);
            args = done.args;
        }
    }
    (args, notices)
}

/// The words of the arguments that are not flags or the values of flags, each with its place in `args`. The words after `--`
/// are left out.
#[allow(dead_code)] // for the `rewrite_args` hooks of the owner
pub fn words(args: &[OsString]) -> Vec<(usize, String)> {
    let end = args
        .iter()
        .position(|arg| arg == "--")
        .unwrap_or(args.len());
    let typed: Vec<String> = args[..end]
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    positionals(&typed)
        .into_iter()
        .map(|(place, word)| (place, word.to_string()))
        .collect()
}
