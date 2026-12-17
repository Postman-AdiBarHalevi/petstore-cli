//! What goes wrong in a run: the error of the SDK or of a flag, the JSON object printed for it, its exit code, and the
//! `errors` command that lists the exit codes.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{json, Map, Value};

use petstore_sdk::ApiError;

use crate::printer::{colorize, sanitize, Format};

#[derive(Clone)]
pub enum CliError {
    /// The API answered with an error status. `details` is what the body says besides the message, and `body` is the body as
    /// the server sent it, which `--format http` prints.
    Api {
        code: u16,
        message: String,
        reason: String,
        details: Option<Value>,
        body: String,
    },
    /// A flag, the request body or the command line is not valid, so nothing was sent.
    Validation(String),
    /// A credential the command needs is not set, so nothing was sent.
    Auth(String),
    /// The request got no answer: the server is unreachable, or the connection broke.
    Network(String),
    /// The request got no answer in time. It is a network error in everything but this: a hook may tell it from the others,
    /// as a write that timed out may have been done.
    Timeout(String),
    /// The person stopped the run, for example by declining a confirmation. A custom command returns it, and a hook for the
    /// errors may write it its own way (`kind` is `cancelled`). A signal is not an error: see `Hooks::on_signal`.
    #[allow(dead_code)]
    Cancelled(String),
    Other(String),
}

impl CliError {
    pub const EXIT_CODE_API: i32 = 1;
    pub const EXIT_CODE_AUTH: i32 = 2;
    pub const EXIT_CODE_VALIDATION: i32 = 3;
    /// Kept for the parity with the table of Fern's CLI, which the scripts of its users know: this CLI never exits with it.
    pub const EXIT_CODE_DISCOVERY: i32 = 4;
    pub const EXIT_CODE_OTHER: i32 = 5;
    pub const EXIT_CODE_NETWORK: i32 = 5;

    fn api(code: u16, message: impl Into<String>, reason: impl Into<String>, body: &str) -> Self {
        Self::Api {
            code,
            message: message.into(),
            reason: reason.into(),
            details: None,
            body: body.to_string(),
        }
    }

    pub fn other(message: impl ToString) -> Self {
        Self::Other(message.to_string())
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Api { .. } => Self::EXIT_CODE_API,
            Self::Auth(_) => Self::EXIT_CODE_AUTH,
            Self::Validation(_) => Self::EXIT_CODE_VALIDATION,
            Self::Network(_) | Self::Timeout(_) => Self::EXIT_CODE_NETWORK,
            Self::Other(_) => Self::EXIT_CODE_OTHER,
            Self::Cancelled(_) => Self::EXIT_CODE_OTHER,
        }
    }

    /// What went wrong, in a word that stays the same: `reason` of an API error is whatever the service calls it.
    fn kind(&self) -> &'static str {
        match self {
            Self::Api { .. } => "api",
            Self::Validation(_) => "validation",
            Self::Auth(_) => "auth",
            Self::Network(_) | Self::Timeout(_) => "network",
            Self::Cancelled(_) => "cancelled",
            Self::Other(_) => "other",
        }
    }

    /// Whether the same request can succeed later with no change: the server was busy or out of reach. A bad flag, a
    /// missing credential or a refusal by the API stays wrong until someone changes it.
    fn retryable(&self) -> bool {
        match self {
            Self::Api { code, .. } => matches!(code, 408 | 429 | 500..=599),
            Self::Network(_) | Self::Timeout(_) => true,
            Self::Validation(_) | Self::Auth(_) | Self::Cancelled(_) | Self::Other(_) => false,
        }
    }

    /// The object printed on standard error: `{"error": {...}}`. `code` is the HTTP status, so it is left out when
    /// the request got no answer. `kind` and `retryable` are there for a program that decides what to do next.
    pub fn to_json(&self) -> Value {
        let mut error = match self {
            Self::Api {
                code,
                message,
                reason,
                details,
                ..
            } => {
                let mut error = json!({ "code": code, "message": message, "reason": reason });
                if let Some(details) = details {
                    error["details"] = details.clone();
                }
                error
            }
            Self::Validation(text) => {
                // A usage error of clap is a sentence, a tip, a usage line and boilerplate: each gets a field.
                let usage = UsageText::parse(text);
                let mut error =
                    json!({ "code": 400, "message": usage.message, "reason": "validationError" });
                if let Some(help) = usage.help {
                    error["help"] = json!(help);
                }
                if let Some(usage) = usage.usage {
                    error["usage"] = json!(usage);
                }
                if !usage.missing.is_empty() {
                    error["missing"] = json!(usage.missing);
                }
                error
            }
            Self::Auth(message) => {
                json!({ "code": 401, "message": message, "reason": "authError" })
            }
            Self::Network(message) | Self::Timeout(message) => {
                json!({ "message": message, "reason": "networkError" })
            }
            Self::Cancelled(message) => json!({ "message": message, "reason": "cancelled" }),
            Self::Other(message) => {
                json!({ "code": 500, "message": message, "reason": "internalError" })
            }
        };
        error["kind"] = json!(self.kind());
        error["retryable"] = json!(self.retryable());
        json!({ "error": error })
    }

    /// The error for a person, with the kind of it in colour: the message, then what else the error has to say.
    pub fn to_human(&self) -> String {
        let (label, color) = match self {
            Self::Api { .. } => ("error[api]:", "31"),
            Self::Validation(_) => ("error[validation]:", "33"),
            Self::Auth(_) => ("error[auth]:", "31"),
            Self::Network(_) | Self::Timeout(_) => ("error[network]:", "31"),
            Self::Cancelled(_) => ("cancelled:", "33"),
            Self::Other(_) => ("error:", "31"),
        };
        let error = &self.to_json()["error"];
        let text = |key: &str| sanitize(error[key].as_str().unwrap_or_default());
        let mut first = format!("{} {}", colorize(label, color), text("message"));
        // A reason that only repeats the status says nothing the label and the message do not.
        if let Self::Api { code, reason, .. } = self {
            if reason != http_status_reason(*code) {
                first.push_str(&format!(" ({})", sanitize(reason)));
            }
        }
        let mut lines = vec![first];
        if error["help"].is_string() {
            lines.push(format!("  {}", text("help")));
        }
        if error["usage"].is_string() {
            lines.push(format!("  usage: {}", text("usage")));
        }
        if let (Self::Api { code, reason, .. }, Some(details)) = (self, error.get("details")) {
            lines.extend(human_details(details, *code, reason));
        }
        lines.join("\n")
    }
}

/// What the CLI knows about an error, for a hook that writes the error its own way: the same facts as the JSON object printed
/// by default, and the exit code.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct ErrorReport {
    /// What went wrong, in a word that stays the same: `api`, `validation`, `auth`, `network`, `cancelled` or `other`.
    pub kind: &'static str,
    pub message: String,
    /// The HTTP status of the answer, unset when the request got none: only an error of the API has one.
    pub status: Option<u16>,
    /// What the service calls the error, or the CLI's own word for it.
    pub reason: String,
    /// The flags a command lacks, when it lacks required ones.
    pub missing: Vec<String>,
    pub help: Option<String>,
    pub usage: Option<String>,
    /// What the body of an API error says besides its message.
    pub details: Option<Value>,
    pub retryable: bool,
    /// The request got no answer in time.
    pub timed_out: bool,
    /// The HTTP method of the request of the command, such as `POST`, while the command sends it and reads its response, which
    /// for a stream or a download lasts until the run ends. Unset for an error of anything else: a flag, a custom command, or a
    /// request that a hook sent after the response was read.
    pub method: Option<String>,
    pub exit_code: i32,
}

/// How a hook writes an error. A part left unset stays as the CLI writes it.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct Formatted {
    /// The object printed on standard error when the format is not a table.
    pub json: Option<Value>,
    /// The text printed on standard error for a person, with `--format table`.
    pub human: Option<String>,
    pub exit_code: Option<i32>,
}

pub type ErrorFormat = Rc<dyn Fn(&ErrorReport) -> Option<Formatted>>;

thread_local! {
    static FORMAT: RefCell<Option<ErrorFormat>> = const { RefCell::new(None) };
}

/// The method of the request that is being sent or read. Any thread may read it: a hook for a signal runs on another thread
/// than the command.
struct Request(Mutex<Option<&'static str>>);

impl Request {
    const fn new() -> Self {
        Self(Mutex::new(None))
    }

    fn slot(&self) -> MutexGuard<'_, Option<&'static str>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

static REQUEST: Request = Request::new();

/// Notes the HTTP method of the request a command is about to send, for the `method` of an `ErrorReport` and of a
/// `SignalReport`.
pub fn sending(method: &'static str) {
    *REQUEST.slot() = Some(method);
}

/// Forgets the method once the response of the command is read, so that a request a hook sends afterwards does not report it.
/// A stream or a download is read after the command returns, so it keeps the method until the run ends.
pub fn sent() {
    *REQUEST.slot() = None;
}

/// The method of the request that is on its way or whose response is being read, if there is one.
pub fn in_flight() -> Option<&'static str> {
    *REQUEST.slot()
}

/// A signal of the terminal or of the system that a hook may answer (`Hooks::on_signal`). Nobody can catch `kill -9`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Signal {
    /// Ctrl+C, on every system.
    Interrupt,
    /// `kill`, a container that stops, a CI job that is cancelled. Only on Unix.
    Terminate,
    /// The terminal window closes, or an SSH session drops. Only on Unix.
    Hangup,
    /// Ctrl+\. Only on Unix.
    Quit,
}

impl Signal {
    /// The number a shell adds to 128 for a program that the signal ended.
    pub fn number(self) -> i32 {
        match self {
            Self::Hangup => 1,
            Self::Interrupt => 2,
            Self::Quit => 3,
            Self::Terminate => 15,
        }
    }
}

/// What a hook for a signal knows when the signal arrives.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct SignalReport {
    pub signal: Signal,
    /// The HTTP method of the request that is on its way or whose response is being read, such as `POST`. Unset when the
    /// signal came before any request went out, or after the response was read, and while a custom command or a hook sends a
    /// request without calling `error::sending` and `error::sent`.
    pub method: Option<String>,
}

/// How a hook ends the run for a signal.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Ended {
    /// The object printed on standard error when the format is not a table.
    pub json: Option<Value>,
    /// The text printed on standard error for a person, with `--format table`.
    pub human: Option<String>,
    pub exit_code: i32,
}

/// A hook for a signal. It runs on a thread of its own, while the command may be waiting for a key, so it is a plain function
/// and not a closure that holds state. It answers `None` to end the run as a signal does without the CLI: with
/// 128 plus the number of the signal, and nothing printed.
pub type SignalHook = fn(&SignalReport) -> Option<Ended>;

/// What `ended` prints on standard error in `format`, if anything.
pub fn ended_text(ended: &Ended, format: Format) -> Option<String> {
    match format {
        Format::Table => ended.human.clone(),
        _ => ended.json.as_ref().map(Value::to_string),
    }
}

/// Makes `format` the hook that writes the errors of the run. The run is on one thread, which is the one that prints.
#[allow(dead_code)]
pub fn set_format(format: Option<ErrorFormat>) {
    FORMAT.with(|slot| *slot.borrow_mut() = format);
}

impl CliError {
    /// The facts of the error for a hook.
    #[allow(dead_code)]
    pub fn report(&self) -> ErrorReport {
        let error = &self.to_json()["error"];
        let text = |key: &str| error[key].as_str().map(str::to_string);
        ErrorReport {
            kind: self.kind(),
            message: text("message").unwrap_or_default(),
            status: match self {
                Self::Api { code, .. } => Some(*code),
                _ => None,
            },
            reason: text("reason").unwrap_or_default(),
            missing: error["missing"]
                .as_array()
                .map(|flags| {
                    flags
                        .iter()
                        .filter_map(|flag| flag.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            help: text("help"),
            usage: text("usage"),
            details: error.get("details").cloned(),
            retryable: self.retryable(),
            timed_out: matches!(self, Self::Timeout(_)),
            method: in_flight().map(str::to_string),
            exit_code: self.exit_code(),
        }
    }

    /// How the hook writes the error, or nothing set when there is no hook or it leaves the error alone.
    pub fn formatted(&self) -> Formatted {
        FORMAT
            .with(|slot| slot.borrow().clone())
            .and_then(|format| format(&self.report()))
            .unwrap_or_default()
    }
}

impl From<ApiError> for CliError {
    fn from(error: ApiError) -> Self {
        match error {
            ApiError::Http { status, message } => api_error_from_body(status, &message),
            ApiError::Network(_) | ApiError::StreamTerminated | ApiError::StreamTimeout => {
                let chain = error_chain(&error);
                // The label of a person's line and the `kind` of the object already say it is the network.
                let chain = chain.strip_prefix("Network error: ").unwrap_or(&chain);
                let message = with_certificate_hint(without_secrets(chain));
                match &error {
                    ApiError::StreamTimeout => Self::Timeout(message),
                    ApiError::Network(source) if source.is_timeout() => Self::Timeout(message),
                    _ => Self::Network(message),
                }
            }
            other => Self::Other(without_secrets(&other.to_string())),
        }
    }
}

impl From<serde_json::Error> for CliError {
    fn from(error: serde_json::Error) -> Self {
        Self::Other(error.to_string())
    }
}

/// The text with the query, the fragment and the credentials of each URL left out: a key may travel in any of them, and
/// an error message is copied into logs and chats.
pub(crate) fn without_secrets(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (head, tail) = rest.split_at(at + 3);
        clean.push_str(head);
        let end = tail
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | '"' | '\'' | '>'))
            .unwrap_or(tail.len());
        let (url, after) = tail.split_at(end);
        let url = url.find(['?', '#']).map_or(url, |end| &url[..end]);
        let (authority, path) = url.split_at(url.find('/').unwrap_or(url.len()));
        clean.push_str(
            authority
                .rsplit_once('@')
                .map_or(authority, |(_, host)| host),
        );
        clean.push_str(path);
        rest = after;
    }
    clean.push_str(rest);
    clean
}

/// The message, told what to do when the certificate of the server is refused. The words of the refusal differ by system.
pub(crate) fn with_certificate_hint(message: String) -> String {
    if message.contains("invalid peer certificate") {
        return format!("{message} (if the certificate comes from your company, set PETSTORE_CA_BUNDLE to a PEM file with the certificate that signed it)");
    }
    message
}

/// The error and its sources, joined: the reason a connection failed sits a few levels below the first line.
pub(crate) fn error_chain(error: &dyn std::error::Error) -> String {
    let mut parts = vec![error.to_string()];
    let mut source = error.source();
    while let Some(cause) = source {
        let text = cause.to_string();
        if !parts.last().is_some_and(|last| last.contains(&text)) {
            parts.push(text);
        }
        source = cause.source();
    }
    parts.join(": ")
}

fn http_status_reason(status: u16) -> &'static str {
    match status {
        400 => "badRequest",
        401 => "unauthorized",
        403 => "forbidden",
        404 => "notFound",
        408 => "requestTimeout",
        409 => "conflict",
        422 => "unprocessableEntity",
        429 => "rateLimited",
        500 => "internalServerError",
        502 => "badGateway",
        503 => "serviceUnavailable",
        504 => "gatewayTimeout",
        _ => "httpError",
    }
}

/// The error of an HTTP response: the message and reason that services put in their bodies in the shapes they use
/// (`{"message"}`, `{"detail"}`, `{"title"}`, `{"error": "..."}` with `error_description`, `{"error": {...}}`, a bare
/// string), and the rest of the body in `details`. `code` is always the HTTP status, never the body's own.
fn api_error_from_body(status: u16, body: &str) -> CliError {
    let Ok(parsed) = serde_json::from_str::<Value>(body) else {
        return non_json_api_error(status, body);
    };
    if let Value::String(text) = &parsed {
        if !text.trim().is_empty() {
            return CliError::api(status, text.trim(), http_status_reason(status), body);
        }
    }
    // The fields sit one level down under `error` or `detail`, or in the first entry of a list of problems.
    let prefix: Vec<Segment> = ["error", "detail"]
        .into_iter()
        .find(|key| parsed.get(key).is_some_and(Value::is_object))
        .map(|key| vec![Segment::Key(key.to_string())])
        .or_else(|| parsed.as_array()?.first().map(|_| vec![Segment::Index(0)]))
        .unwrap_or_default();
    let scope = follow(&parsed, &prefix).unwrap_or(&parsed);
    // A string `code` is a symbolic reason, not a status: so is the `type` of Stripe and ElevenLabs.
    let reason = first_problem(scope)
        .and_then(|(_, problem)| text_field(problem, "reason"))
        .or_else(|| text_field(scope, "reason"))
        .or_else(|| text_field(scope, "code"))
        .or_else(|| text_field(scope, "type"))
        .unwrap_or_else(|| http_status_reason(status).to_string());
    let located = message_from(scope);
    let message = located.as_ref().map_or_else(
        || format!("HTTP {status} {reason}"),
        |located| located.text.clone(),
    );
    // What the message already says is not repeated: it is removed by its path, so that an equal text elsewhere stays.
    let details = match located {
        Some(located) => {
            let path: Vec<Segment> = prefix.into_iter().chain(located.path).collect();
            prune(remove_at(parsed, &path))
        }
        None => prune(parsed),
    };
    CliError::Api {
        code: status,
        message,
        reason,
        details,
        body: body.to_string(),
    }
}

/// A body that is not JSON: empty, a line from a proxy, or a page. A page is no message, so it moves to `details`.
fn non_json_api_error(status: u16, body: &str) -> CliError {
    let reason = http_status_reason(status);
    let text = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return CliError::api(status, format!("HTTP {status} {reason}"), reason, body);
    }
    if text.starts_with('<') || text.len() > MAX_MESSAGE_BYTES {
        return CliError::Api {
            code: status,
            message: format!(
                "HTTP {status} {reason} (non-JSON response, {} bytes)",
                body.len()
            ),
            reason: reason.to_string(),
            details: Some(json!({ "body": truncate(&text, MAX_MESSAGE_BYTES) })),
            body: body.to_string(),
        };
    }
    CliError::api(status, text, reason, body)
}

const MAX_MESSAGE_BYTES: usize = 500;

fn truncate(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}… ({} bytes total)", &text[..end], text.len())
}

enum Segment {
    Key(String),
    Index(usize),
}

/// The message of a body and where it was read from.
struct Located {
    text: String,
    path: Vec<Segment>,
}

fn follow<'a>(value: &'a Value, path: &[Segment]) -> Option<&'a Value> {
    path.iter().try_fold(value, |value, segment| match segment {
        Segment::Key(key) => value.get(key),
        Segment::Index(index) => value.get(index),
    })
}

fn remove_at(mut value: Value, path: &[Segment]) -> Value {
    let Some((last, parents)) = path.split_last() else {
        return value;
    };
    let mut cursor = &mut value;
    for segment in parents {
        let next = match (cursor, segment) {
            (Value::Object(map), Segment::Key(key)) => map.get_mut(key),
            (Value::Array(items), Segment::Index(index)) => items.get_mut(*index),
            _ => None,
        };
        match next {
            Some(next) => cursor = next,
            None => return value,
        }
    }
    match (cursor, last) {
        (Value::Object(map), Segment::Key(key)) => {
            map.remove(key);
        }
        (Value::Array(items), Segment::Index(index)) if *index < items.len() => {
            items.remove(*index);
        }
        _ => {}
    }
    value
}

/// The value without the objects and lists that hold nothing, or `None` when nothing is left.
fn prune(value: Value) -> Option<Value> {
    match value {
        Value::Object(map) => {
            let kept: serde_json::Map<String, Value> = map
                .into_iter()
                .filter_map(|(key, value)| prune(value).map(|value| (key, value)))
                .collect();
            (!kept.is_empty()).then_some(Value::Object(kept))
        }
        Value::Array(items) => {
            let kept: Vec<Value> = items.into_iter().filter_map(prune).collect();
            (!kept.is_empty()).then_some(Value::Array(kept))
        }
        other => Some(other),
    }
}

fn text_field(scope: &Value, key: &str) -> Option<String> {
    scope
        .get(key)?
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// The first entry of a list of problems, with the key of the list.
fn first_problem(scope: &Value) -> Option<(&'static str, &Value)> {
    ["errors", "detail"]
        .into_iter()
        .filter_map(|key| Some((key, scope.get(key)?.as_array()?)))
        .find_map(|(key, items)| items.first().map(|first| (key, first)))
}

fn message_from(scope: &Value) -> Option<Located> {
    for key in [
        "message",
        "msg",
        "detail",
        "title",
        "error_description",
        "error",
    ] {
        if let Some(text) = text_field(scope, key) {
            return Some(Located {
                text,
                path: vec![Segment::Key(key.to_string())],
            });
        }
    }
    let (key, first) = first_problem(scope)?;
    let prefix = vec![Segment::Key(key.to_string()), Segment::Index(0)];
    match first.as_str() {
        Some(text) => Some(Located {
            text: text.to_string(),
            path: prefix,
        }),
        None => message_from(first).map(|inner| Located {
            text: inner.text,
            path: prefix.into_iter().chain(inner.path).collect(),
        }),
    }
}

const FIX_KEYS: [&str; 4] = ["remediation", "hint", "fix", "suggestion"];
const REQUEST_ID_KEYS: [&str; 5] = [
    "requestId",
    "request_id",
    "requestID",
    "traceId",
    "trace_id",
];
const PROBLEM_TEXT_KEYS: [&str; 6] = ["message", "msg", "detail", "title", "error", "description"];
const PROBLEM_PLACE_KEYS: [&str; 5] = ["pointer", "path", "field", "parameter", "param"];

/// What the API sent besides its message, as lines for a person: each problem of an `errors` list, the fix it suggests
/// and the id of the request. What only restates the first line is left out: the `code` or `reason` it shows, a
/// `status` equal to the HTTP status, a `retryable` of `false`, and the `type` and `title` of a problem-details body
/// (its `type` is a URL). What is not recognised stays in a `details:` line, so nothing is hidden.
fn human_details(details: &Value, status: u16, reason: &str) -> Vec<String> {
    let Value::Object(fields) = details else {
        return vec![format!("  details: {}", sanitize(&details.to_string()))];
    };
    let mut rest = fields.clone();
    let mut lines = problem_lines(&mut rest);
    lines.extend(take_text(&mut rest, &FIX_KEYS).map(|fix| format!("  fix: {}", one_line(&fix))));
    lines.extend(
        take_text(&mut rest, &REQUEST_ID_KEYS).map(|id| format!("  request id: {}", one_line(&id))),
    );
    if rest
        .get("type")
        .and_then(Value::as_str)
        .is_some_and(|url| url.contains("://"))
    {
        rest.remove("type");
        rest.remove("title");
    }
    if rest.get("status").and_then(Value::as_u64) == Some(u64::from(status)) {
        rest.remove("status");
    }
    if rest.get("retryable") == Some(&Value::Bool(false)) {
        rest.remove("retryable");
    }
    for key in ["code", "reason"] {
        if rest.get(key).and_then(Value::as_str) == Some(reason) {
            rest.remove(key);
        }
    }
    if !rest.is_empty() {
        lines.push(format!(
            "  details: {}",
            sanitize(&Value::Object(rest).to_string())
        ));
    }
    lines
}

/// A line for each entry of `errors`. The list stays in `rest` unless every entry fits in a line.
fn problem_lines(rest: &mut Map<String, Value>) -> Vec<String> {
    let Some(Value::Array(items)) = rest.get("errors") else {
        return Vec::new();
    };
    match items
        .iter()
        .map(problem_line)
        .collect::<Option<Vec<String>>>()
    {
        Some(lines) => {
            rest.remove("errors");
            lines
        }
        None => Vec::new(),
    }
}

/// `file, line 3, /pointer: what is wrong (code)`, with the parts that the entry has. An entry that has more to say than
/// that, such as a severity or a second text, gets no line, so that none of it is lost.
fn problem_line(item: &Value) -> Option<String> {
    let mut entry = match item {
        Value::String(text) => return Some(format!("  {}", one_line(text))),
        Value::Object(fields) => fields.clone(),
        _ => return None,
    };
    let text = take_text(&mut entry, &PROBLEM_TEXT_KEYS)?;
    let mut place: Vec<String> = take_text(&mut entry, &["file"]).into_iter().collect();
    place.extend(take_number(&mut entry, "line").map(|line| format!("line {line}")));
    place.extend(take_text(&mut entry, &PROBLEM_PLACE_KEYS));
    let place = if place.is_empty() {
        String::new()
    } else {
        format!("{}: ", place.join(", "))
    };
    let code = take_text(&mut entry, &["code", "reason"]).map(|code| format!(" ({code})"));
    entry.is_empty().then(|| {
        format!(
            "  {}",
            one_line(&format!("{place}{text}{}", code.unwrap_or_default()))
        )
    })
}

/// The text under the first of `keys` that has some, which is taken out of `rest`.
fn take_text(rest: &mut Map<String, Value>, keys: &[&str]) -> Option<String> {
    let key = keys.iter().find(|key| {
        rest.get(**key)
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty())
    })?;
    match rest.remove(*key)? {
        Value::String(text) => Some(text),
        _ => None,
    }
}

/// The whole number under `key`, which is taken out of `rest`.
fn take_number(rest: &mut Map<String, Value>, key: &str) -> Option<u64> {
    let number = rest.get(key)?.as_u64()?;
    rest.remove(key);
    Some(number)
}

/// The text on one line: a newline from the server must not start a line that looks like one of ours.
fn one_line(text: &str) -> String {
    sanitize(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// How clap starts the message of a command that lacks flags it requires: one per line follows.
const MISSING_ARGUMENTS: &str = "the following required arguments were not provided";

/// The flag that `input::missing_parameter` names in "Required parameter 'x' is missing. Provide it via --x or --params".
fn missing_parameter_flag(text: &str) -> Option<String> {
    let (_, via) = text
        .trim()
        .strip_prefix("Required parameter '")?
        .split_once("Provide it via ")?;
    Some(
        via.split_once(" or ")
            .map_or(via, |(flag, _)| flag)
            .to_string(),
    )
}

/// The flags that `input::missing_parameters` names in "missing required parameters: --a, --b", or the one that
/// `input::missing_parameter` names.
fn missing_flags(text: &str) -> Vec<String> {
    match text.trim().strip_prefix("missing required parameters: ") {
        Some(list) => list.split(", ").map(str::to_string).collect(),
        None => missing_parameter_flag(text).into_iter().collect(),
    }
}

/// The text of a clap error, split into the message, the tips and the usage line.
struct UsageText {
    message: String,
    help: Option<String>,
    usage: Option<String>,
    /// The flags clap says are required and were not given, as clap writes them: `--id`, or `<ID>` for a positional.
    missing: Vec<String>,
}

impl UsageText {
    fn parse(text: &str) -> Self {
        let trimmed = text.trim_start();
        let from_clap = trimmed.starts_with("error:")
            || trimmed.starts_with("Usage:")
            || text.contains("\nUsage:");
        if !from_clap {
            let missing = missing_flags(text);
            return Self {
                message: text.trim().to_string(),
                help: None,
                usage: None,
                missing,
            };
        }
        let mut message = None;
        let mut help = Vec::new();
        let mut missing = Vec::new();
        let mut usage = Vec::new();
        // The usage runs to the next blank line: clap wraps a long one.
        let mut in_usage = false;
        for line in text.lines().map(str::trim) {
            if line.is_empty() {
                in_usage = false;
            } else if let Some(rest) = line.strip_prefix("Usage:") {
                in_usage = true;
                usage.push(rest.trim().to_string());
            } else if in_usage {
                usage.push(line.to_string());
            } else if let Some(rest) = line.strip_prefix("tip:") {
                help.push(rest.trim().to_string());
            } else if line.starts_with("For more information, try") {
                continue;
            } else if message.is_none() {
                message = Some(
                    line.strip_prefix("error:")
                        .unwrap_or(line)
                        .trim()
                        .to_string(),
                );
            } else {
                if message
                    .as_deref()
                    .is_some_and(|message| message.starts_with(MISSING_ARGUMENTS))
                {
                    missing.extend(line.split_whitespace().next().map(str::to_string));
                }
                help.push(line.to_string());
            }
        }
        Self {
            message: message.unwrap_or_else(|| text.trim().to_string()),
            help: (!help.is_empty()).then(|| help.join(" ")),
            usage: (!usage.is_empty()).then(|| usage.join(" ")),
            missing,
        }
    }
}

/// Every exit code but 0, with its category and what it means.
const EXIT_CODES: [(i32, &str, &str); 5] = [
    (
        CliError::EXIT_CODE_API,
        "api",
        "API returned a non-success HTTP status",
    ),
    (
        CliError::EXIT_CODE_AUTH,
        "auth",
        "Authentication failed or credentials missing",
    ),
    (
        CliError::EXIT_CODE_VALIDATION,
        "validation",
        "Invalid arguments or request body",
    ),
    (
        CliError::EXIT_CODE_DISCOVERY,
        "discovery",
        "Schema loading or endpoint resolution failed",
    ),
    (
        CliError::EXIT_CODE_OTHER,
        "other",
        "Unexpected internal error",
    ),
];

fn exit_codes_json() -> Value {
    let success = json!({ "code": 0, "category": "success", "description": "Command completed successfully" });
    let failures = EXIT_CODES
        .iter()
        .map(|(code, category, description)| json!({ "code": code, "category": category, "description": description }));
    let codes: Vec<Value> = std::iter::once(success).chain(failures).collect();
    json!({ "exit_codes": codes })
}

fn exit_codes_table() -> String {
    let mut lines = vec!["Exit codes:".to_string(), String::new()];
    lines.push(format!("  {:<6}  {:<14}  DESCRIPTION", "CODE", "CATEGORY"));
    for (code, category, description) in EXIT_CODES {
        lines.push(format!("  {code:<6}  {category:<14}  {description}"));
    }
    lines.push(String::new());
    lines.push("Exit code 0 means success. Any non-zero code indicates an error.".to_string());
    lines.join("\n")
}

/// The `errors` command: the exit codes as a table, which is also what `--format table` and `--human` ask for, as
/// indented JSON for `--format json`, or in the other format that was asked for.
pub fn print_exit_codes(format: Option<Format>) {
    match format {
        None | Some(Format::Table) => crate::printer::print_text(&exit_codes_table()),
        Some(Format::Json) => crate::printer::print_text(
            &serde_json::to_string_pretty(&exit_codes_json()).unwrap_or_default(),
        ),
        Some(_) => {
            crate::printer::print_value(&exit_codes_json(), &crate::layout::Layout::default())
        }
    }
}
