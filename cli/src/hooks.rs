//! Hooks written by hand for the commands of the CLI, listed in `hooks()` of `commands/custom`. A hook is addressed by
//! the words of a command, where `*` stands for one word and `**` for any number of them (none too).

use std::ffi::OsString;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use serde_json::Value;

use crate::error::{
    CliError, Ended, ErrorFormat, ErrorReport, Formatted, Signal, SignalHook, SignalReport,
};
use crate::router::Rewritten;
use crate::{Client, Output};

type Pending<T> = Pin<Box<dyn Future<Output = T>>>;

/// What a hook for the JSON of a command is stored as: it gets the client of the command, the JSON and the words of the command.
type Stored = Box<dyn Fn(Arc<Client>, Value, Vec<String>) -> Pending<Result<Value, CliError>>>;

/// What a hook for the error of a command is stored as: it gets the client, a copy of the error and the words of the command.
type StoredRecover = Box<dyn Fn(Arc<Client>, CliError, Vec<String>) -> Pending<Option<Value>>>;

/// The plain hook of earlier versions. A fn pointer is accepted wherever a closure is, so existing code keeps working.
#[allow(dead_code)]
pub type Transform = fn(Value, &[String]) -> Result<Value, CliError>;

/// The plain error hook of earlier versions.
#[allow(dead_code)]
pub type Recover = fn(&CliError, &[String]) -> Option<Value>;

/// What a hook for the arguments is stored as: it gets the command tree and the arguments typed.
type Rewriter = Box<dyn Fn(&clap::Command, &[OsString]) -> Option<Rewritten>>;

type Path = Vec<&'static str>;

/// A feature of the CLI that runs by itself around a command, and that `Hooks::restrict` can limit to some commands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feature {
    /// The question that offers to turn tab completion on, asked once on the first run on a terminal.
    CompletionOffer,
}

/// A text of the CLI that `Hooks::text` can override. In the new text, a word in braces stands for what the CLI knows when it
/// prints the text; the words of each text are listed with it, and a word that the text does not have is refused at startup.
/// Every `{...}` counts as a word, so a text cannot hold a literal brace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Message {
    /// The question of the offer of tab completion, printed as it is: it has no end of line. Words: `{shell}`.
    CompletionQuestion,
    /// Said when tab completion was turned on. Words: `{shell}` and `{file}`, the file that was changed.
    CompletionEnabled,
    /// Said when tab completion was set up already. Words: `{shell}` and `{file}`.
    CompletionAlreadyOn,
    /// Said when the answer to the offer is no. Words: `{cli}`, the name of the program.
    CompletionDeclined,
}

impl Message {
    fn words(self) -> &'static [&'static str] {
        match self {
            Self::CompletionQuestion => &["shell"],
            Self::CompletionEnabled | Self::CompletionAlreadyOn => &["shell", "file"],
            Self::CompletionDeclined => &["cli"],
        }
    }
}

static TEXTS: OnceLock<Vec<(Message, &'static str)>> = OnceLock::new();

/// The text that `Hooks::text` gave for `message`, with its words filled in, or `None` for the text the CLI has by itself.
pub fn text(message: Message, words: &[(&str, &str)]) -> Option<String> {
    let (_, template) = TEXTS
        .get()?
        .iter()
        .find(|(written, _)| *written == message)?;
    Some(fill(template, words))
}

fn fill(template: &str, words: &[(&str, &str)]) -> String {
    words
        .iter()
        .fold(template.to_string(), |text, (word, value)| {
            text.replace(&format!("{{{word}}}"), value)
        })
}

/// The words in braces of `template` that `message` does not have.
fn unknown_words(message: Message, template: &str) -> Vec<String> {
    template
        .split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}').map(|(word, _)| word))
        .filter(|word| !message.words().contains(word))
        .map(str::to_string)
        .collect()
}

#[derive(Default)]
pub struct Hooks {
    transform: Vec<(Path, Stored)>,
    recover: Vec<(Path, StoredRecover)>,
    rewrite: Vec<Rewriter>,
    restrict: Vec<(Feature, Vec<Path>)>,
    texts: Vec<(Message, &'static str)>,
    format: Option<ErrorFormat>,
    signals: Vec<(Signal, SignalHook)>,
}

#[allow(dead_code)] // the hooks of `commands/custom` call these, and a new CLI has none yet
impl Hooks {
    pub fn new() -> Self {
        Self::default()
    }

    /// Limits `feature` to the commands that match one of `commands`, written as the path of a hook (`*` for one word, `**` for
    /// any number). A feature that is not restricted runs on every command, and an empty list turns it off. A command that
    /// needs the feature at a moment of its own can still call it. The last call for a feature wins.
    pub fn restrict(mut self, feature: Feature, commands: &[&[&'static str]]) -> Self {
        self.restrict
            .retain(|(restricted, _)| *restricted != feature);
        self.restrict.push((
            feature,
            commands.iter().map(|command| command.to_vec()).collect(),
        ));
        self
    }

    /// Overrides `message`: the CLI prints `text` where it printed its own words, with the words in braces filled in (see
    /// `Message`). A text that is not overridden stays as it is, and the last call for a message wins.
    pub fn text(mut self, message: Message, text: &'static str) -> Self {
        self.texts.retain(|(written, _)| *written != message);
        self.texts.push((message, text));
        self
    }

    /// Lets `hook` change the arguments before the parser reads them. It gets the command tree and the arguments, and answers
    /// `None` to leave them alone, or the arguments to parse instead with a notice for standard error. The hooks run in the
    /// order they were added; see `router::words` to find the words typed. They do not run for a request for completions, and
    /// they cannot add `--dry-run`.
    pub fn rewrite_args(
        mut self,
        hook: impl Fn(&clap::Command, &[OsString]) -> Option<Rewritten> + 'static,
    ) -> Self {
        self.rewrite.push(Box::new(hook));
        self
    }

    /// Lets `hook` write the errors of the CLI: the JSON printed on standard error, the text for a person and the exit code. It
    /// gets what the CLI knows of the error and answers `None` to leave the error as the CLI writes it, or what to print: a part
    /// it leaves unset stays as it is. One hook writes all the errors, so that the JSON and the text agree.
    pub fn format_error(
        mut self,
        hook: impl Fn(&ErrorReport) -> Option<Formatted> + 'static,
    ) -> Self {
        self.format = Some(std::rc::Rc::new(hook));
        self
    }

    /// Lets `hook` end the run when one of `signals` arrives, for example Ctrl+C. A signal that no hook names ends the run as it
    /// does without the CLI. The hook gets the signal and the method of the request that is on its way, if there is one, so it
    /// can tell a run stopped before anything was sent from a write that may have been done. A generated command notes its
    /// request; a custom command or a hook that sends one calls `error::sending` and `error::sent` itself. It answers what to print on
    /// standard error and the exit code (`error::Ended`), or `None` to end the run as the signal does, with 128 plus its number.
    /// The hook runs on a thread of its own, while the command may wait for a key: it is a plain function. The last hook
    /// named for a signal wins. Windows has only Ctrl+C (`Signal::Interrupt`); the others are ignored there.
    pub fn on_signal(mut self, signals: &[Signal], hook: SignalHook) -> Self {
        self.signals.retain(|(named, _)| !signals.contains(named));
        self.signals
            .extend(signals.iter().map(|signal| (*signal, hook)));
        self
    }

    /// Runs `hook` on the JSON of each command at `path`, in the order the hooks were added. The hook gets the JSON and the
    /// words of the command, and may capture values from its surroundings.
    pub fn transform_response(
        mut self,
        path: &[&'static str],
        hook: impl Fn(Value, &[String]) -> Result<Value, CliError> + 'static,
    ) -> Self {
        let run: Stored =
            Box::new(move |_, value, words| Box::pin(std::future::ready(hook(value, &words))));
        self.transform.push((path.to_vec(), run));
        self
    }

    /// Like `transform_response`, for a hook that calls the API: it also gets the client the commands use, and returns a future.
    /// `|client, value, path| async move { ... }`
    pub fn transform_response_async<Fut>(
        mut self,
        path: &[&'static str],
        hook: impl Fn(Arc<Client>, Value, Vec<String>) -> Fut + 'static,
    ) -> Self
    where
        Fut: Future<Output = Result<Value, CliError>> + 'static,
    {
        let run: Stored =
            Box::new(move |client, value, words| Box::pin(hook(client, value, words)));
        self.transform.push((path.to_vec(), run));
        self
    }

    /// Asks `hook` about the error of each command at `path`. The first hook that answers with a value wins. The hook may
    /// capture values from its surroundings.
    pub fn recover_error(
        mut self,
        path: &[&'static str],
        hook: impl Fn(&CliError, &[String]) -> Option<Value> + 'static,
    ) -> Self {
        let run: StoredRecover =
            Box::new(move |_, error, words| Box::pin(std::future::ready(hook(&error, &words))));
        self.recover.push((path.to_vec(), run));
        self
    }

    /// Like `recover_error`, for a hook that calls the API: it also gets the client the commands use and its own copy of the
    /// error, and returns a future. `Some(value)` is printed instead of the error, `None` leaves the error.
    /// `|client, error, path| async move { ... }`
    pub fn recover_error_async<Fut>(
        mut self,
        path: &[&'static str],
        hook: impl Fn(Arc<Client>, CliError, Vec<String>) -> Fut + 'static,
    ) -> Self
    where
        Fut: Future<Output = Option<Value>> + 'static,
    {
        let run: StoredRecover =
            Box::new(move |client, error, words| Box::pin(hook(client, error, words)));
        self.recover.push((path.to_vec(), run));
        self
    }
}

impl Hooks {
    /// Hands the hook that writes errors, if there is one, to the code that prints them.
    pub fn install_error_format(&self) {
        crate::error::set_format(self.format.clone());
    }

    /// Starts listening for the signals that `on_signal` named, on the runtime that runs the command. Nothing is listened for
    /// when no hook named a signal, so the CLI keeps what it does without them. It must be called inside the runtime.
    pub fn install_signals(&self) {
        for (signal, hook) in &self.signals {
            let (signal, hook) = (*signal, *hook);
            if let Some(arrival) = arrival(signal) {
                tokio::spawn(async move {
                    arrival.await;
                    let report = SignalReport {
                        signal,
                        method: crate::error::in_flight().map(str::to_string),
                    };
                    end_run(signal, hook(&report));
                });
            }
        }
    }

    /// Refuses a text with a word its message does not have. It runs before any command can print a text, `completion install`
    /// included, so that a mistyped word never reaches a person as it is.
    pub fn check_texts(&self) -> Result<(), CliError> {
        let problems: Vec<String> = self
            .texts
            .iter()
            .flat_map(|(message, template)| {
                unknown_words(*message, template).into_iter().map(move |word| {
                    format!("the text for {message:?} has {{{word}}}, which it does not know (it knows {})", message.words().iter().map(|known| format!("{{{known}}}")).collect::<Vec<_>>().join(", "))
                })
            })
            .collect();
        if problems.is_empty() {
            Ok(())
        } else {
            Err(CliError::Validation(problems.join("; ")))
        }
    }

    /// Hands the overridden texts to the code that prints them, once they are known to be good.
    pub fn install_texts(&self) -> Result<(), CliError> {
        self.check_texts()?;
        let _ = TEXTS.set(self.texts.clone());
        Ok(())
    }

    /// Whether `feature` runs on the command with the words `path`.
    pub fn allows(&self, feature: Feature, path: &[String]) -> bool {
        self.restrict
            .iter()
            .find(|(restricted, _)| *restricted == feature)
            .map_or(true, |(_, commands)| {
                commands.iter().any(|command| matches(command, path))
            })
    }

    /// The hooks for the arguments, in the order they were added.
    pub fn rewriters(&self) -> &[Rewriter] {
        &self.rewrite
    }

    /// Refuses a hook or a restriction whose path no command of the CLI has, as a mistyped word would never run it.
    pub fn validate(&self, cli: &clap::Command) -> Result<(), CliError> {
        let leaves = leaf_paths(cli, &mut Vec::new());
        let hooks = self
            .transform
            .iter()
            .map(|(path, _)| ("hook", path))
            .chain(self.recover.iter().map(|(path, _)| ("hook", path)));
        let restrictions = self
            .restrict
            .iter()
            .flat_map(|(_, commands)| commands.iter().map(|path| ("restriction", path)));
        let unmatched: Vec<String> = hooks
            .chain(restrictions)
            .filter(|(_, path)| !leaves.iter().any(|leaf| matches(path, leaf)))
            .map(|(what, path)| format!("the {what} for \"{}\" matches no command", path.join(" ")))
            .collect();
        if unmatched.is_empty() {
            Ok(())
        } else {
            Err(CliError::Validation(unmatched.join("; ")))
        }
    }

    pub async fn transform(
        &self,
        client: Arc<Client>,
        output: Output,
        path: &[String],
    ) -> Result<Output, CliError> {
        let mut value = match output.into_json() {
            Ok(value) => value,
            Err(other) => return Ok(other),
        };
        for (_, hook) in self
            .transform
            .iter()
            .filter(|(pattern, _)| matches(pattern, path))
        {
            value = hook(client.clone(), value, path.to_vec()).await?;
        }
        Ok(Output::Json(value))
    }

    pub async fn recover(
        &self,
        client: Arc<Client>,
        error: CliError,
        path: &[String],
    ) -> Result<Output, CliError> {
        for (_, hook) in self
            .recover
            .iter()
            .filter(|(pattern, _)| matches(pattern, path))
        {
            if let Some(value) = hook(client.clone(), error.clone(), path.to_vec()).await {
                return Ok(Output::Json(value));
            }
        }
        Err(error)
    }
}

type Arrival = Pin<Box<dyn Future<Output = ()> + Send>>;

/// What waits for `signal`, set up before the command runs so that no signal is lost. `None` where the system has no such
/// signal.
#[cfg(unix)]
fn arrival(signal: Signal) -> Option<Arrival> {
    use tokio::signal::unix::{signal as listen, SignalKind};
    let kind = match signal {
        Signal::Interrupt => SignalKind::interrupt(),
        Signal::Terminate => SignalKind::terminate(),
        Signal::Hangup => SignalKind::hangup(),
        Signal::Quit => SignalKind::quit(),
    };
    let mut stream = listen(kind).ok()?;
    Some(Box::pin(async move {
        stream.recv().await;
    }))
}

#[cfg(not(unix))]
fn arrival(signal: Signal) -> Option<Arrival> {
    (signal == Signal::Interrupt).then(|| -> Arrival {
        Box::pin(async {
            let _ = tokio::signal::ctrl_c().await;
        })
    })
}

/// Prints what the hook answered and exits with its code, or with 128 plus the number of the signal when it answered `None`.
fn end_run(signal: Signal, ended: Option<Ended>) -> ! {
    let code = match ended {
        Some(ended) => {
            if let Some(text) = crate::error::ended_text(&ended, crate::printer::style().format) {
                eprintln!("{text}");
            }
            ended.exit_code
        }
        None => 128 + signal.number(),
    };
    std::process::exit(code)
}

pub fn matches(pattern: &[&str], path: &[String]) -> bool {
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
