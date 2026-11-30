//! Reads what the flags and standard input carry into the types the SDK takes.

use std::io::{IsTerminal, Read};

use serde::de::DeserializeOwned;
use serde_json::Value;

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

/// The parameters `--params` gave. Their values have the last word over the flags of the same parameters.
pub struct Params(serde_json::Map<String, Value>);

impl Params {
    pub fn parse(text: Option<&str>, names: &[&str]) -> Result<Self, CliError> {
        params_object(text, names).map(Self)
    }

    /// The value of a parameter that takes one word: the one `--params` gives, else its flag. A string is the word as it is,
    /// any other JSON is the word as it is written, and it must read as the type of the flag.
    pub fn scalar<T: std::str::FromStr>(
        &self,
        name: &str,
        flag: Option<T>,
    ) -> Result<Option<T>, CliError>
    where
        T::Err: std::fmt::Display,
    {
        match self.0.get(name).filter(|value| !value.is_null()) {
            None => Ok(flag),
            Some(value) => {
                let word = word_of(value);
                word.parse().map(Some).map_err(|error| {
                    CliError::Validation(format!(
                        "invalid value '{word}' for '{name}' in {PARAMS_FLAG}: {error}"
                    ))
                })
            }
        }
    }

    /// The words of a list parameter: the items of the array `--params` gives, or its one value, else the words of its flag.
    pub fn words(&self, name: &str, flag: Option<Vec<String>>) -> Option<Vec<String>> {
        match self.0.get(name).filter(|value| !value.is_null()) {
            None => flag,
            Some(Value::Array(items)) => Some(items.iter().map(word_of).collect()),
            Some(value) => Some(vec![word_of(value)]),
        }
    }
}

/// A value of `--params` as the word a flag would take: a string as it is, any other JSON as it is written.
fn word_of(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

/// The word `--params` gave for an enum parameter, which must be one of the values the spec allows: clap checks a flag, but
/// not `--params`.
pub fn choice(
    name: &str,
    word: Option<String>,
    allowed: &[&str],
) -> Result<Option<String>, CliError> {
    word.map(|word| check_choice(name, word, allowed))
        .transpose()
}

fn check_choice(name: &str, word: String, allowed: &[&str]) -> Result<String, CliError> {
    if allowed.contains(&word.as_str()) {
        return Ok(word);
    }
    Err(CliError::Validation(format!(
        "invalid value '{word}' for '{name}' in {PARAMS_FLAG} [possible values: {}]",
        allowed.join(", ")
    )))
}

/// The error for a required parameter that neither its flag nor `--params` gives.
pub fn missing_parameter(name: &str, flag: &str) -> CliError {
    CliError::Validation(format!(
        "Required parameter '{name}' is missing. Provide it via {flag} or {PARAMS_FLAG}"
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

/// A path parameter as one segment of the URL, which the SDK puts in the path as it is: all but the unreserved characters
/// are percent-encoded, so that a `/`, `?`, `#` or `%` cannot reach into the path or the query. `.` and `..` are refused,
/// as the URL parser collapses them, encoded or not.
pub fn path_segment(name: &str, value: &str) -> Result<String, CliError> {
    if matches!(value, "." | "..") {
        return Err(CliError::Validation(format!(
            "Path parameter '{name}' produced a WHATWG dot-segment ('{value}') that would be collapsed during URL normalization"
        )));
    }
    let mut segment = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                segment.push(char::from(byte))
            }
            _ => segment.push_str(&format!("%{byte:02X}")),
        }
    }
    Ok(segment)
}

/// A header parameter, or a list of them, as it came when no text of it holds a character that `reject_dangerous_chars`
/// refuses.
pub fn header_value<T: Texts>(value: T) -> Result<T, CliError> {
    value
        .texts()
        .into_iter()
        .try_for_each(|text| reject_dangerous_chars(text, "header value"))?;
    Ok(value)
}

/// The texts a header parameter holds: one, none, or a list of them.
pub trait Texts {
    fn texts(&self) -> Vec<&str>;
}

impl Texts for String {
    fn texts(&self) -> Vec<&str> {
        vec![self]
    }
}

impl Texts for Vec<String> {
    fn texts(&self) -> Vec<&str> {
        self.iter().map(String::as_str).collect()
    }
}

impl<T: Texts> Texts for Option<T> {
    fn texts(&self) -> Vec<&str> {
        self.as_ref().map_or_else(Vec::new, Texts::texts)
    }
}

/// The enum value a flag names, which clap has checked against the values the spec allows.
pub fn variant<T: DeserializeOwned>(flag: &str, word: String) -> Result<T, CliError> {
    serde_json::from_value(Value::String(word))
        .map_err(|error| CliError::Validation(format!("invalid --{flag}: {error}")))
}

/// The words a list flag was given, with each word that is a JSON array replaced by its items: `--tag '["a","b"]'` is
/// `--tag a --tag b`. A word that is any other JSON, or no JSON, stays one word.
pub fn words(given: Vec<String>) -> Vec<String> {
    given
        .into_iter()
        .flat_map(|word| match serde_json::from_str::<Value>(&word) {
            Ok(Value::Array(items)) => items.into_iter().map(text_of).collect(),
            _ => vec![word],
        })
        .collect()
}

fn text_of(item: Value) -> String {
    match item {
        Value::String(text) => text,
        other => other.to_string(),
    }
}

/// The values of a list flag: each word is read as the type of the list reads a word of a flag, so that `7` is a number,
/// `seven` is refused for a list of numbers, and a list of strings keeps every word as it is.
pub fn list<T: std::str::FromStr>(flag: &str, given: Vec<String>) -> Result<Vec<T>, CliError>
where
    T::Err: std::fmt::Display,
{
    words(given)
        .into_iter()
        .map(|word| {
            word.parse().map_err(|error| {
                CliError::Validation(format!("invalid value '{word}' for '--{flag}': {error}"))
            })
        })
        .collect()
}

/// The JSON of a flag as `json` reads it, which must also fit the JSON Schema the spec gives it: the types, enum values
/// and required properties the SDK type alone would let through.
pub fn typed_json<T: DeserializeOwned>(
    flag: &str,
    text: Option<String>,
    stdin: bool,
    shape: &str,
) -> Result<Option<T>, CliError> {
    let Some(mut value) = json::<Value>(flag, text, stdin)? else {
        return Ok(None);
    };
    let shape: Value = serde_json::from_str(shape)
        .map_err(|error| CliError::other(format!("invalid shape of --{flag}: {error}")))?;
    check(&value, &shape, &shape["$defs"], "")
        .map_err(|message| CliError::Validation(format!("invalid --{flag}: {message}")))?;
    prune(&mut value, &shape, &shape["$defs"]);
    serde_json::from_value(value)
        .map(Some)
        .map_err(|error| CliError::Validation(format!("invalid --{flag}: {error}")))
}

fn check(value: &Value, shape: &Value, defs: &Value, path: &str) -> Result<(), String> {
    // A reference carries the nullable of the place that names it, the definition its own.
    let mut nullable = shape["nullable"].as_bool() == Some(true);
    let shape = match shape["$ref"]
        .as_str()
        .and_then(|name| name.strip_prefix("#/$defs/"))
    {
        Some(name) => &defs[name],
        None => shape,
    };
    nullable |= shape["nullable"].as_bool() == Some(true);
    if value.is_null() && nullable {
        return Ok(());
    }
    if let Some(allowed) = shape["enum"].as_array() {
        if allowed.contains(value) {
            return Ok(());
        }
        let names: Vec<String> = allowed
            .iter()
            .map(|name| {
                name.as_str()
                    .map_or_else(|| name.to_string(), str::to_string)
            })
            .collect();
        return Err(format!(
            "{}{value} is not one of {}",
            at(path),
            names.join(", ")
        ));
    }
    let Some(kind) = shape["type"].as_str() else {
        return Ok(());
    };
    let (fits, wanted) = match kind {
        "string" => (value.is_string(), "a string"),
        "integer" => (value.is_i64() || value.is_u64(), "an integer"),
        "number" => (value.is_number(), "a number"),
        "boolean" => (value.is_boolean(), "a boolean"),
        "array" => (value.is_array(), "an array"),
        "object" => (value.is_object(), "an object"),
        _ => return Ok(()),
    };
    if !fits {
        return Err(format!(
            "{}expected {wanted}, found {}",
            at(path),
            found(value)
        ));
    }
    if let (Some(items), Some(item_shape)) = (value.as_array(), shape.get("items")) {
        for (index, item) in items.iter().enumerate() {
            check(item, item_shape, defs, &format!("{path}[{index}]"))?;
        }
    }
    if let Some(object) = value.as_object() {
        check_members(object, shape, defs, path)?;
    }
    Ok(())
}

fn check_members(
    object: &serde_json::Map<String, Value>,
    shape: &Value,
    defs: &Value,
    path: &str,
) -> Result<(), String> {
    let required: Vec<&str> = shape["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if let Some(name) = required.iter().find(|name| !object.contains_key(**name)) {
        return Err(format!("missing required property {}", member(path, name)));
    }
    for (name, value) in object {
        let property = shape["properties"].get(name);
        // The SDK reads a null optional property as unset.
        if property.is_some() && value.is_null() && !required.contains(&name.as_str()) {
            continue;
        }
        if let Some(member_shape) = property.or_else(|| shape.get("additionalProperties")) {
            check(value, member_shape, defs, &member(path, name))?;
        }
    }
    Ok(())
}

/// Drops what the SDK type of the body would have dropped: a property the spec does not name, and a null that is the value of
/// an optional property. What is sent is then what the type would have sent.
fn prune(value: &mut Value, shape: &Value, defs: &Value) {
    let shape = match shape["$ref"]
        .as_str()
        .and_then(|name| name.strip_prefix("#/$defs/"))
    {
        Some(name) => &defs[name],
        None => shape,
    };
    match value {
        Value::Array(items) => {
            if let Some(item_shape) = shape.get("items") {
                items
                    .iter_mut()
                    .for_each(|item| prune(item, item_shape, defs));
            }
        }
        Value::Object(object) => prune_members(object, shape, defs),
        _ => {}
    }
}

fn prune_members(object: &mut serde_json::Map<String, Value>, shape: &Value, defs: &Value) {
    let others = shape.get("additionalProperties");
    if let Some(properties) = shape["properties"]
        .as_object()
        .filter(|properties| !properties.is_empty())
    {
        let required: Vec<&str> = shape["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        object.retain(|name, value| match properties.get(name) {
            Some(_) => !value.is_null() || required.contains(&name.as_str()),
            None => others.is_some(),
        });
    }
    for (name, value) in object.iter_mut() {
        if let Some(member_shape) = shape["properties"].get(name).or(others) {
            prune(value, member_shape, defs);
        }
    }
}

fn member(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{path}.{name}")
    }
}

fn at(path: &str) -> String {
    if path.is_empty() {
        String::new()
    } else {
        format!("{path}: ")
    }
}

fn found(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// The bytes of a request body, read from where its flag points, as the flag's help describes: a file (`PATH` or
/// `@PATH`), standard input (`-` or `@-`), a file whose name starts with `@` (`\@PATH`), a file that must be UTF-8
/// (`@file://PATH`) or a file sent base64-encoded (`@data://PATH`).
pub fn body_bytes(flag: &str, source: &str) -> Result<Vec<u8>, CliError> {
    if let Some(rest) = source.strip_prefix("\\@") {
        return read_file(flag, &format!("@{rest}"));
    }
    let Some(rest) = source.strip_prefix('@') else {
        return if source == "-" {
            read_stdin(flag)
        } else {
            read_file(flag, source)
        };
    };
    if let Some(path) = rest.strip_prefix("file://") {
        let bytes = read_file(flag, path)?;
        if std::str::from_utf8(&bytes).is_err() {
            return Err(CliError::Validation(format!(
                "--{flag} '{path}': the file is not valid UTF-8 (use @data://{path} to send it base64-encoded)"
            )));
        }
        return Ok(bytes);
    }
    if let Some(path) = rest.strip_prefix("data://") {
        use base64::Engine;
        let encoded = base64::engine::general_purpose::STANDARD.encode(read_file(flag, path)?);
        return Ok(encoded.into_bytes());
    }
    if rest == "-" {
        read_stdin(flag)
    } else {
        read_file(flag, rest)
    }
}

fn read_file(flag: &str, path: &str) -> Result<Vec<u8>, CliError> {
    reject_dangerous_chars(path, &format!("--{flag}"))?;
    std::fs::read(path)
        .map_err(|error| CliError::Validation(format!("cannot read --{flag} '{path}': {error}")))
}

fn read_stdin(flag: &str) -> Result<Vec<u8>, CliError> {
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes).map_err(|error| {
        CliError::Validation(format!("cannot read --{flag} from standard input: {error}"))
    })?;
    Ok(bytes)
}
