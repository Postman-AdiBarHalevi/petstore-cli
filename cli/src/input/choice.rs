//! Checks the words `--params` gave for enum parameters.

use super::PARAMS_FLAG;
use crate::error::CliError;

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
