//! Reads the bytes of a request body from where its flag points.

use std::io::Read;

use super::reject_dangerous_chars;
use crate::error::CliError;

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
