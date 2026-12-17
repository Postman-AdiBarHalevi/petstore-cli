//! Reads the JSON of a flag, or of standard input when the flag is the request body.

use std::io::{IsTerminal, Read};

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::missing_parameters;
use crate::error::CliError;

/// The JSON of a flag, or of standard input when the flag is the request body: after a `-`, or when the flag was not given.
pub fn json<T: DeserializeOwned>(
    flag: &str,
    text: Option<String>,
    stdin: bool,
) -> Result<Option<T>, CliError> {
    let text = match text {
        Some(text) if stdin && text == "-" => Some(
            stdin_json()?
                .ok_or_else(|| CliError::Validation(format!("--{flag}: stdin was empty")))?,
        ),
        Some(text) => Some(text),
        None if stdin && !std::io::stdin().is_terminal() => stdin_json()?,
        None => None,
    };
    text.map(|text| parse(flag, text, stdin)).transpose()
}

/// What standard input holds, unless it holds only whitespace.
fn stdin_json() -> Result<Option<String>, CliError> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| CliError::Validation(format!("cannot read standard input: {error}")))?;
    Ok(Some(text).filter(|text| !text.trim().is_empty()))
}

pub fn missing(flag: &str, stdin: bool) -> CliError {
    CliError::Validation(if stdin {
        format!("missing --{flag}: pass it as JSON or on standard input")
    } else {
        format!("missing --{flag}")
    })
}

/// The body when flags gave fields of it: the JSON of `--json`, or an empty object, with each field the flags gave put in. A flag wins over `--json`.
///
/// `required` names the fields the spec requires, each with its flag and whether it may be `null` (then the key is enough), and `missing` the flags of other parameters that
/// nothing gave: they are all named in one error, so that the user is told everything that is left out at once.
pub fn merge_body(
    label: &str,
    text: Option<String>,
    stdin: bool,
    fields: Vec<(&'static str, &'static str, bool, Vec<String>)>,
    required: &[(&'static str, &'static str, bool)],
    body_required: bool,
    mut missing: Vec<String>,
) -> Result<Option<String>, CliError> {
    let given = fields.iter().any(|(_, _, _, values)| !values.is_empty());
    if !given && !body_required {
        return if missing.is_empty() {
            Ok(text)
        } else {
            Err(missing_parameters(missing))
        };
    }
    let base = json::<Value>(label, text, stdin)?;
    let had_input = base.is_some();
    let mut object = match base {
        Some(Value::Object(object)) => object,
        Some(_) if given => {
            return Err(CliError::Validation(
                "the JSON body must be an object when a field flag is given".into(),
            ))
        }
        Some(other) if missing.is_empty() => return Ok(Some(other.to_string())),
        Some(_) => return Err(missing_parameters(missing)),
        None => serde_json::Map::new(),
    };
    for (wire, kind, list, values) in fields {
        if values.is_empty() {
            continue;
        }
        let items = values
            .iter()
            .map(|text| field_value(wire, kind, text))
            .collect::<Result<Vec<_>, CliError>>()?;
        let value = if list {
            Value::Array(items)
        } else {
            items.into_iter().next().unwrap_or(Value::Null)
        };
        object.insert(wire.to_string(), value);
    }
    if !had_input && !given && required.is_empty() {
        return if missing.is_empty() {
            Ok(None)
        } else {
            Err(missing_parameters(missing))
        };
    }
    missing.extend(
        required
            .iter()
            .filter(|(wire, _, nullable)| {
                object
                    .get(*wire)
                    .map_or(true, |value| value.is_null() && !nullable)
            })
            .map(|(_, flag, _)| flag.to_string()),
    );
    if !missing.is_empty() {
        return Err(missing_parameters(missing));
    }
    Ok(Some(Value::Object(object).to_string()))
}

fn field_value(wire: &str, kind: &str, text: &str) -> Result<Value, CliError> {
    let bad = |expected: &str| {
        CliError::Validation(format!(
            "invalid value for the field {wire}: expected {expected}, got `{text}`"
        ))
    };
    match kind {
        "integer" => text
            .parse::<i64>()
            .map(Value::from)
            .map_err(|_| bad("an integer")),
        "number" => text
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .ok_or_else(|| bad("a number")),
        "boolean" => text
            .parse::<bool>()
            .map(Value::Bool)
            .map_err(|_| bad("true or false")),
        "json" => serde_json::from_str(text).map_err(|error| {
            CliError::Validation(format!("invalid value for the field {wire}: {error}"))
        }),
        _ => Ok(Value::String(text.to_string())),
    }
}

/// A flag that is not the body also takes a bare word, such as an enum value, besides JSON.
fn parse<T: DeserializeOwned>(flag: &str, text: String, body: bool) -> Result<T, CliError> {
    let value = match serde_json::from_str::<Value>(&text) {
        Ok(value) => value,
        Err(_) if !body => Value::String(text),
        Err(error) => return Err(CliError::Validation(format!("invalid --{flag}: {error}"))),
    };
    serde_json::from_value(value)
        .map_err(|error| CliError::Validation(format!("invalid --{flag}: {error}")))
}
