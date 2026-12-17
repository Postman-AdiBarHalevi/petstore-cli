//! Checks the value of a header parameter.

use super::reject_dangerous_chars;
use crate::error::CliError;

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
