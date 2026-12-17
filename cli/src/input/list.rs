//! Reads the words of a list flag as the type of the list.

use super::words::words;
use crate::error::CliError;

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
