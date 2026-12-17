//! Reads the enum value a flag names.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::CliError;

/// The enum value a flag names, which clap has checked against the values the spec allows.
pub fn variant<T: DeserializeOwned>(flag: &str, word: String) -> Result<T, CliError> {
    serde_json::from_value(Value::String(word))
        .map_err(|error| CliError::Validation(format!("invalid --{flag}: {error}")))
}
