//! Reads what the flags and standard input carry into the types the SDK takes.
use serde_json::Value;

use crate::error::CliError;

mod body;
mod choice;
mod header_param;
mod json_flag;
mod json_shape;
mod list;
mod params;
mod path_param;
mod required_param;
mod variant;
mod words;

pub use body::body_bytes;
pub use choice::choice;
pub use header_param::header_value;
pub use json_flag::{merge_body, missing};
pub use json_shape::typed_json;
pub use list::list;
pub use params::Params;
pub use path_param::path_segment;
#[allow(unused_imports)]
pub use required_param::{missing_parameter, missing_parameters, require, unmet};
pub use variant::variant;

const PARAMS_FLAG: &str = "--params";

/// The object `--params` holds, a JSON object keyed by the name the spec gives each parameter, which may name only the
/// parameters of the command.
pub fn params_object(
    text: Option<&str>,
    names: &[&str],
) -> Result<serde_json::Map<String, Value>, CliError> {
    let Some(text) = text else {
        return Ok(serde_json::Map::new());
    };
    let object = match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(object)) => object,
        Ok(_) => {
            return Err(CliError::Validation(format!(
                "invalid {PARAMS_FLAG}: expected a JSON object"
            )))
        }
        Err(error) => {
            return Err(CliError::Validation(format!(
                "invalid {PARAMS_FLAG}: {error}"
            )))
        }
    };
    match object.keys().find(|key| !names.contains(&key.as_str())) {
        Some(key) => Err(unknown_parameter(key, names)),
        None => Ok(object),
    }
}

fn unknown_parameter(key: &str, names: &[&str]) -> CliError {
    let takes = if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    };
    CliError::Validation(format!(
        "invalid {PARAMS_FLAG}: unknown parameter '{key}' (the command takes: {takes})"
    ))
}

/// Fails on a control character, or an invisible or bidirectional Unicode character, in what a flag names (a file, a URL)
/// or a header carries: none of them belongs there, and a line break in a header would start another header.
pub fn reject_dangerous_chars(value: &str, name: &str) -> Result<(), CliError> {
    for c in value.chars() {
        if c.is_control() {
            return Err(CliError::Validation(format!(
                "{name} contains invalid control characters"
            )));
        }
        if crate::printer::is_invisible(c) {
            return Err(CliError::Validation(format!(
                "{name} contains invalid Unicode characters"
            )));
        }
    }
    Ok(())
}

/// The arguments without the flags of `flags` that are given a blank value (`--flag ""` or `--flag=`), so that such a flag
/// reads as not given and clap falls back to the variable behind it, as it does for a flag that is not there.
pub fn without_blank_flags(
    args: impl IntoIterator<Item = std::ffi::OsString>,
    flags: &[&str],
) -> Vec<std::ffi::OsString> {
    let blank = |text: &str| text.trim().is_empty();
    let mut args = args.into_iter().peekable();
    let mut kept = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--" {
            kept.push(arg);
            kept.extend(args);
            break;
        }
        let text = arg.to_string_lossy().into_owned();
        match text.split_once('=') {
            Some((name, value)) if flags.contains(&name) && blank(value) => {}
            None if flags.contains(&text.as_str())
                && args
                    .peek()
                    .is_some_and(|next| blank(&next.to_string_lossy())) =>
            {
                args.next();
            }
            _ => kept.push(arg),
        }
    }
    kept
}

/// Takes the options that pick the environment or a URL out of the matches when their value is blank, so that a variable
/// set to nothing (as CI does for a variable it has not got) reads as not given, and no source is named for it.
pub fn drop_empty(matches: &mut clap::ArgMatches, ids: &[&str]) {
    for id in ids {
        if matches
            .try_get_one::<String>(id)
            .ok()
            .flatten()
            .is_some_and(|value| value.trim().is_empty())
        {
            matches.remove_one::<String>(id);
        }
    }
}
