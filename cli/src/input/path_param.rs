//! Puts a path parameter into the URL as one segment.

use crate::error::CliError;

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
