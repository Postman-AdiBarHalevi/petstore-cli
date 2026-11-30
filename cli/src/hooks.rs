//! Hooks written by hand for the commands of the CLI, listed in `hooks()` of `commands/custom`. A hook is addressed by
//! the words of a command, where `*` stands for one word and `**` for any number of them (none too).

use serde_json::Value;

use crate::error::CliError;
use crate::Output;

/// Changes the JSON a command prints. It gets the words of the command it runs for.
pub type Transform = fn(Value, &[String]) -> Result<Value, CliError>;

/// Looks at the error of a command. `Some(value)` is printed instead of the error, `None` leaves the error as it is.
pub type Recover = fn(&CliError, &[String]) -> Option<Value>;

type Path = Vec<&'static str>;

#[derive(Default)]
pub struct Hooks {
    transform: Vec<(Path, Transform)>,
    recover: Vec<(Path, Recover)>,
}

#[allow(dead_code)] // the hooks of `commands/custom` call these, and a new CLI has none yet
impl Hooks {
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs `hook` on the JSON of each command at `path`, in the order the hooks were added.
    pub fn transform_response(mut self, path: &[&'static str], hook: Transform) -> Self {
        self.transform.push((path.to_vec(), hook));
        self
    }

    /// Asks `hook` about the error of each command at `path`. The first hook that answers with a value wins.
    pub fn recover_error(mut self, path: &[&'static str], hook: Recover) -> Self {
        self.recover.push((path.to_vec(), hook));
        self
    }
}

impl Hooks {
    /// Refuses a hook whose path no command of the CLI has, as a mistyped word would never run it.
    pub fn validate(&self, cli: &clap::Command) -> Result<(), CliError> {
        let leaves = leaf_paths(cli, &mut Vec::new());
        let paths = self
            .transform
            .iter()
            .map(|(path, _)| path)
            .chain(self.recover.iter().map(|(path, _)| path));
        let unmatched: Vec<String> = paths
            .filter(|path| !leaves.iter().any(|leaf| matches(path, leaf)))
            .map(|path| format!("the hook for \"{}\" matches no command", path.join(" ")))
            .collect();
        if unmatched.is_empty() {
            Ok(())
        } else {
            Err(CliError::Validation(unmatched.join("; ")))
        }
    }

    pub fn transform(&self, output: Output, path: &[String]) -> Result<Output, CliError> {
        let value = match output.into_json() {
            Ok(value) => value,
            Err(other) => return Ok(other),
        };
        self.transform
            .iter()
            .filter(|(pattern, _)| matches(pattern, path))
            .try_fold(value, |value, (_, hook)| hook(value, path))
            .map(Output::Json)
    }

    pub fn recover(&self, error: CliError, path: &[String]) -> Result<Output, CliError> {
        let recovered = self
            .recover
            .iter()
            .filter(|(pattern, _)| matches(pattern, path))
            .find_map(|(_, hook)| hook(&error, path));
        recovered.map(Output::Json).ok_or(error)
    }
}

fn matches(pattern: &[&str], path: &[String]) -> bool {
    match (pattern.split_first(), path.split_first()) {
        (None, None) => true,
        (Some((&"**", rest)), _) => {
            matches(rest, path)
                || path
                    .split_first()
                    .is_some_and(|(_, tail)| matches(pattern, tail))
        }
        (Some((&"*", rest)), Some((_, tail))) => matches(rest, tail),
        (Some((word, rest)), Some((first, tail))) => *word == first.as_str() && matches(rest, tail),
        _ => false,
    }
}

fn leaf_paths(command: &clap::Command, prefix: &mut Vec<String>) -> Vec<Vec<String>> {
    if command.get_subcommands().next().is_none() {
        return vec![prefix.clone()];
    }
    let mut paths = Vec::new();
    for sub in command.get_subcommands() {
        prefix.push(sub.get_name().to_string());
        paths.extend(leaf_paths(sub, prefix));
        prefix.pop();
    }
    paths
}
