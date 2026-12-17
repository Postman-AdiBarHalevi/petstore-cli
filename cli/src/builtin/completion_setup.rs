//! Turns on tab completion for the user. The first run on a terminal asks once whether to do it, and
//! `petstore completion install` does it when asked. Zsh and bash get a few lines at the end of the file the shell reads
//! when it starts, fish a file of its own, and any other shell is told the line to add. Nothing is written without a yes.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::builtin;
use crate::error::CliError;
use crate::hooks::{self, Message};
use crate::user_dirs;

const NAME: &str = "petstore";
const COMPLETION: &str = "completion";
/// The variable that stops the question.
const NO_PROMPT: &str = "PETSTORE_NO_PROMPT";
/// What the CLI remembers of the question, in its folder of the settings.
const ANSWER_FILE: &str = "completion-prompt";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shell {
    Bash,
    Fish,
    Zsh,
}

impl Shell {
    /// The shell a program stands for, from its name or path: `-zsh` (a login shell), `/bin/bash`, `fish.exe`.
    fn named(program: &str) -> Option<Self> {
        let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
        let name = name.strip_prefix('-').unwrap_or(name);
        Self::word(name.strip_suffix(".exe").unwrap_or(name))
    }

    /// The shell a name that a person typed stands for: the bare name and nothing else.
    fn word(name: &str) -> Option<Self> {
        match name {
            "bash" => Some(Self::Bash),
            "fish" => Some(Self::Fish),
            "zsh" => Some(Self::Zsh),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Fish => "fish",
            Self::Zsh => "zsh",
        }
    }
}

/// The shell the user types in: the nearest shell among the programs that started this one, which sees a shell started
/// inside another, and else the login shell of `$SHELL`.
fn detect() -> Option<Shell> {
    shell_of(ancestors(), std::env::var("SHELL").ok().as_deref())
}

fn shell_of<S: AsRef<str>>(
    ancestors: impl IntoIterator<Item = S>,
    login: Option<&str>,
) -> Option<Shell> {
    ancestors
        .into_iter()
        .find_map(|program| Shell::named(program.as_ref()))
        .or_else(|| login.and_then(Shell::named))
}

/// The programs that started this one, nearest first, looked up one at a time: the walk stops where the caller does. A
/// launcher such as `node` is in the chain and is skipped by the caller.
#[cfg(unix)]
fn ancestors() -> impl Iterator<Item = String> {
    const LEVELS: usize = 6;
    let mut pid = std::os::unix::process::parent_id();
    std::iter::from_fn(move || {
        if pid <= 1 {
            return None;
        }
        let (parent, program) = process(pid)?;
        pid = parent;
        Some(program)
    })
    .take(LEVELS)
}

#[cfg(not(unix))]
fn ancestors() -> impl Iterator<Item = String> {
    std::iter::empty()
}

/// The parent and the program of a process, as `ps` tells them.
#[cfg(unix)]
fn process(pid: u32) -> Option<(u32, String)> {
    use std::process::{Command, Stdio};
    let output = Command::new("ps")
        .args(["-o", "ppid=,comm=", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_process(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(any(unix, test))]
fn parse_process(line: &str) -> Option<(u32, String)> {
    let (parent, program) = line.trim().split_once(char::is_whitespace)?;
    Some((parent.parse().ok()?, program.trim().to_string()))
}

/// Where the files of the shells are.
struct Places {
    home: PathBuf,
    zdotdir: Option<PathBuf>,
    xdg_config: Option<PathBuf>,
    macos: bool,
}

impl Places {
    fn from_environment() -> Option<Self> {
        Some(Self {
            home: user_dirs::home()?,
            zdotdir: user_dirs::env_path("ZDOTDIR"),
            xdg_config: user_dirs::env_path("XDG_CONFIG_HOME"),
            macos: cfg!(target_os = "macos"),
        })
    }

    /// A path as a person writes it: `~/.zshrc` for a file in the home folder.
    fn shown(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        }
    }
}

/// What it takes to turn completion on for one shell.
enum Edit {
    /// Lines at the end of a file the shell reads when it starts, unless a line with `marker` is there already.
    Append {
        file: PathBuf,
        text: String,
        marker: String,
    },
    /// A file of its own, which the shell loads by itself.
    Write { file: PathBuf, contents: Vec<u8> },
}

fn plan(shell: Shell, places: &Places, exists: impl Fn(&Path) -> bool) -> Result<Edit, CliError> {
    let register = format!("{NAME} {COMPLETION} {}", shell.name());
    Ok(match shell {
        Shell::Zsh => Edit::Append {
            file: places.zdotdir.as_ref().unwrap_or(&places.home).join(".zshrc"),
            text: format!(
                "# Tab completion for {NAME}\n(( $+functions[compdef] )) || {{ autoload -Uz compinit && compinit; }}\nsource <({register})\n"
            ),
            marker: register,
        },
        // `source <(...)` does nothing in the bash 3.2 that macOS ships, and `eval` works in every version.
        Shell::Bash => Edit::Append {
            file: bash_file(places, exists),
            text: format!("# Tab completion for {NAME}\neval \"$({register})\"\n"),
            marker: register,
        },
        Shell::Fish => Edit::Write {
            file: places
                .xdg_config
                .clone()
                .unwrap_or_else(|| places.home.join(".config"))
                .join("fish")
                .join("completions")
                .join(format!("{NAME}.fish")),
            contents: builtin::registration(shell.name())?,
        },
    })
}

/// Terminal on macOS starts a login shell, which reads the first of these files and not `.bashrc`.
fn bash_file(places: &Places, exists: impl Fn(&Path) -> bool) -> PathBuf {
    if !places.macos {
        return places.home.join(".bashrc");
    }
    let profiles = [".bash_profile", ".bash_login", ".profile"].map(|name| places.home.join(name));
    profiles
        .iter()
        .find(|file| exists(file))
        .unwrap_or(&profiles[0])
        .clone()
}

impl Edit {
    fn file(&self) -> &Path {
        match self {
            Self::Append { file, .. } | Self::Write { file, .. } => file,
        }
    }

    /// Whether completion is on already, so that there is nothing to write. Never reads more than the file.
    fn is_done(&self) -> bool {
        match self {
            Self::Append { file, marker, .. } => std::fs::read(file)
                .is_ok_and(|bytes| mentions(&String::from_utf8_lossy(&bytes), marker)),
            Self::Write { file, contents } => {
                std::fs::read(file).is_ok_and(|text| &text == contents)
            }
        }
    }

    fn make(&self) -> Result<(), CliError> {
        let file = self.file();
        let wrote = match self {
            Self::Append { text, .. } => append(file, text),
            Self::Write { contents, .. } => write(file, contents),
        };
        wrote.map_err(|error| CliError::other(format!("cannot write {}: {error}", file.display())))
    }
}

/// Whether a line that is not a comment runs `command`, on its own and not as the end of a longer name.
fn mentions(text: &str, command: &str) -> bool {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .any(|line| {
            line.match_indices(command)
                .any(|(start, _)| match line[..start].chars().next_back() {
                    Some(before) => !(before.is_alphanumeric() || "-_".contains(before)),
                    None => true,
                })
        })
}

fn append(file: &Path, text: &str) -> std::io::Result<()> {
    let existing = match std::fs::read(file) {
        Ok(existing) => existing,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    // A blank line sets the lines apart from what the file ends with.
    let gap = match existing.last() {
        None => "",
        Some(b'\n') => "\n",
        Some(_) => "\n\n",
    };
    let mut handle = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(file)?;
    handle.write_all(format!("{gap}{text}").as_bytes())
}

fn write(file: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, contents)
}

/// Says what was done and how to use it in the terminal that is open.
fn report(shell: Shell, edit: &Edit, places: &Places, was_done: bool, out: &mut impl Write) {
    let file = places.shown(edit.file());
    let words = [("shell", shell.name()), ("file", file.as_str())];
    let message = if was_done {
        hooks::text(Message::CompletionAlreadyOn, &words).unwrap_or_else(|| {
            format!(
                "Tab completion for {} is already set up in {file}.",
                shell.name()
            )
        })
    } else {
        hooks::text(Message::CompletionEnabled, &words).unwrap_or_else(|| {
            format!(
                "Turned on tab completion for {} in {file}.\nRun `source {file}` to use it in this terminal, or open a new one.",
                shell.name()
            )
        })
    };
    let _ = writeln!(out, "{message}");
}

/// `<cli> completion install [shell]`: turns completion on for the shell given, or else the one the user types in.
pub fn install(shell: Option<&str>) -> Result<(), CliError> {
    let name = match shell {
        Some(name) => name.to_string(),
        None => detect()
            .map(|shell| shell.name().to_string())
            .ok_or_else(|| {
                CliError::Validation(format!(
                "cannot tell which shell you use: name it, as in `{NAME} {COMPLETION} install zsh`"
            ))
            })?,
    };
    let Some(shell) = Shell::word(&name) else {
        return instructions(&name, &mut std::io::stdout());
    };
    let places = Places::from_environment()
        .ok_or_else(|| CliError::other("cannot find your home folder"))?;
    let edit = plan(shell, &places, Path::exists)?;
    let was_done = edit.is_done();
    if !was_done {
        edit.make()?;
    }
    report(shell, &edit, &places, was_done, &mut std::io::stdout());
    Ok(())
}

/// For a shell that is not set up for the user: the line to add, or the error for a name that is no shell.
fn instructions(name: &str, out: &mut impl Write) -> Result<(), CliError> {
    let (file, line) = match name {
        "powershell" => (
            "your PowerShell profile (`$PROFILE`)",
            format!("{NAME} {COMPLETION} powershell >> $PROFILE"),
        ),
        "elvish" => (
            "your elvish `rc.elv`",
            format!("eval ({NAME} {COMPLETION} elvish | slurp)"),
        ),
        _ => return Err(builtin::unknown_shell(name)),
    };
    let _ = writeln!(
        out,
        "{name} is not set up for you yet. Add this to {file}:\n    {line}"
    );
    Ok(())
}

/// The question of the first run. A person who answers no, or yes, is not asked again; a problem never stops the
/// command that was asked for.
pub fn offer() {
    let Some(answer_file) = user_dirs::config().map(|dir| dir.join(NAME).join(ANSWER_FILE)) else {
        return;
    };
    let terminal = std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
        && std::io::stderr().is_terminal();
    if !should_ask(
        terminal,
        std::env::var("CI").ok().as_deref(),
        std::env::var(NO_PROMPT).ok().as_deref(),
        answer_file.exists(),
    ) {
        return;
    }
    let Some(places) = Places::from_environment() else {
        return;
    };
    // Without a place to remember the answer the question would come back on every run.
    if !answer_file
        .parent()
        .is_some_and(|folder| std::fs::create_dir_all(folder).is_ok())
    {
        return;
    }
    let Some((shell, edit)) =
        detect().and_then(|shell| Some((shell, plan(shell, &places, Path::exists).ok()?)))
    else {
        // No shell it sets up: remember that, so that the lookup of the shell is not repeated on every run.
        let _ = std::fs::write(&answer_file, "unsupported\n");
        return;
    };
    if edit.is_done() {
        let _ = std::fs::write(&answer_file, "yes\n");
        return;
    }
    let yes = ask(shell, &mut std::io::stdin().lock(), &mut std::io::stderr());
    let _ = std::fs::write(&answer_file, if yes { "yes\n" } else { "no\n" });
    if !yes {
        eprintln!(
            "{}",
            hooks::text(Message::CompletionDeclined, &[("cli", NAME)]).unwrap_or_else(|| format!(
                "Run `{NAME} {COMPLETION} install` any time to turn it on."
            ))
        );
        return;
    }
    match edit.make() {
        Ok(()) => report(shell, &edit, &places, false, &mut std::io::stderr()),
        Err(error) => eprintln!("{}", error.to_human()),
    }
}

/// Only a person at a terminal who has not been asked and has not opted out, and not a CI job.
fn should_ask(terminal: bool, ci: Option<&str>, no_prompt: Option<&str>, answered: bool) -> bool {
    terminal && !answered && !is_set(ci) && !is_set(no_prompt)
}

/// A variable that is on: set to something other than nothing, `0` or `false`.
fn is_set(value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        !matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "" | "0" | "false"
        )
    })
}

/// Asks the question. Only a plain yes, or just enter, is a yes: a file is never written on a doubtful answer.
fn ask(shell: Shell, input: &mut impl BufRead, out: &mut impl Write) -> bool {
    let question = hooks::text(Message::CompletionQuestion, &[("shell", shell.name())])
        .unwrap_or_else(|| format!("Turn on tab completion for {}? [Y/n] ", shell.name()));
    let _ = write!(out, "{question}");
    let _ = out.flush();
    let mut line = String::new();
    match input.read_line(&mut line) {
        Ok(read) if read > 0 => {
            matches!(line.trim().to_ascii_lowercase().as_str(), "" | "y" | "yes")
        }
        _ => false,
    }
}
