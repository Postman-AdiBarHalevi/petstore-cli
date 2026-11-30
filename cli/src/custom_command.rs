//! How a command written by hand joins the generated ones. The commands themselves are in `commands/custom`, which the
//! generator never overwrites.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgMatches, Command};

use crate::error::CliError;
use crate::layout::{Column, Layout};
use crate::{Client, Output};

/// What a custom command does while it runs: it ends with what the CLI prints.
pub type Pending = Pin<Box<dyn Future<Output = Result<Output, CliError>>>>;

/// A custom command gets the client the generated commands use and the matches of its own flags.
pub type Run = fn(Arc<Client>, ArgMatches) -> Pending;

/// A command written by hand.
pub struct CustomCommand {
    parent: &'static [&'static str],
    command: Command,
    hidden: &'static [&'static str],
    fields: &'static [&'static str],
    table: &'static [Column],
    credentials: Option<&'static [&'static [crate::Credential]]>,
    run: Run,
}

#[allow(dead_code)] // the commands of `commands/custom` call these, and a new CLI has none yet
impl CustomCommand {
    /// `parent` holds the groups the command sits in, as `["owners"]` for `owners count`. A group that does not exist is
    /// created. A command of the same path in the generated tree gives way.
    pub fn new(parent: &'static [&'static str], command: Command, run: Run) -> Self {
        Self {
            parent,
            command,
            hidden: &[],
            fields: &[],
            table: &[],
            credentials: None,
            run,
        }
    }

    /// Hides global flags, such as `["format", "query"]`, from the help of the command and of what is beneath it. The
    /// command still takes them. A name that is no global flag is ignored.
    pub fn hide_flags(mut self, flags: &'static [&'static str]) -> Self {
        self.hidden = flags;
        self
    }

    /// Declares what the command prints: the `fields` of its result, which `--properties` may pick and the help lists,
    /// and the `table` columns that `--format table` shows (none: the fields of the result).
    pub fn output(mut self, fields: &'static [&'static str], table: &'static [Column]) -> Self {
        self.fields = fields;
        self.table = table;
        self
    }

    /// Declares the credentials the command needs, as the sets it can use: it needs all of one set, and is stopped
    /// before anything is sent when it has none. A command that declares nothing runs with what is set.
    pub fn credentials(mut self, sets: &'static [&'static [crate::Credential]]) -> Self {
        self.credentials = Some(sets);
        self
    }
}

impl CustomCommand {
    pub async fn run(&self, client: Arc<Client>, matches: ArgMatches) -> Result<Output, CliError> {
        (self.run)(client, matches).await
    }

    /// What the command tells the printer about its result: its output fields, the ones `--properties` named, and
    /// its table columns.
    pub fn layout(&self, matches: &ArgMatches) -> Layout {
        let properties = matches
            .try_get_many::<String>("properties")
            .ok()
            .flatten()
            .map(|values| values.cloned().collect())
            .unwrap_or_default();
        Layout {
            fields: self.fields,
            properties,
            table: self.table,
        }
    }

    /// The credentials to take from the stored login: the ones the command declares, or any of them.
    pub fn stored_for(&self) -> &'static [&'static [crate::Credential]] {
        self.credentials.unwrap_or(&[crate::Credential::ALL])
    }

    /// The sets of which the command needs one: none for a command that declared nothing.
    pub fn required(&self) -> &'static [&'static [crate::Credential]] {
        self.credentials.unwrap_or(&[])
    }

    /// The command as the tree has it: with a hidden copy of each global flag it hides, and with `--properties` when it
    /// declares output fields. Clap gives a command the visible global flag only when it has no flag of that name, so the
    /// copy stops it, and it is global itself, so it hides the flag beneath too.
    fn prepared(&self, cli: &Command) -> Command {
        let command = cli
            .get_arguments()
            .filter(|arg| arg.is_global_set() && self.hidden.contains(&arg.get_id().as_str()))
            .filter(|arg| {
                self.command
                    .get_arguments()
                    .all(|own| own.get_id() != arg.get_id())
            })
            .fold(self.command.clone(), |command, arg| {
                command.arg(arg.clone().hide(true))
            });
        self.with_properties(command)
    }

    fn with_properties(&self, command: Command) -> Command {
        if self.fields.is_empty()
            || command
                .get_arguments()
                .any(|arg| arg.get_id() == "properties")
        {
            return command;
        }
        let listing = format!("Output fields:\n  {}", self.fields.join("  "));
        let help = match command.get_after_help() {
            Some(existing) => format!("{existing}\n\n{listing}"),
            None => listing,
        };
        command.after_help(help).arg(
            Arg::new("properties")
                .long("properties")
                .value_name("FIELDS")
                .value_delimiter(',')
                .value_parser(PossibleValuesParser::new(self.fields.iter().copied()))
                .hide_possible_values(true)
                .help("Fields to print, comma-separated (see the output fields)"),
        )
    }

    fn is_at(&self, path: &[String]) -> bool {
        path.len() == self.parent.len() + 1
            && path
                .iter()
                .zip(self.parent)
                .all(|(word, group)| word == group)
            && path
                .last()
                .is_some_and(|word| word == self.command.get_name())
    }
}

/// Adds the custom commands to the tree of the CLI.
pub fn graft(cli: Command, custom: &[CustomCommand]) -> Command {
    custom.iter().fold(cli, |cli, custom| {
        let command = custom.prepared(&cli);
        insert(cli, custom.parent, command)
    })
}

fn insert(group: Command, parent: &[&'static str], command: Command) -> Command {
    let Some((name, rest)) = parent.split_first() else {
        return replace(group, command);
    };
    if group.find_subcommand(name).is_some() {
        return group.mut_subcommand(*name, |child| insert(child, rest, command));
    }
    let created = Command::new(*name)
        .subcommand_required(true)
        .arg_required_else_help(true);
    group.subcommand(insert(created, rest, command))
}

fn replace(group: Command, command: Command) -> Command {
    let name = command.get_name().to_string();
    if group.find_subcommand(&name).is_some() {
        group.mut_subcommand(name, |_| command)
    } else {
        group.subcommand(command)
    }
}

/// The words of the command a line names, and the custom command among them, if any.
pub struct Chosen<'a> {
    pub path: Vec<String>,
    pub custom: Option<(&'a CustomCommand, ArgMatches)>,
}

/// Reads which command the arguments name. For a custom command, the matches of its own flags come with it and the first
/// word of its path is taken out of `matches`, so that the parser of the generated commands does not look for a command
/// of its own there.
pub fn take<'a>(custom: &'a [CustomCommand], matches: &mut ArgMatches) -> Chosen<'a> {
    let mut path: Vec<String> = Vec::new();
    let mut found = None;
    let mut level = &*matches;
    while let Some((name, next)) = level.subcommand() {
        path.push(name.to_string());
        level = next;
        if found.is_none() {
            found = custom
                .iter()
                .find(|candidate| candidate.is_at(&path))
                .map(|candidate| (candidate, next.clone()));
        }
    }
    if found.is_some() {
        matches.remove_subcommand();
    }
    Chosen {
        path,
        custom: found,
    }
}
