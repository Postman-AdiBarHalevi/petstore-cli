//! The commands `completion` and `man`. They are answered from the raw arguments before the parser runs, so a group of
//! the API must not have their names: the generator gives such a group another name. `completion_setup` turns tab completion on and
//! `docs` writes the commands the spec does not describe to `reference.md`.

pub mod completion_setup;
pub mod docs;

use std::ffi::OsString;
use std::io::Write;

use clap::builder::PossibleValuesParser;
use clap::{Arg, Command};
use clap_complete::env::{CompleteEnv, Shells};

use crate::error::CliError;
use crate::layout::Layout;
use crate::{help, printer};

const NAME: &str = "petstore";
const COMPLETION: &str = "completion";
/// `completion install` turns completion on for the user instead of printing the script.
const INSTALL: &str = "install";
const DRY_RUN: &str = "--dry-run";
const MAN: &str = "man";
const DOCS: &str = "__docs";
/// The variable a registered completion script sets when it asks the binary for candidates.
const COMPLETE_VAR: &str = "PETSTORE_COMPLETE";
pub const SHELLS: [&str; 5] = ["bash", "zsh", "fish", "powershell", "elvish"];

/// The long flags, without their dashes, that never take a value. The arguments are read before the parser runs, so
/// this list is the only way to tell that the word after a flag is not its value.
const BOOLEAN_FLAGS: &[&str] = &[
    "debug",
    "dry-run",
    "human",
    "no-extract",
    "no-pager",
    "no-retry",
    "no-stream",
    "page-all",
    "quiet",
];
/// The same for the short flags. A group such as `-qq` counts when every letter is on the list.
const SHORT_BOOLEAN_FLAGS: &[char] = &['q'];

/// Adds `completion` and `man` to the commands of the CLI.
pub fn add(cli: Command) -> Command {
    cli.subcommand(completion_command())
        .subcommand(man_command())
}

fn completion_command() -> Command {
    Command::new(COMPLETION)
        .about("Turn on tab completion for your shell")
        .arg_required_else_help(true)
        .override_usage(format!("{NAME} {COMPLETION} {INSTALL} [SHELL]\n       {NAME} {COMPLETION} <SHELL>"))
        // The screen leaves out the global flags that every command inherits: this command takes none of them.
        .help_template("{about}\n\n{usage-heading} {usage}{after-help}\n\nOptions:\n  -h, --help  Print help")
        .after_help(format!(
            "Turn it on for the shell you use (bash, zsh or fish):\n\n    \
             {NAME} {COMPLETION} {INSTALL}\n\n\
             Or print the script for a shell and add the line yourself:\n\n  \
             bash        echo 'eval \"$({NAME} {COMPLETION} bash)\"' >> ~/.bashrc\n  \
             zsh         echo 'source <({NAME} {COMPLETION} zsh)' >> ~/.zshrc    (after compinit)\n  \
             fish        {NAME} {COMPLETION} fish > ~/.config/fish/completions/{NAME}.fish\n  \
             powershell  {NAME} {COMPLETION} powershell >> $PROFILE\n  \
             elvish      echo 'eval ({NAME} {COMPLETION} elvish | slurp)' >> ~/.config/elvish/rc.elv\n\n\
             The script is small and asks {NAME} for the candidates each time you press Tab,\n\
             so it never needs to be generated again after an upgrade."
        ))
        .arg(
            Arg::new("shell")
                .required(true)
                .value_parser(PossibleValuesParser::new(SHELLS.into_iter().chain([INSTALL])))
                .help(format!("Target shell ({}), or `{INSTALL}`", SHELLS.join(", "))),
        )
        .arg(
            Arg::new("install_shell")
                .value_parser(SHELLS)
                .help(format!("With `{INSTALL}`: the shell to turn it on for, by default the one you are using")),
        )
}

fn man_command() -> Command {
    Command::new(MAN)
        .about("Generate a man page (roff format)")
        .after_help(format!(
            "EXAMPLES:\n    \
             # User-local\n    \
             {NAME} {MAN} > ~/.local/share/man/man1/{NAME}.1\n    \
             # System-wide\n    \
             {NAME} {MAN} | sudo tee /usr/local/share/man/man1/{NAME}.1\n    \
             # View it without installing\n    \
             {NAME} {MAN} | groff -Tutf8 -man | less"
        ))
}

/// Whether a registered completion script is asking for completions.
pub fn completing() -> bool {
    std::env::var(COMPLETE_VAR).is_ok_and(|shell| Shells::builtins().completer(&shell).is_some())
}

/// Adds each command of `stubs` that the tree does not have yet, so that Tab offers it, for example a feature that is
/// downloaded on first use. Only the completion sees them: they are never run.
fn with_completion_stubs(mut cli: Command, stubs: Vec<Command>) -> Command {
    let mut added = Vec::new();
    for stub in stubs {
        if cli.find_subcommand(stub.get_name()).is_none() {
            added.push(stub.get_name().to_string());
            cli = cli.subcommand(stub);
        }
    }
    if added.is_empty() {
        return cli;
    }
    cli.build();
    cli.mut_subcommand("help", |help| {
        added.iter().fold(help, |help, name| {
            help.mut_subcommand(name, |topic| topic.hide(true))
        })
    })
}

/// Bash splits `--flag=value` into the words `--flag`, `=` and `value`, which clap reads as a flag and a stray `=`. This drops the
/// `=` after a flag, so that the word being completed is the value of the flag, and moves the index of that word with it.
fn without_equals(args: &[OsString], index: usize) -> (Vec<OsString>, usize) {
    let split = args
        .iter()
        .position(|arg| arg == "--")
        .map_or(0, |at| at + 1);
    let mut kept: Vec<OsString> = args[..split].to_vec();
    let mut moved = index;
    for (at, arg) in args[split..].iter().enumerate() {
        let after_flag = at > 0
            && args[split + at - 1]
                .to_str()
                .is_some_and(|before| before.starts_with('-'));
        if arg == "=" && after_flag {
            if at == index {
                kept.push(OsString::new());
            } else if at < index {
                moved -= 1;
            }
            continue;
        }
        kept.push(arg.clone());
    }
    (kept, moved)
}

/// Whether the registered completion script is Bash's.
fn completing_in_bash() -> bool {
    std::env::var_os(COMPLETE_VAR).is_some_and(|shell| {
        std::path::Path::new(&shell)
            .file_stem()
            .is_some_and(|name| name == "bash")
    })
}

/// Answers a request of a registered completion script, `completion` or `man`. Returns whether it did.
pub fn answer(
    cli: &Command,
    generated: &Command,
    custom: &[String],
    args: &[OsString],
) -> Result<bool, CliError> {
    if completing() {
        let current_dir = std::env::current_dir().ok();
        let cli = with_completion_stubs(cli.clone(), crate::commands::custom::completion_stubs());
        let mut args = args.to_vec();
        if completing_in_bash() {
            if let Some(index) = std::env::var("_CLAP_COMPLETE_INDEX")
                .ok()
                .and_then(|index| index.parse::<usize>().ok())
            {
                let (joined, moved) = without_equals(&args, index);
                args = joined;
                std::env::set_var("_CLAP_COMPLETE_INDEX", moved.to_string());
            }
        }
        CompleteEnv::with_factory(|| cli.clone())
            .var(COMPLETE_VAR)
            .bin(NAME)
            .completer(NAME)
            .try_complete(args.iter(), current_dir.as_deref())
            .map_err(CliError::other)?;
        return Ok(true);
    }

    let words: Vec<String> = args
        .iter()
        .filter_map(|arg| arg.to_str().map(String::from))
        .collect();
    if json_help(cli, generated, custom, &words) {
        return Ok(true);
    }
    let positionals = positionals(&words);
    match positionals.first() {
        Some(&(_, COMPLETION)) => {
            match positionals.get(1) {
                Some(&(index, INSTALL)) if !asks_for_help_after(&words, index) => {
                    refuse_dry_run(&words)?;
                    completion_setup::install(positionals.get(2).map(|&(_, shell)| shell))?
                }
                Some(&(_, INSTALL)) | None => print_help(cli, COMPLETION)?,
                Some(&(_, shell)) => print_bytes(&registration(shell)?)?,
            }
            Ok(true)
        }
        Some(&(index, MAN)) => {
            if asks_for_help_after(&words, index) {
                print_help(cli, MAN)?;
            } else {
                let mut page = Vec::new();
                clap_mangen::Man::new(cli.clone())
                    .render(&mut page)
                    .map_err(CliError::other)?;
                print_bytes(&page)?;
            }
            Ok(true)
        }
        Some(&(_, DOCS)) => {
            let dir = positionals.get(1).map_or(".", |&(_, dir)| dir);
            crate::docs::write(cli, generated, custom, std::path::Path::new(dir))?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// `completion install` changes the startup file of the shell, which a dry run must not do.
fn refuse_dry_run(words: &[String]) -> Result<(), CliError> {
    if words.iter().any(|word| word == DRY_RUN) {
        return Err(CliError::Validation(format!("{DRY_RUN} does not apply to `{COMPLETION} {INSTALL}`: it changes the startup file of the shell")));
    }
    Ok(())
}

/// Whether a `--help` or `-h` comes after the word at `index`.
fn asks_for_help_after(words: &[String], index: usize) -> bool {
    words[index + 1..]
        .iter()
        .any(|word| word == "--help" || word == "-h")
}

/// `--help` with `--format json` prints the help of the command the words name as JSON. Returns whether it did: not for
/// words that name no command, which the parser then reports. A `--help` or `-h` is a request for help only where it is
/// a flag: the value of a flag (`--name -h`) and the words after `--` are not.
fn json_help(cli: &Command, generated: &Command, custom: &[String], words: &[String]) -> bool {
    let end = words
        .iter()
        .position(|word| word == "--")
        .unwrap_or(words.len());
    let (path, stopped_at) = scan(&words[..end]);
    if !stopped_at.is_some_and(asks_for_help)
        || printer::format_of_args(words) != Some(printer::Format::Json)
    {
        return false;
    }
    let mut cli = cli.clone();
    cli.build();
    let mut generated = generated.clone();
    generated.build();
    let path: Vec<&str> = path.into_iter().map(|(_, word)| word).collect();
    let Some(help) = help::describe(&cli, &generated, &path, custom) else {
        return false;
    };
    printer::set_style(printer::Style::new(Some(printer::Format::Json), false));
    printer::print_value(&help, &Layout::default());
    true
}

/// Whether the flag is `--help`, or a group of short flags that holds `-h` before any letter that takes a value.
fn asks_for_help(flag: &str) -> bool {
    match flag.strip_prefix("--") {
        Some(long) => long == "help",
        None => short_values(&flag[1..]) == Err('h'),
    }
}

/// The script that registers the completion of `shell`. It stays a few lines however many commands there are: on each
/// TAB the shell asks the binary, which answers for the current word only.
pub fn registration(shell: &str) -> Result<Vec<u8>, CliError> {
    let shells = Shells::builtins();
    let completer = shells
        .completer(shell)
        .ok_or_else(|| unknown_shell(shell))?;
    let mut script = Vec::new();
    completer
        .write_registration(COMPLETE_VAR, NAME, NAME, NAME, &mut script)
        .map_err(CliError::other)?;
    if shell == "zsh" {
        // Complete on the first TAB also when the script is autoloaded from a file in `$fpath` instead of sourced.
        // `compstate` only exists inside a completion widget.
        let function = format!("_clap_dynamic_completer_{}", NAME.replace('-', "_"));
        script.extend_from_slice(
            format!(
                "\nif [[ ${{funcstack[1]-}} == _* ]] && (( ${{+compstate}} )); then\n    {function} \"$@\"\nfi\n"
            )
            .as_bytes(),
        );
    }
    Ok(script)
}

pub fn unknown_shell(shell: &str) -> CliError {
    CliError::Validation(format!(
        "invalid shell: '{shell}'. Expected one of: {}",
        SHELLS.join(", ")
    ))
}

/// The words of the arguments that are not flags or the values of flags, each with its place in `args`. The scan ends
/// at a flag that clap answers itself (`--help`, `-V`): nothing after it is run.
pub fn positionals(args: &[String]) -> Vec<(usize, &str)> {
    scan(args).0
}

/// The positionals of `args`, and the flag the scan ended at when it is one that clap answers itself.
fn scan(args: &[String]) -> (Vec<(usize, &str)>, Option<&str>) {
    let mut found = Vec::new();
    let mut index = 1;
    while let Some(word) = args.get(index) {
        if word.starts_with('-') {
            let Some(values) = flag_values(word) else {
                return (found, Some(word));
            };
            index += values;
        } else {
            found.push((index, word.as_str()));
        }
        index += 1;
    }
    (found, None)
}

/// How many words after `flag` are its value, or `None` for a flag that clap answers itself: help and version.
fn flag_values(flag: &str) -> Option<usize> {
    if flag.contains('=') {
        // `--flag=value` carries its value.
        return Some(0);
    }
    if let Some(long) = flag.strip_prefix("--") {
        return match long {
            "help" | "version" => None,
            _ => Some(usize::from(!BOOLEAN_FLAGS.contains(&long))),
        };
    }
    short_values(&flag[1..]).ok()
}

/// Reads a group of short flags left to right. The first letter that takes a value ends the walk: the rest of the group is
/// its value (`-pchina`), or the next word is when nothing follows it. A `h` or `V` met before that is the answer: `Err`.
fn short_values(shorts: &str) -> Result<usize, char> {
    let mut letters = shorts.chars().peekable();
    while let Some(short) = letters.next() {
        if short == 'h' || short == 'V' {
            return Err(short);
        }
        // A flag that is not on the list takes a value.
        if !SHORT_BOOLEAN_FLAGS.contains(&short) {
            return Ok(usize::from(letters.peek().is_none()));
        }
    }
    Ok(0)
}

fn print_help(cli: &Command, name: &str) -> Result<(), CliError> {
    let mut cli = cli.clone();
    cli.build();
    match cli.find_subcommand_mut(name) {
        Some(command) => finish(command.write_help(&mut std::io::stdout())),
        None => Ok(()),
    }
}

fn print_bytes(bytes: &[u8]) -> Result<(), CliError> {
    let mut stdout = std::io::stdout();
    finish(stdout.write_all(bytes).and_then(|()| stdout.flush()))
}

/// A closed pipe (`<cli> man | head`) is the reader's choice, not a failure; any other error loses output.
fn finish(written: std::io::Result<()>) -> Result<(), CliError> {
    match written {
        Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => Err(CliError::other(
            format!("cannot write to standard output: {error}"),
        )),
        _ => Ok(()),
    }
}
