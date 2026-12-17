//! The error for required parameters that nothing gives.

use super::PARAMS_FLAG;
use crate::error::CliError;

/// The error for a required parameter that neither its flag nor `--params` gives.
pub fn missing_parameter(name: &str, flag: &str) -> CliError {
    CliError::Validation(format!(
        "Required parameter '{name}' is missing. Provide it via {flag} or {PARAMS_FLAG}"
    ))
}

/// The error for required parameters that nothing gives: all of them, in one message.
pub fn missing_parameters(flags: Vec<String>) -> CliError {
    CliError::Validation(format!("missing required parameters: {}", flags.join(", ")))
}

/// The flags whose value nothing gave. Each entry is a flag and whether a value was given.
#[allow(dead_code)]
pub fn unmet(given: &[(&str, bool)]) -> Vec<String> {
    given
        .iter()
        .filter(|(_, given)| !given)
        .map(|(flag, _)| flag.to_string())
        .collect()
}

/// Fails, naming every flag whose value nothing gave.
#[allow(dead_code)]
pub fn require(given: &[(&str, bool)]) -> Result<(), CliError> {
    let flags = unmet(given);
    if flags.is_empty() {
        Ok(())
    } else {
        Err(missing_parameters(flags))
    }
}
