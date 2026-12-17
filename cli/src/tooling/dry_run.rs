//! `--dry-run`: the command runs as usual, against a small server of this process. The server keeps each request it gets and
//! answers it with an error, so nothing leaves the machine and no answer is printed or written. The request the SDK made
//! of it is the request the command would have sent; its host is the one the user configured.

use std::ffi::OsString;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use petstore_sdk::ClientConfig;

use crate::error::CliError;
use crate::Output;

pub const DRY_RUN_OPTION: &str = "--dry-run";
const REDACTED: &str = "[REDACTED]";
/// Where the token request of an OAuth credential goes. It is answered with a token, so that the command goes on to its own
/// request.
const TOKEN_PATH: &str = "/token";
const TOKEN_ANSWER: &str = r#"{"access_token":"dry-run","token_type":"Bearer","expires_in":3600}"#;
/// The headers the transport adds to a request. The SDK did not build them.
const TRANSPORT_HEADERS: [&str; 5] = [
    "host",
    "content-length",
    "connection",
    "accept-encoding",
    "transfer-encoding",
];
/// A header or a query parameter with one of these in its name, without its dashes and underscores, holds a credential.
const SECRET_NAMES: [&str; 7] = [
    "authorization",
    "token",
    "secret",
    "password",
    "apikey",
    "signature",
    "cookie",
];
/// Names that hold a token which is state of the request, not a credential.
const PUBLIC_NAMES: [&str; 4] = ["pagetoken", "nexttoken", "continuationtoken", "maxtokens"];
/// A credential shorter than this is not looked for in the values: it would blank headers that have nothing to hide.
const SHORTEST_SECRET: usize = 4;
/// The most of a body the catcher keeps. The rest is read and dropped, so that the SDK is not cut off in the middle.
const BODY_LIMIT: usize = 4 * 1024 * 1024;

struct Caught {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    size: usize,
}

pub struct Catcher {
    port: u16,
    bases: Mutex<Vec<String>>,
    caught: Arc<Mutex<Vec<Caught>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the arguments ask for a dry run.
pub fn asked(args: impl IntoIterator<Item = OsString>) -> bool {
    args.into_iter().any(|argument| argument == DRY_RUN_OPTION)
}

/// Keeps the requests of a dry run off every proxy, which would otherwise be sent them, with their credentials, in place
/// of the catcher. It must run before the runtime starts: `set_var` is not safe once other threads run. Safe in edition 2021;
/// edition 2024 needs an `unsafe` block here.
pub fn without_proxies() {
    if asked(std::env::args_os()) {
        std::env::set_var("NO_PROXY", "127.0.0.1");
        std::env::set_var("no_proxy", "127.0.0.1");
    }
}

/// Starts the catcher when `--dry-run` asks for one.
pub async fn start(wanted: bool) -> Result<Option<Catcher>, CliError> {
    if !wanted {
        return Ok(None);
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(CliError::other)?;
    let port = listener.local_addr().map_err(CliError::other)?.port();
    let caught = Arc::new(Mutex::new(Vec::new()));
    tokio::spawn(serve(listener, Arc::clone(&caught)));
    Ok(Some(Catcher {
        port,
        bases: Mutex::new(Vec::new()),
        caught,
    }))
}

/// Points every URL the SDK would reach at the catcher.
pub fn redirect(config: &mut ClientConfig, catcher: &Catcher) {
    config.base_url = catcher.redirect(&config.base_url);
}

/// The request the command made, as the JSON a dry run prints, or `None` when it made none and failed or finished before.
/// A command that returned a stream has sent nothing until the first event is awaited.
pub async fn caught(
    catcher: Option<&Catcher>,
    _result: &mut Result<Output, CliError>,
    secrets: &[String],
) -> Option<Value> {
    let catcher = catcher?;
    catcher.last_request(secrets)
}

impl Catcher {
    /// The URL the SDK is to use in place of `real`: the catcher, and the place of `real` in the list of URLs it stands in
    /// for. The slash at its end stays, so the SDK joins the path as it would have.
    pub fn redirect(&self, real: &str) -> String {
        let mut bases = locked(&self.bases);
        let index = bases
            .iter()
            .position(|known| known == real)
            .unwrap_or_else(|| {
                bases.push(real.to_string());
                bases.len() - 1
            });
        let slash = if real.ends_with('/') { "/" } else { "" };
        format!("http://127.0.0.1:{}/@{index}{slash}", self.port)
    }

    fn last_request(&self, secrets: &[String]) -> Option<Value> {
        let caught = locked(&self.caught);
        let request = caught.last()?;
        let (base, rest) = self.split(&request.target);
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        Some(json!({
            "dry_run": true,
            "method": request.method,
            "url": hide_secrets(&format!("{}{path}", without_userinfo(base_without_query(&base))), secrets),
            "query_params": query_params(query, secrets),
            "headers": headers(&request.headers, secrets),
            "body": body(request),
        }))
    }

    /// The URL the SDK was given in place of the catcher, and the rest of the target after it.
    fn split<'a>(&self, target: &'a str) -> (String, &'a str) {
        let Some(after) = target.strip_prefix("/@") else {
            return (String::new(), target);
        };
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        let base = after[..digits]
            .parse::<usize>()
            .ok()
            .and_then(|index| locked(&self.bases).get(index).cloned());
        match base {
            Some(base) => (base, &after[digits..]),
            None => (String::new(), target),
        }
    }
}

/// The base URL up to its query or fragment, which the SDK would have joined with the path in the wrong place anyway.
fn base_without_query(base: &str) -> &str {
    base.split(['?', '#'])
        .next()
        .unwrap_or(base)
        .trim_end_matches('/')
}

/// The text with each credential the CLI holds hidden.
fn hide_secrets(text: &str, secrets: &[String]) -> String {
    secrets
        .iter()
        .filter(|secret| secret.len() >= SHORTEST_SECRET)
        .fold(text.to_string(), |text, secret| {
            text.replace(secret.as_str(), REDACTED)
        })
}

/// The URL with the user and password of its authority hidden.
fn without_userinfo(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let end = rest.find('/').unwrap_or(rest.len());
    match rest[..end].rsplit_once('@') {
        Some((_, host)) => format!("{scheme}://{REDACTED}@{host}{}", &rest[end..]),
        None => url.to_string(),
    }
}

fn is_secret(name: &str, value: &str, secrets: &[String]) -> bool {
    let name = name.to_ascii_lowercase();
    let plain = name.replace(['-', '_'], "");
    let public = PUBLIC_NAMES.iter().any(|public| plain.contains(public));
    name.split(['-', '_']).any(|word| word == "auth")
        || (!public && SECRET_NAMES.iter().any(|secret| plain.contains(secret)))
        || secrets
            .iter()
            .any(|secret| secret.len() >= SHORTEST_SECRET && value.contains(secret.as_str()))
}

fn shown(name: &str, value: &str, secrets: &[String]) -> Value {
    json!([
        name,
        if is_secret(name, value, secrets) {
            REDACTED
        } else {
            value
        }
    ])
}

fn headers(headers: &[(String, String)], secrets: &[String]) -> Vec<Value> {
    headers
        .iter()
        .filter(|(name, _)| !TRANSPORT_HEADERS.contains(&name.as_str()))
        .map(|(name, value)| shown(name, value, secrets))
        .collect()
}

fn query_params(query: &str, secrets: &[String]) -> Vec<Value> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            shown(&decode(name), &decode(value), secrets)
        })
        .collect()
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = (bytes[at] == b'%')
            .then(|| bytes.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[at], hex) {
            (_, Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (b'+', None) => {
                out.push(b' ');
                at += 1;
            }
            (byte, None) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

/// The body as JSON when it is, as text when it is a form or text, and otherwise only its size and type.
fn body(request: &Caught) -> Value {
    if request.size == 0 {
        return Value::Null;
    }
    if let Ok(value) = serde_json::from_slice(&request.body) {
        return value;
    }
    let content_type = header(&request.headers, "content-type").unwrap_or_default();
    let text = content_type.starts_with("text/")
        || content_type.starts_with("application/x-www-form-urlencoded");
    match std::str::from_utf8(&request.body) {
        Ok(body) if text && request.body.len() == request.size => Value::String(body.to_string()),
        _ => json!({ "bytes": request.size, "content_type": content_type }),
    }
}

async fn serve(listener: TcpListener, caught: Arc<Mutex<Vec<Caught>>>) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(handle(stream, Arc::clone(&caught)));
    }
}

/// Keeps the request before it answers, so that the command never finishes before the catcher knows its request.
async fn handle(stream: TcpStream, caught: Arc<Mutex<Vec<Caught>>>) {
    let mut reader = BufReader::new(stream);
    let Some(request) = read_request(&mut reader).await else {
        return;
    };
    let (status, body) = if request.target == TOKEN_PATH {
        ("200 OK", TOKEN_ANSWER)
    } else {
        ("400 Bad Request", "{}")
    };
    if request.target != TOKEN_PATH {
        locked(&caught).push(request);
    }
    let answer = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
    let _ = reader.get_mut().write_all(answer.as_bytes()).await;
}

async fn read_request(reader: &mut BufReader<TcpStream>) -> Option<Caught> {
    let line = read_line(reader).await?;
    let mut words = line.split_whitespace();
    let method = words.next()?.to_string();
    let target = words.next()?.to_string();
    let mut headers = Vec::new();
    loop {
        let line = read_line(reader).await?;
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':')?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    let (body, size) = read_body(reader, &headers).await?;
    Some(Caught {
        method,
        target,
        headers,
        body,
        size,
    })
}

/// The next line without its line end: empty at the end of the head of a message, and at the end of the stream.
async fn read_line(reader: &mut BufReader<TcpStream>) -> Option<String> {
    let mut line = String::new();
    reader.read_line(&mut line).await.ok()?;
    Some(line.trim_end().to_string())
}

async fn read_body(
    reader: &mut BufReader<TcpStream>,
    headers: &[(String, String)],
) -> Option<(Vec<u8>, usize)> {
    let mut body = Vec::new();
    let mut size = 0;
    if header(headers, "transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"))
    {
        loop {
            let line = read_line(reader).await?;
            let length = usize::from_str_radix(line.split(';').next()?.trim(), 16).ok()?;
            if length == 0 {
                break;
            }
            keep(reader, length, &mut body, &mut size).await?;
            reader.read_exact(&mut [0u8; 2]).await.ok()?;
        }
        while !read_line(reader).await?.is_empty() {}
    } else if let Some(length) =
        header(headers, "content-length").and_then(|value| value.parse().ok())
    {
        keep(reader, length, &mut body, &mut size).await?;
    }
    Some((body, size))
}

/// Reads `length` bytes, keeping what fits in the limit and counting all of them.
async fn keep(
    reader: &mut BufReader<TcpStream>,
    mut left: usize,
    body: &mut Vec<u8>,
    size: &mut usize,
) -> Option<()> {
    let mut buffer = [0u8; 16 * 1024];
    while left > 0 {
        let wanted = left.min(buffer.len());
        let read = reader
            .read(&mut buffer[..wanted])
            .await
            .ok()
            .filter(|read| *read > 0)?;
        left -= read;
        *size += read;
        let room = BODY_LIMIT.saturating_sub(body.len());
        body.extend_from_slice(&buffer[..read.min(room)]);
    }
    Some(())
}
