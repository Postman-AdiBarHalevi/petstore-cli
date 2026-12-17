//! The network settings the SDK takes in its config and the CLI lets the user give: a text after the user agent, the time a
//! request may take, and how many times a failed request is tried again. Each retry is told to `--debug`.

use std::ffi::OsStr;
use std::time::Duration;

use petstore_sdk::ClientConfig;

use crate::debug::{Argument, Debug, Source};
use crate::error::CliError;
use crate::input;

const USER_AGENT_SUFFIX_OPTION: &str = "--user-agent-suffix";
const USER_AGENT_SUFFIX_VARIABLE: &str = "PETSTORE_USER_AGENT_SUFFIX";
const TIMEOUT_VARIABLE: &str = "PETSTORE_TIMEOUT_SECS";
const RETRIES_OPTION: &str = "--retries";
const RETRIES_VARIABLE: &str = "PETSTORE_RETRIES";
const NO_RETRY_OPTION: &str = "--no-retry";
const RETRIES: Argument = Argument {
    id: "retries",
    flag: RETRIES_OPTION,
    variable: RETRIES_VARIABLE,
};
const USER_AGENT_SUFFIX: Argument = Argument {
    id: "user_agent_suffix",
    flag: USER_AGENT_SUFFIX_OPTION,
    variable: USER_AGENT_SUFFIX_VARIABLE,
};

/// What the command line gave: the text after the user agent, the retries as typed, and whether there are none.
pub struct Flags<'a> {
    pub user_agent_suffix: Option<&'a str>,
    pub retries: Option<&'a str>,
    pub no_retry: bool,
}

/// Puts the settings in the config: the suffix after the user agent of the SDK, the timeout and the retries the variables
/// and the flags give. A setting that is not given, or is blank, leaves the default of the SDK. A bad one stops the command
/// before it sends anything. What is in effect goes to `debug`, each setting with where it came from.
pub fn apply(config: &mut ClientConfig, flags: &Flags, debug: &Debug) -> Result<(), CliError> {
    apply_user_agent(config, flags.user_agent_suffix, debug)?;
    apply_timeout(config, debug)?;
    apply_retries(config, flags, debug)
}

fn apply_user_agent(
    config: &mut ClientConfig,
    user_agent_suffix: Option<&str>,
    debug: &Debug,
) -> Result<(), CliError> {
    if let Some(user_agent) = with_suffix(&config.user_agent, user_agent_suffix)? {
        config.user_agent = user_agent;
    }
    let suffix = present(user_agent_suffix);
    let source = suffix
        .and_then(|_| debug.source_of(&USER_AGENT_SUFFIX))
        .unwrap_or(Source::Default);
    debug.setting("user agent suffix", suffix.unwrap_or("none"), source);
    Ok(())
}

fn apply_timeout(config: &mut ClientConfig, debug: &Debug) -> Result<(), CliError> {
    let given = timeout(std::env::var_os(TIMEOUT_VARIABLE).as_deref())?;
    if let Some(timeout) = given {
        config.timeout = timeout;
    }
    let source = given.map_or(Source::Default, |_| debug.variable(TIMEOUT_VARIABLE));
    debug.setting("timeout", &format!("{}s", config.timeout.as_secs()), source);
    Ok(())
}

/// The variable is read here, not by clap, which would count it as given next to `--no-retry` and refuse the two together.
fn apply_retries(config: &mut ClientConfig, flags: &Flags, debug: &Debug) -> Result<(), CliError> {
    let variable = std::env::var_os(RETRIES_VARIABLE);
    let given = retries(flags, variable.as_deref())?;
    if let Some(given) = given {
        config.max_retries = given.count;
    }
    let source = given.map_or(Source::Default, |given| match given.origin {
        Origin::NoRetry => Source::Flag(NO_RETRY_OPTION),
        Origin::Flag => debug
            .source_of(&RETRIES)
            .unwrap_or(Source::Flag(RETRIES_OPTION)),
        Origin::Variable => debug.variable(RETRIES_VARIABLE),
    });
    debug.setting("retries", &config.max_retries.to_string(), source);
    config.retry_observer = debug.retry_observer();
    Ok(())
}

/// The suffix without the blanks around it, or `None` when it is missing or blank.
fn present(suffix: Option<&str>) -> Option<&str> {
    suffix.map(str::trim).filter(|suffix| !suffix.is_empty())
}

/// The user agent with the suffix after it, or `None` when there is no suffix or it is blank.
fn with_suffix(user_agent: &str, suffix: Option<&str>) -> Result<Option<String>, CliError> {
    let Some(suffix) = present(suffix) else {
        return Ok(None);
    };
    input::reject_dangerous_chars(
        suffix,
        &format!("{USER_AGENT_SUFFIX_OPTION} or {USER_AGENT_SUFFIX_VARIABLE}"),
    )?;
    Ok(Some(format!("{user_agent} {suffix}")))
}

/// The text of a variable without the blanks around it, or `None` when it is not set or is blank.
pub(crate) fn variable_text<'a>(
    name: &str,
    value: Option<&'a OsStr>,
) -> Result<Option<&'a str>, CliError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let text = value
        .to_str()
        .ok_or_else(|| CliError::Validation(format!("{name} is not valid text")))?
        .trim();
    Ok((!text.is_empty()).then_some(text))
}

/// The number the text spells with digits only: no sign, no point, no exponent.
fn whole_number<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| text.parse().ok())
        .flatten()
}

/// The timeout of a whole number of seconds above zero, or `None` when the variable is not set or is blank.
fn timeout(value: Option<&OsStr>) -> Result<Option<Duration>, CliError> {
    let Some(text) = variable_text(TIMEOUT_VARIABLE, value)? else {
        return Ok(None);
    };
    whole_number::<u64>(text)
        .filter(|seconds| *seconds > 0)
        .map(|seconds| Some(Duration::from_secs(seconds)))
        .ok_or_else(|| {
            CliError::Validation(format!(
                "{TIMEOUT_VARIABLE} must be a whole number of seconds above zero, not {text:?}"
            ))
        })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Origin {
    NoRetry,
    Flag,
    Variable,
}

#[derive(Clone, Copy)]
struct Retries {
    count: u32,
    origin: Origin,
}

/// The retries the user asked for, or `None` when neither the flag nor the variable gave any. `--no-retry` is none, the flag
/// (or the profile, which fills it) beats the variable, and a blank value reads as not given. A count is a whole number, 0
/// or more.
fn retries(flags: &Flags, variable: Option<&OsStr>) -> Result<Option<Retries>, CliError> {
    if flags.no_retry {
        return Ok(Some(Retries {
            count: 0,
            origin: Origin::NoRetry,
        }));
    }
    if let Some(text) = present(flags.retries) {
        return count(text, RETRIES_OPTION).map(|count| {
            Some(Retries {
                count,
                origin: Origin::Flag,
            })
        });
    }
    let Some(text) = variable_text(RETRIES_VARIABLE, variable)? else {
        return Ok(None);
    };
    count(text, RETRIES_VARIABLE).map(|count| {
        Some(Retries {
            count,
            origin: Origin::Variable,
        })
    })
}

pub(crate) fn count(text: &str, name: &str) -> Result<u32, CliError> {
    whole_number(text).ok_or_else(|| {
        CliError::Validation(format!(
            "{name} must be a whole number of retries, 0 or more, not {text:?}"
        ))
    })
}
