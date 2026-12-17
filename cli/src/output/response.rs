//! `--format http`: the status line and the headers of the response the SDK got, printed before the body the command prints in
//! any other format. The SDK tells this module each response it gets; the last one is the answer of the command.

use std::sync::{Mutex, MutexGuard, PoisonError};

use petstore_sdk::core::{ResponseEvent, ResponseObserver};
use petstore_sdk::ClientConfig;

use crate::error::CliError;
use crate::printer::{self, Format};
use crate::Output;

const NOT_A_RESPONSE: &str = "--format http prints the response of one request, so it does not work with a command that streams events, prints pages, saves a file or sends no request";

static LAST: Mutex<Option<ResponseEvent>> = Mutex::new(None);

fn last() -> MutexGuard<'static, Option<ResponseEvent>> {
    LAST.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wanted() -> bool {
    printer::style().format == Format::Http
}

/// Stops a command that has no response to print, before it sends anything.
pub fn require(sends_one_request: bool) -> Result<(), CliError> {
    if wanted() && !sends_one_request {
        return Err(CliError::Validation(NOT_A_RESPONSE.to_string()));
    }
    Ok(())
}

/// Has the SDK tell this module each response it gets. In another format nothing is kept.
pub fn observe(config: &mut ClientConfig) {
    if wanted() {
        config.response_observer =
            Some(ResponseObserver::new(|event| *last() = Some(event.clone())));
    }
}

/// Takes the response the command got, before a hook that calls the API replaces it.
pub fn take() -> Option<ResponseEvent> {
    last().take()
}

/// Prints the head of the response of the command, and the body of an error response, which the command does not print. The
/// body of a result is printed by the command. A request that got no response, or an answer the CLI could not read, prints
/// nothing. What the server sent is printed without the characters that could act on the terminal.
///
/// `head` is the response of the command; `hook_head` is the last response a transform hook got by calling the API, if it did.
/// It applies only to an error of a transform hook: that error is the one the hook's call got when the status is the same, so
/// its head is printed, not the command's. A recover hook returns the command's own error, so it passes none.
pub fn print(
    head: Option<ResponseEvent>,
    hook_head: Option<ResponseEvent>,
    result: &Result<Output, CliError>,
) {
    if !wanted() {
        return;
    }
    let body = match result {
        Ok(_) => "",
        Err(CliError::Api { body, .. }) => body.trim_end(),
        Err(_) => return,
    };
    let head = match (result, hook_head) {
        (Err(CliError::Api { code, .. }), Some(hook)) if hook.status == *code => Some(hook),
        _ => head,
    };
    let Some(event) = head else { return };
    for text in render(&event, body) {
        printer::print_text(&text);
    }
}

/// What to print, a text at a time: the head, then the body when there is one. The head ends with a newline, so printing it
/// as a text leaves the blank line before the body.
fn render(event: &ResponseEvent, body: &str) -> Vec<String> {
    let mut texts = vec![printer::sanitize(&head(event))];
    if !body.is_empty() {
        texts.push(printer::sanitize(body));
    }
    texts
}

/// The status line and a line for each header, in the order they came, as `curl -i` prints them. It ends with a newline, so
/// that printing it as a line leaves the blank line before the body.
fn head(event: &ResponseEvent) -> String {
    let status = match event.reason.as_str() {
        "" => format!("{} {}", event.version, event.status),
        reason => format!("{} {} {reason}", event.version, event.status),
    };
    let headers = event
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}"));
    std::iter::once(status)
        .chain(headers)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}
