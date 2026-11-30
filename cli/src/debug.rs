//! What `--debug` writes to standard error: what the CLI decided, one fact to a line, each after `debug:`. A credential
//! is named and its source is told, nothing more: no function here takes its value, so no line can carry one.

use std::fmt;
use std::sync::Arc;

use clap::parser::ValueSource;
use clap::ArgMatches;
use petstore_sdk::core::{RetryEvent, RetryObserver};

use crate::log;

const PREFIX: &str = "debug:";

/// Where a fact came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Flag(&'static str),
    Environment(&'static str),
    Dotenv(&'static str),
    StoredLogin,
    Default,
}

impl fmt::Display for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Source::Flag(flag) => write!(formatter, "flag {flag}"),
            Source::Environment(variable) => write!(formatter, "environment variable {variable}"),
            Source::Dotenv(variable) => write!(formatter, ".env file variable {variable}"),
            Source::StoredLogin => formatter.write_str("stored login"),
            Source::Default => formatter.write_str("default"),
        }
    }
}

/// A value the user gives by a flag or by a variable, and the argument of the parser that carries both.
pub struct Argument {
    pub id: &'static str,
    pub flag: &'static str,
    pub variable: &'static str,
}

impl Argument {
    /// The flag without its dashes.
    pub fn name(&self) -> &'static str {
        self.flag.trim_start_matches('-')
    }
}

/// Writes the lines to standard error when `--debug` is given or the log variable asks for them, to the log file when
/// the directory variable names one, and nowhere otherwise.
pub struct Debug {
    enabled: bool,
    matches: ArgMatches,
    /// The variables the `.env` file set.
    dotenv: Vec<String>,
    log: Arc<log::Log>,
}

impl Debug {
    pub fn new(enabled: bool, matches: ArgMatches, dotenv: Vec<String>, log: log::Log) -> Self {
        Self {
            enabled,
            matches,
            dotenv,
            log: Arc::new(log),
        }
    }

    /// Where the flag or the variable of the argument gave its value, or `None` when neither did.
    pub fn source_of(&self, argument: &Argument) -> Option<Source> {
        match self.matches.value_source(argument.id)? {
            ValueSource::CommandLine => Some(Source::Flag(argument.flag)),
            ValueSource::EnvVariable => Some(self.variable(argument.variable)),
            _ => None,
        }
    }

    /// A variable of the environment, or of the `.env` file when the file set it. Names are matched exactly: on Unix
    /// `secure_token` is not `SECURE_TOKEN`.
    pub fn variable(&self, variable: &'static str) -> Source {
        if self.dotenv.iter().any(|key| key == variable) {
            Source::Dotenv(variable)
        } else {
            Source::Environment(variable)
        }
    }

    pub fn command(&self, words: &[String]) {
        self.line(format_args!("command: {}", words.join(" ")));
    }

    /// Only `scheme://host[:port]` of the URL: the user and password, the path, the query and the fragment can hold a secret.
    pub fn base_url(&self, label: &str, url: &str, source: Source) {
        self.setting(label, &without_secrets(url), source);
    }

    pub fn credential(&self, name: &str, source: Source) {
        self.line(format_args!("credential {name}: {source}"));
    }

    /// A credential the command can use that nothing gave: where to set it.
    pub fn missing_credential(&self, name: &str, setting: &str) {
        self.line(format_args!("credential {name}: not set (give {setting})"));
    }

    /// A setting that is not a secret, with the value it has.
    pub fn setting(&self, name: &str, value: &str, source: Source) {
        self.line(format_args!("{name}: {value} ({source})"));
    }

    /// The observer that writes a line for each retry of the SDK, or `None` when no line would be written.
    pub fn retry_observer(&self) -> Option<RetryObserver> {
        if !self.enabled && !self.log.is_open() {
            return None;
        }
        let (enabled, log) = (self.enabled, Arc::clone(&self.log));
        Some(RetryObserver::new(move |event| {
            write(enabled, &log, &retry_text(event))
        }))
    }

    fn line(&self, text: fmt::Arguments) {
        if !self.enabled && !self.log.is_open() {
            return;
        }
        write(self.enabled, &self.log, &text.to_string());
    }
}

fn write(enabled: bool, log: &log::Log, text: &str) {
    if enabled {
        eprintln!("{PREFIX} {text}");
    }
    log.record(text);
}

fn retry_text(event: &RetryEvent) -> String {
    let reason = event.status.map_or_else(
        || "network failure".to_string(),
        |status| format!("status {status}"),
    );
    format!(
        "retry {} of {}: {reason}, waiting {} ms",
        event.retry,
        event.of,
        event.delay.as_millis()
    )
}

fn without_secrets(url: &str) -> String {
    const UNPARSEABLE: &str = "<unparseable url>";
    let Some((scheme, rest)) = url.split_once("://") else {
        return UNPARSEABLE.to_string();
    };
    // The first `/`, `\`, `?` or `#` ends the authority; inside it the last `@` ends the userinfo, so all before it is dropped.
    let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if is_scheme(scheme) && is_host(host) {
        format!("{scheme}://{host}")
    } else {
        UNPARSEABLE.to_string()
    }
}

fn is_scheme(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte))
}

/// `host[:port]`: a name or an IPv4 address, or an IPv6 address in brackets, and a port of digits only.
fn is_host(text: &str) -> bool {
    match text.strip_prefix('[') {
        Some(inner) => inner.split_once(']').is_some_and(|(address, port)| {
            !address.is_empty()
                && address
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() || b":.".contains(&byte))
                && is_port(port)
        }),
        None => {
            let (name, port) = text.find(':').map_or((text, ""), |at| text.split_at(at));
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
                && is_port(port)
        }
    }
}

/// Nothing, or `:` and digits.
fn is_port(text: &str) -> bool {
    text.is_empty()
        || text.strip_prefix(':').is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        })
}
