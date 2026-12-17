//! How a command written by hand joins the generated ones. The commands themselves are in `commands/custom`, which the
//! generator never overwrites.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgMatches, Args, Command, FromArgMatches};

use crate::error::CliError;
use crate::hooks::matches;
use crate::layout::{Column, Layout};
use crate::{Client, Output};

/// What a custom command does while it runs: it ends with what the CLI prints.
pub type Pending = Pin<Box<dyn Future<Output = Result<Output, CliError>>>>;

/// The plain handler of earlier versions. A fn pointer is accepted wherever a closure is, so existing code keeps working.
#[allow(dead_code)]
pub type Run = fn(Arc<Client>, ArgMatches) -> Pending;

/// The plain handler of earlier versions, with typed flags.
#[allow(dead_code)]
pub type TypedRun<A> = fn(Arc<Client>, A) -> Pending;

/// What a command written by hand does with the global flags. A flag it does not list works as it does for every command, so
/// a flag the generator adds later is on for it too.
#[derive(Clone, Copy)]
pub struct Flags {
    off: &'static [&'static str],
    hidden: &'static [&'static str],
    needs: Option<&'static [&'static [crate::Credential]]>,
}

#[allow(dead_code)] // the commands of `commands/custom` call these, and a new CLI has none yet
impl Flags {
    pub const fn new() -> Self {
        Self {
            off: &[],
            hidden: &[],
            needs: None,
        }
    }

    /// Turns global flags off for the command, as `["profile", "format"]`: the CLI forgets what they were given, so that
    /// nothing uses them, and a line that types one is refused unless the command declares a flag of its own with the same long
    /// name. Give that flag another id than the global flag's, as `Arg::new("profile_name").long("profile")`. These may
    /// be named: `base-url`, `token`, `api-key`, `format`, `human`, `quiet`, `query`, `user-agent-suffix`, `credentials`. `credentials` stands for every credential flag and the stored login.
    pub const fn off(mut self, flags: &'static [&'static str]) -> Self {
        self.off = flags;
        self
    }

    /// Hides global flags, such as `["format", "query"]`, from the help of the command and of what is beneath it. The command
    /// still takes them. It takes the names `off` takes (`base-url`, not `base_url`). A name that is no global flag is ignored.
    pub const fn hidden(mut self, flags: &'static [&'static str]) -> Self {
        self.hidden = flags;
        self
    }

    /// Declares the credentials the command needs, as the sets it can use: it needs all of one set, and is stopped
    /// before anything is sent when it has none. A command that declares nothing runs with what is set.
    pub const fn needs(mut self, sets: &'static [&'static [crate::Credential]]) -> Self {
        self.needs = Some(sets);
        self
    }
}

/// The ids of the flags that the names stand for, each by its flag name or by the name of its group.
fn ids_named<'a>(names: &'a [&'a str]) -> impl Iterator<Item = &'static str> + 'a {
    OFF_FLAGS
        .iter()
        .filter(move |(flag, _, group)| {
            names.contains(flag) || (!group.is_empty() && names.contains(group))
        })
        .map(|(_, id, _)| *id)
}

fn is_flag_name(name: &str) -> bool {
    OFF_FLAGS
        .iter()
        .any(|(flag, _, group)| *flag == name || (!group.is_empty() && *group == name))
}

/// Every global flag a command may turn off: the flag, the id clap gives it, and the group it belongs to.
const OFF_FLAGS: &[(&str, &str, &str)] = &[
    ("base-url", "base_url", ""),
    ("token", "token", "credentials"),
    ("api-key", "api_key", "credentials"),
    ("format", "format", ""),
    ("human", "human", ""),
    ("quiet", "quiet", ""),
    ("query", "query", ""),
    ("user-agent-suffix", "user_agent_suffix", ""),
];

/// A command written by hand.
pub struct CustomCommand {
    parent: &'static [&'static str],
    command: Command,
    flags: Flags,
    fields: &'static [&'static str],
    table: &'static [Column],
    run: Box<dyn Fn(Arc<Client>, ArgMatches) -> Pending>,
}

#[allow(dead_code)] // the commands of `commands/custom` call these, and a new CLI has none yet
impl CustomCommand {
    /// `parent` holds the groups the command sits in, as `["owners"]` for `owners count`. A group that does not exist is
    /// created. A command of the same path in the generated tree gives way. The handler gets the client the generated commands
    /// use and the matches of its own flags, and may capture values from its surroundings.
    pub fn new(
        parent: &'static [&'static str],
        command: Command,
        run: impl Fn(Arc<Client>, ArgMatches) -> Pending + 'static,
    ) -> Self {
        Self {
            parent,
            command,
            flags: Flags::new(),
            fields: &[],
            table: &[],
            run: Box::new(run),
        }
    }

    /// Like `new`, with the flags declared by a clap-derive struct `A`: its arguments are added to `command`, and the
    /// handler gets the parsed `A`. A bad value is refused like the value of any other flag.
    pub fn typed<A: Args + FromArgMatches + 'static>(
        parent: &'static [&'static str],
        command: Command,
        run: impl Fn(Arc<Client>, A) -> Pending + 'static,
    ) -> Self {
        let mut custom = Self::new(parent, A::augment_args(command), |_, _| {
            unreachable!("a typed command sets its own handler")
        });
        custom.run = Box::new(move |client, matches| match parse::<A>(&matches) {
            Ok(args) => run(client, args),
            Err(error) => Box::pin(std::future::ready(Err(error))),
        });
        custom
    }

    /// Says what the command does with the global flags: which it turns off, which it hides, and the credentials it needs.
    pub fn flags(mut self, flags: Flags) -> Self {
        self.flags = flags;
        self
    }

    /// Declares what the command prints: the `fields` of its result, which `--properties` may pick and the help lists,
    /// and the `table` columns that `--format table` shows (none: the fields of the result).
    pub fn output(mut self, fields: &'static [&'static str], table: &'static [Column]) -> Self {
        self.fields = fields;
        self.table = table;
        self
    }
}

/// Reads the struct of a typed command from its matches. Clap has refused a bad value by now, so a failure here is a
/// struct that does not fit the flags: it is reported like any other bad flag.
fn parse<A: FromArgMatches>(matches: &ArgMatches) -> Result<A, CliError> {
    A::from_arg_matches(matches).map_err(|error| CliError::Validation(error.to_string()))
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

    /// Whether the command, or a command beneath it, declares a flag of its own with this long name (`--format`).
    pub fn declares(&self, flag: &str) -> bool {
        declares(&self.command, flag.trim_start_matches("--"))
    }

    /// The flags the command turns off, as it names them.
    pub fn off_flags(&self) -> &'static [&'static str] {
        self.flags.off
    }

    /// The credentials to take from the stored login: the ones the command needs, any of them, or none when the
    /// command turns the credentials off.
    pub fn stored_for(&self) -> &'static [&'static [crate::Credential]] {
        if self.flags.off.contains(&"credentials") {
            return &[];
        }
        self.flags.needs.unwrap_or(&[crate::Credential::ALL])
    }

    /// The sets of which the command needs one: none for a command that declared nothing.
    pub fn required(&self) -> &'static [&'static [crate::Credential]] {
        self.flags.needs.unwrap_or(&[])
    }

    /// The command as the tree has it: with a hidden copy of each global flag it hides, and with `--properties` when it
    /// declares output fields. Clap gives a command the visible global flag only when it has no flag of that name, so the
    /// copy stops it, and it is global itself, so it hides the flag beneath too.
    fn prepared(&self, cli: &Command) -> Command {
        let hidden: Vec<&str> = self.hidden_ids().chain(self.off_ids()).collect();
        let own: Vec<&str> = OFF_FLAGS
            .iter()
            .filter(|(flag, id, _)| self.off_ids().any(|off| off == *id) && self.declares(flag))
            .map(|(_, id, _)| *id)
            .collect();
        let base = release_shorts(cli, self.command.clone(), &hidden, &own);
        let command = cli
            .get_arguments()
            .filter(|arg| arg.is_global_set() && hidden.contains(&arg.get_id().as_str()))
            .filter(|arg| {
                base.get_arguments()
                    .all(|taken| taken.get_id() != arg.get_id())
            })
            .fold(base.clone(), |command, arg| {
                command.arg(placeholder(arg, true, &own))
            });
        self.with_properties(command)
    }

    /// The ids of the global flags the command hides, which it names as it names the ones it turns off. A name that is no
    /// flag name is taken as an id.
    fn hidden_ids(&self) -> impl Iterator<Item = &'static str> + '_ {
        let others = self
            .flags
            .hidden
            .iter()
            .copied()
            .filter(|name| !is_flag_name(name));
        ids_named(self.flags.hidden).chain(others)
    }

    /// The ids of the global flags the command turns off.
    fn off_ids(&self) -> impl Iterator<Item = &'static str> + 'static {
        ids_named(self.flags.off)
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

/// Lets the command own a short flag that a global flag uses. Clap refuses two flags with one short form, so the command
/// gets a copy of the global flag without it: the copy is global too, so it holds beneath the command as well, and the long
/// form still works there. A flag that is hidden, at the root or by the command, stays hidden.
fn release_shorts(cli: &Command, command: Command, hidden: &[&str], own: &[&str]) -> Command {
    let mut taken = Vec::new();
    collect_shorts(&command, &mut taken);
    cli.get_arguments()
        .filter(|arg| {
            arg.is_global_set() && arg.get_short().is_some_and(|short| taken.contains(&short))
        })
        .filter(|arg| {
            command
                .get_arguments()
                .all(|own| own.get_id() != arg.get_id())
        })
        .fold(command.clone(), |command, arg| {
            let hide = arg.is_hide_set() || hidden.contains(&arg.get_id().as_str());
            command.arg(placeholder(&arg.clone().short(None::<char>), hide, own))
        })
}

/// The copy of a global flag that a command carries: it keeps the id, so that clap does not add the flag itself beneath the command,
/// and it gets a long name nobody types when the command declares a flag of its own with the real one, so that the two do not
/// clash and no value is copied from one to the other.
fn placeholder(arg: &Arg, hide: bool, own: &[&str]) -> Arg {
    let copy = arg.clone().hide(hide);
    if own.contains(&arg.get_id().as_str()) {
        let unused: &'static str =
            Box::leak(format!("{}-turned-off", arg.get_id()).into_boxed_str());
        copy.long(unused).short(None::<char>)
    } else {
        copy
    }
}

fn collect_shorts(command: &Command, taken: &mut Vec<char>) {
    taken.extend(
        command
            .get_arguments()
            .filter(|arg| !arg.is_global_set())
            .filter_map(|arg| arg.get_short()),
    );
    command
        .get_subcommands()
        .for_each(|child| collect_shorts(child, taken));
}

/// The words of each custom command, as `owners count`.
pub fn paths(custom: &[CustomCommand]) -> Vec<String> {
    custom
        .iter()
        .map(|custom| {
            custom
                .parent
                .iter()
                .copied()
                .chain([custom.command.get_name()])
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

/// Refuses a command that turns off a flag the CLI does not have, or one that must stay on.
pub fn check_flags(custom: &[CustomCommand]) -> Result<(), CliError> {
    for command in custom {
        for flag in command.flags.off {
            let known = OFF_FLAGS
                .iter()
                .any(|(name, _, group)| name == flag || (!group.is_empty() && group == flag));
            if !known {
                return Err(CliError::Validation(format!(
                    "the custom command `{}` turns off `{flag}`, which is not a global flag it may turn off",
                    command.command.get_name()
                )));
            }
            for id in ids_named(std::slice::from_ref(flag)) {
                if has_id(&command.command, id) {
                    return Err(CliError::Validation(format!(
                        "the custom command `{}` declares a flag or an argument with the id `{id}`, which the global flag `{flag}` has: give it another id",
                        command.command.get_name()
                    )));
                }
            }
        }
        if command.flags.needs.is_some_and(|sets| !sets.is_empty())
            && command.flags.off.contains(&"credentials")
        {
            return Err(CliError::Validation(format!(
                "the custom command `{}` needs credentials and turns them off",
                command.command.get_name()
            )));
        }
    }
    Ok(())
}

fn declares(command: &Command, flag: &str) -> bool {
    declared_id(command, flag).is_some()
}

/// Whether the command, or one beneath it, has an argument of its own with this id, flag or positional.
fn has_id(command: &Command, id: &str) -> bool {
    command
        .get_arguments()
        .any(|arg| !arg.is_global_set() && arg.get_id() == id)
        || command.get_subcommands().any(|child| has_id(child, id))
}

/// The id of a flag that the command, or one beneath it, declares with this long name.
fn declared_id(command: &Command, flag: &str) -> Option<String> {
    command
        .get_arguments()
        .find(|arg| !arg.is_global_set() && arg.get_long() == Some(flag))
        .map(|arg| arg.get_id().to_string())
        .or_else(|| {
            command
                .get_subcommands()
                .find_map(|child| declared_id(child, flag))
        })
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
    /// The words of the command as hooks, `--debug` and warnings know it: renamed.
    pub path: Vec<String>,
    /// The words the generator gave the command, which global settings and the operation tables are keyed by.
    pub original: Vec<String>,
    warn: bool,
    /// What to tell on standard error before the command runs: it is labelled `preview` or `deprecated`.
    pub warning: Option<String>,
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
        original: path.clone(),
        path,
        warning: None,
        warn: false,
        custom: found,
    }
}

/// The stage a command is labelled with. Help shows it as a badge, and running the command warns on standard error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    Preview,
    Deprecated,
}

impl Label {
    fn badge(self) -> &'static str {
        match self {
            Label::Preview => "[PREVIEW]",
            Label::Deprecated => "[DEPRECATED]",
        }
    }
}

/// A change to a generated command, found by its path: the words of the command as the generator names them, where `*`
/// stands for one word and `**` for any number, as in a hook. A path that matches no command is refused at startup.
pub struct CommandEdit {
    path: &'static [&'static str],
    rename: Option<&'static str>,
    aliases: Vec<&'static str>,
    describe: Option<&'static str>,
    long: Option<&'static str>,
    examples: Option<&'static str>,
    template: Option<&'static str>,
    hide: bool,
    label: Option<(Label, Option<&'static str>)>,
}

#[allow(dead_code)] // the `edits` of `commands/custom` call these, and a new CLI has none yet
impl CommandEdit {
    pub fn new(path: &'static [&'static str]) -> Self {
        Self {
            path,
            rename: None,
            aliases: Vec::new(),
            describe: None,
            long: None,
            examples: None,
            template: None,
            hide: false,
            label: None,
        }
    }

    /// Gives the command another name. The old name stays as an alias, and hooks and `--debug` see the new one. The path
    /// must name one command: no `*` and no `**`.
    pub fn rename(mut self, name: &'static str) -> Self {
        self.rename = Some(name);
        self
    }

    /// Adds a name the command also answers to, which help does not list.
    pub fn alias(mut self, name: &'static str) -> Self {
        self.aliases.push(name);
        self
    }

    /// Replaces the text that help shows for the command.
    pub fn describe(mut self, text: &'static str) -> Self {
        self.describe = Some(text);
        self
    }

    /// Replaces the longer text that `--help` shows for the command (with the badge of its label, if it has one), where `-h`
    /// shows the description. The built-in commands
    /// print the same help for both, so use `describe` for them.
    pub fn long_description(mut self, text: &'static str) -> Self {
        self.long = Some(text);
        self
    }

    /// Gives the command its own examples. On a built-in command, `text` replaces the text after the options in help. On a
    /// generated or custom command it goes before what is there (the output fields and the link to the docs), which stay. Write
    /// the heading in `text` too.
    pub fn examples(mut self, text: &'static str) -> Self {
        self.examples = Some(text);
        self
    }

    /// Sets the layout of the help screen of the command, for example `"{about}{after-help}"` to leave out the usage and
    /// the options (clap puts a blank line before `{after-help}`). The words in braces are those of clap: `{about}`, `{usage}`,
    /// `{all-args}`, `{after-help}` and the others.
    pub fn help_template(mut self, template: &'static str) -> Self {
        self.template = Some(template);
        self
    }

    /// Leaves the command out of help and completions. It still runs.
    pub fn hide(mut self) -> Self {
        self.hide = true;
        self
    }

    /// Marks the command `preview` or `deprecated`: help shows the badge, and running it warns on standard error, with
    /// the message when there is one, unless `preview_warnings` turns that off.
    pub fn label(mut self, label: Label, message: Option<&'static str>) -> Self {
        self.label = Some((label, message));
        self
    }

    fn applies_to(&self, path: &[String]) -> bool {
        matches(self.path, path)
    }

    fn apply(&self, command: Command, display: bool) -> Command {
        let old = command.get_name().to_string();
        let mut command = self
            .aliases
            .iter()
            .fold(command, |command, alias| command.alias(*alias));
        if display && self.hide {
            command = command.hide(true);
        }
        match self.rename {
            Some(name) if name != old && display => {
                let old: &'static str = Box::leak(old.into_boxed_str());
                command.name(name).visible_alias(old)
            }
            Some(name) if name != old => command.alias(name),
            _ => command,
        }
    }

    fn warning(&self, path: &[String]) -> Option<String> {
        let (label, message) = self.label?;
        let what = match label {
            Label::Preview => "is a preview and may change",
            Label::Deprecated => "is deprecated",
        };
        let text = message
            .map(|message| format!(": {message}"))
            .unwrap_or_default();
        Some(format!("warning: \"{}\" {what}{text}", path.join(" ")))
    }
}

/// Applies the edits to the tree: the commands with their new names, texts and labels. Refuses an edit whose path matches no
/// command, a rename that names more than one command, and a name that two commands of a group would share.
pub fn apply_edits(cli: Command, edits: &[CommandEdit]) -> Result<Command, CliError> {
    let mut known = Vec::new();
    collect_paths(&cli, &mut Vec::new(), &mut known);
    let builtins = builtin_names();
    let owned = |name: &str| known.iter().any(|path| path.len() == 1 && path[0] == name);
    let on_builtin = |edit: &CommandEdit| {
        edit.path.len() == 1
            && builtins.iter().any(|name| name == edit.path[0])
            && !owned(edit.path[0])
    };
    let mut problems: Vec<String> = edits
        .iter()
        .filter(|edit| !known.iter().any(|path| edit.applies_to(path)) && !on_builtin(edit))
        .map(|edit| {
            format!(
                "the edit for \"{}\" matches no command",
                edit.path.join(" ")
            )
        })
        .collect();
    problems.extend(
        edits
            .iter()
            .filter(|edit| {
                on_builtin(edit)
                    && (edit.rename.is_some()
                        || !edit.aliases.is_empty()
                        || edit.hide
                        || edit.label.is_some())
            })
            .map(|edit| {
                format!(
                    "the built-in command \"{}\" can change only its texts",
                    edit.path[0]
                )
            }),
    );
    problems.extend(
        edits
            .iter()
            .filter(|edit| {
                edit.rename.is_some() && edit.path.iter().any(|word| word.starts_with('*'))
            })
            .map(|edit| {
                format!(
                    "the rename of \"{}\" must name one command",
                    edit.path.join(" ")
                )
            }),
    );
    if !problems.is_empty() {
        return Err(CliError::Validation(problems.join("; ")));
    }
    let edited = edit_tree(cli, &mut Vec::new(), edits, true);
    let mut shared = Vec::new();
    find_shared_names(&edited, &mut Vec::new(), &mut shared);
    if shared.is_empty() {
        Ok(edited)
    } else {
        Err(CliError::Validation(shared.join("; ")))
    }
}

/// The names of the built-in commands, such as `completion` and `man`, which `builtin::add` puts at the root after the edits.
fn builtin_names() -> Vec<String> {
    crate::builtin::add(Command::new("probe"))
        .get_subcommands()
        .map(|sub| sub.get_name().to_string())
        .collect()
}

/// Applies the text edits whose path is the plain name of a built-in command, `&["completion"]` for one. A path with `*` or
/// `**` never reaches them, and neither does a name that a command of `generated` (the tree before `builtin::add`, whose
/// edits are applied already) has taken. Call it on the tree that `builtin::add` returned.
pub fn edit_builtins(command: Command, generated: &Command, edits: &[CommandEdit]) -> Command {
    builtin_names()
        .into_iter()
        .filter(|name| generated.find_subcommand(name).is_none())
        .fold(command, |command, name| {
            let matching: Vec<&CommandEdit> = edits
                .iter()
                .filter(|edit| edit.path.len() == 1 && edit.path[0] == name)
                .collect();
            if matching.is_empty() {
                command
            } else {
                command.mut_subcommand(name, |sub| present(sub, &matching, true))
            }
        })
}

/// The tree that clap parses: every command keeps the name the generated code knows, and takes the new names as aliases,
/// so that the matches name the same commands as before the edits.
pub fn parse_form(cli: Command, edits: &[CommandEdit]) -> Command {
    edit_tree(cli, &mut Vec::new(), edits, false)
}

/// The words of `original` with the new names the edits give them. When edits rename the same command more than once, the last wins.
pub fn renamed(edits: &[CommandEdit], original: &[String]) -> Vec<String> {
    original
        .iter()
        .enumerate()
        .map(|(index, word)| {
            let prefix = &original[..=index];
            edits
                .iter()
                .rev()
                .filter(|edit| edit.applies_to(prefix))
                .find_map(|edit| edit.rename)
                .map_or_else(|| word.clone(), str::to_string)
        })
        .collect()
}

/// Gives `chosen` the new words of its path, and the warning of a command that is labelled, unless `warnings` is off. When edits
/// label the same command more than once, the last wins, as it does in help.
pub fn resolve(edits: &[CommandEdit], warnings: bool, chosen: &mut Chosen) {
    chosen.warn = warnings;
    chosen.path = renamed(edits, &chosen.original);
    chosen.warning = None;
    if warnings {
        let original = &chosen.original;
        chosen.warning = edits
            .iter()
            .rev()
            .filter(|edit| (1..=original.len()).any(|end| edit.applies_to(&original[..end])))
            .find_map(|edit| edit.warning(&chosen.path));
    }
}

/// Points `chosen` at another command, the operation that a profile step calls, and gives it the path and the warning that
/// the edits give that command.
pub fn retarget(edits: &[CommandEdit], chosen: &mut Chosen, original: Vec<String>) {
    chosen.original = original;
    resolve(edits, chosen.warn, chosen);
}

/// Refuses an edit that gives a command of the root a name that a built-in command, added after the edits, answers to.
pub fn check_names(command: &Command, edits: &[CommandEdit]) -> Result<(), CliError> {
    let mut shared: Vec<String> = Vec::new();
    for edit in edits.iter().filter(|edit| edit.path.len() == 1) {
        for name in edit.rename.iter().chain(edit.aliases.iter()) {
            let owners = command.get_subcommands().filter(|sub| {
                std::iter::once(sub.get_name())
                    .chain(sub.get_all_aliases())
                    .any(|other| other == *name)
            });
            if owners.count() > 1 {
                shared.push(format!(
                    "the name \"{name}\" is used by two commands of the root"
                ));
            }
        }
    }
    shared.dedup();
    if shared.is_empty() {
        Ok(())
    } else {
        Err(CliError::Validation(shared.join("; ")))
    }
}

/// The text help shows for a command: the last description the edits give it, with the badge of the last label.
fn present(command: Command, matching: &[&CommandEdit], builtin: bool) -> Command {
    let described = matching.iter().rev().find_map(|edit| edit.describe);
    let label = matching.iter().rev().find_map(|edit| edit.label);
    let command = match matching.iter().rev().find_map(|edit| edit.long) {
        Some(text) => match label {
            Some((label, _)) => command.long_about(format!("{} {text}", label.badge())),
            None => command.long_about(text),
        },
        None => command,
    };
    let command = match (
        matching.iter().rev().find_map(|edit| edit.examples),
        command.get_after_help().map(ToString::to_string),
    ) {
        (Some(text), Some(existing)) if !builtin => {
            command.after_help(format!("{text}\n\n{existing}"))
        }
        (Some(text), _) => command.after_help(text),
        (None, _) => command,
    };
    let command = match matching.iter().rev().find_map(|edit| edit.template) {
        Some(text) => command.help_template(text),
        None => command,
    };
    if described.is_none() && label.is_none() {
        return command;
    }
    let about = described
        .map(str::to_string)
        .or_else(|| command.get_about().map(ToString::to_string))
        .unwrap_or_default();
    match label {
        Some((label, _)) if about.is_empty() => command.about(label.badge()),
        Some((label, _)) => command.about(format!("{} {about}", label.badge())),
        None => command.about(about),
    }
}

fn edit_tree(
    command: Command,
    path: &mut Vec<String>,
    edits: &[CommandEdit],
    display: bool,
) -> Command {
    let names: Vec<String> = command
        .get_subcommands()
        .map(|sub| sub.get_name().to_string())
        .collect();
    names.into_iter().fold(command, |command, name| {
        path.push(name.clone());
        let edited = command.mut_subcommand(name, |sub| {
            let sub = edit_tree(sub, path, edits, display);
            let matching: Vec<&CommandEdit> =
                edits.iter().filter(|edit| edit.applies_to(path)).collect();
            let sub = matching
                .iter()
                .fold(sub, |sub, edit| edit.apply(sub, display));
            if display {
                present(sub, &matching, false)
            } else {
                sub
            }
        });
        path.pop();
        edited
    })
}

fn collect_paths(command: &Command, prefix: &mut Vec<String>, paths: &mut Vec<Vec<String>>) {
    for sub in command.get_subcommands() {
        prefix.push(sub.get_name().to_string());
        paths.push(prefix.clone());
        collect_paths(sub, prefix, paths);
        prefix.pop();
    }
}

fn find_shared_names(command: &Command, prefix: &mut Vec<String>, shared: &mut Vec<String>) {
    let mut seen: Vec<&str> = Vec::new();
    for sub in command.get_subcommands() {
        for name in std::iter::once(sub.get_name()).chain(sub.get_all_aliases()) {
            if seen.contains(&name) {
                let group = if prefix.is_empty() {
                    "the root".to_string()
                } else {
                    format!("\"{}\"", prefix.join(" "))
                };
                shared.push(format!(
                    "the name \"{name}\" is used by two commands of {group}"
                ));
            }
            seen.push(name);
        }
    }
    for sub in command.get_subcommands() {
        prefix.push(sub.get_name().to_string());
        find_shared_names(sub, prefix, shared);
        prefix.pop();
    }
}
