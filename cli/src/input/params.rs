//! The parameters `--params` gave.

use serde_json::Value;

use super::{params_object, PARAMS_FLAG};
use crate::error::CliError;

/// The parameters `--params` gave. Their values have the last word over the flags of the same parameters.
pub struct Params(serde_json::Map<String, Value>);

impl Params {
    pub fn parse(text: Option<&str>, names: &[&str]) -> Result<Self, CliError> {
        params_object(text, names).map(Self)
    }

    /// Whether `--params` gives a value for the parameter.
    pub fn has(&self, name: &str) -> bool {
        self.0.get(name).is_some_and(|value| !value.is_null())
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
