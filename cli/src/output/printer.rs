//! What the CLI prints: a result in the format of `--format` narrowed by `--query` and `--properties`, the silence of `--quiet`, and the
//! colour of a message on standard error.

use std::io::{IsTerminal, Write};
use std::sync::OnceLock;

use clap::ValueEnum;
use serde_json::Value;

use crate::error::CliError;
use crate::layout::Layout;

/// How a result is printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// A JSON document: indented on a terminal, on one line in a pipe
    Json,
    /// Columns for a list, keys and values for an object
    Table,
    /// YAML, a document for each page or event
    #[value(alias = "yml")]
    Yaml,
    /// Comma-separated values, a row for each item
    Csv,
    /// The response as the SDK decoded it, on one line, with no formatting
    Raw,
    /// One JSON line for each item
    #[value(alias = "ndjson")]
    Jsonl,
    /// Status line, headers and body of the response, like `curl -i`, for a command that sends one request
    Http,
}

/// What a run prints, and what it leaves out.
#[derive(Clone, Copy)]
pub struct Style {
    pub format: Format,
    pub quiet: bool,
}

impl Style {
    /// A format that was asked for wins. Without one a person at a terminal gets a table, and a pipe gets JSON.
    pub fn new(format: Option<Format>, quiet: bool) -> Self {
        let format = format.unwrap_or(if std::io::stdout().is_terminal() {
            Format::Table
        } else {
            Format::Json
        });
        Self { format, quiet }
    }
}

/// The format a command line asks for, read before clap parses it: the error of a line that does not parse is printed
/// in the format that line asked for.
pub fn format_of_args(args: &[String]) -> Option<Format> {
    let mut args = args
        .split(|arg| arg == "--")
        .next()
        .unwrap_or_default()
        .iter();
    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--format=") {
            return Format::from_str(value, true).ok();
        }
        match arg.as_str() {
            "--format" => {
                return args
                    .next()
                    .and_then(|value| Format::from_str(value, true).ok())
            }
            "--human" => return Some(Format::Table),
            _ => {}
        }
    }
    None
}

static STYLE: OnceLock<Style> = OnceLock::new();

/// Fixes the style of the run. It is set once, before anything is printed.
pub fn set_style(style: Style) {
    let _ = STYLE.set(style);
}

pub fn style() -> Style {
    *STYLE.get_or_init(|| Style::new(None, false))
}

static QUERY: OnceLock<String> = OnceLock::new();

/// Fixes the JMESPath expression of `--query`. It must compile, and this is checked before the request is sent.
pub fn set_query(expression: Option<&str>) -> Result<(), CliError> {
    let Some(expression) = expression else {
        return Ok(());
    };
    jmespath::compile(expression)
        .map_err(|error| CliError::Validation(format!("invalid --query expression: {error}")))?;
    let _ = QUERY.set(expression.to_string());
    Ok(())
}

/// The expression to run on a result. Nothing is printed with `--quiet`, so then nothing is run.
fn query() -> Option<&'static str> {
    QUERY.get().map(String::as_str).filter(|_| !style().quiet)
}

/// What `--query` makes of a result: the part of it the expression selects, `null` when it selects nothing, or the
/// result itself without a query. It runs on the fields `--properties` picked.
pub fn project(value: Value, layout: &Layout) -> Result<Value, CliError> {
    let value = layout.project(value);
    let Some(query) = query() else {
        return Ok(value);
    };
    select(query, &value)
}

fn select(query: &str, value: &Value) -> Result<Value, CliError> {
    let found = jmespath::compile(query)
        .and_then(|query| query.search(value))
        .map_err(|error| CliError::other(format!("--query evaluation failed: {error}")))?;
    serde_json::to_value(&*found).map_err(CliError::other)
}

/// Writes the line and flushes, so that each part is on screen as it arrives. False when nobody reads the output any
/// more (a broken pipe); any other failure to write is an error.
fn emit(out: &mut impl Write, text: &str) -> Result<bool, CliError> {
    match writeln!(out, "{text}").and_then(|()| out.flush()) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        Err(error) => Err(CliError::other(error)),
    }
}

/// A text response, as it is in every format.
pub fn print_text(text: &str) {
    if !style().quiet {
        let _ = emit(&mut std::io::stdout(), text);
    }
}

/// A result.
pub fn print_value(value: &Value, layout: &Layout) {
    let style = style();
    if style.quiet {
        return;
    }
    let text = match style.format {
        Format::Json if std::io::stdout().is_terminal() => {
            serde_json::to_string_pretty(value).unwrap_or_default()
        }
        Format::Table => table(value, true, layout),
        Format::Yaml => yaml(value),
        Format::Csv => csv(value, true, layout),
        Format::Jsonl => jsonl(value),
        Format::Json | Format::Raw | Format::Http => compact(value),
    };
    if !text.is_empty() {
        let _ = emit(&mut std::io::stdout(), &text);
    }
}

fn compact(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// The items of a list, or of the list inside an object (`{"items": [...], "total": 2}`), the first array of objects
/// that is not a bookkeeping field. "First" is in the order of `serde_json::Map`, which is alphabetical, so an object
/// with several such arrays shows the one whose name sorts first.
pub fn list_of(value: &Value) -> Option<&[Value]> {
    match value {
        Value::Array(items) => Some(items),
        Value::Object(map) => map
            .iter()
            .filter(|(key, _)| {
                !matches!(key.as_str(), "nextPageToken" | "kind") && !key.starts_with('_')
            })
            .find_map(|(_, field)| match field {
                Value::Array(items) if items.first().is_some_and(Value::is_object) => {
                    Some(items.as_slice())
                }
                _ => None,
            }),
        _ => None,
    }
}

fn jsonl(value: &Value) -> String {
    match list_of(value) {
        Some(items) => items.iter().map(compact).collect::<Vec<_>>().join("\n"),
        None => compact(value),
    }
}

/// What a value is in a table cell or in CSV: no quotes around a string, a list as its items.
pub fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        // Text from the API is cleaned, as a table and CSV are read on a terminal; JSON and YAML quote what they cannot show.
        Value::String(text) => sanitize(text),
        Value::Array(items) => items.iter().map(cell).collect::<Vec<_>>().join(", "),
        Value::Object(_) => compact(value),
        other => other.to_string(),
    }
}

/// The fields of an object, a nested object as `parent.child`.
fn flatten(map: &serde_json::Map<String, Value>, prefix: &str) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    for (key, value) in map {
        let key = sanitize(key);
        let name = if prefix.is_empty() {
            key
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            Value::Object(nested) if !nested.is_empty() => fields.extend(flatten(nested, &name)),
            _ => fields.push((name, cell(value))),
        }
    }
    fields
}

pub const MAX_COLUMN_WIDTH: usize = 60;
pub const EMPTY: &str = "(empty)";

/// The head of a column of a table: its title, which side its cells lean to, and how wide they may grow.
pub struct Heading {
    pub title: String,
    pub right: bool,
    pub max_width: usize,
}

impl Heading {
    /// The head of a column that shows the field `name`, which the title is made from.
    pub fn of_field(name: &str) -> Self {
        Self {
            title: title_of(name),
            right: false,
            max_width: MAX_COLUMN_WIDTH,
        }
    }
}

/// The title of a column for a field: its words in capitals, a new word at each capital letter, underscore or hyphen,
/// so `phoneNumber` is `PHONE NUMBER`. A nested field keeps its dots, `owner.firstName` is `OWNER.FIRST NAME`.
pub fn title_of(name: &str) -> String {
    let mut title = String::with_capacity(name.len() + 4);
    let mut previous: Option<char> = None;
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '_' || c == '-' {
            if !title.is_empty() && !title.ends_with(' ') && !title.ends_with('.') {
                title.push(' ');
            }
        } else {
            // A word starts at a capital after a lower case letter or digit (`phoneNumber`), or at the last capital of
            // a run that is followed by a lower case letter (`HTTPStatus`).
            let after_lower = previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit());
            let ends_run = previous.is_some_and(char::is_uppercase)
                && chars.peek().is_some_and(|n| n.is_lowercase())
                && !is_plural_tail(chars.clone());
            if c == '.' && title.ends_with(' ') {
                title.pop();
            }
            if c.is_uppercase() && (after_lower || ends_run) && !title.ends_with(' ') {
                title.push(' ');
            }
            title.extend(c.to_uppercase());
        }
        previous = Some(c);
    }
    title.truncate(title.trim_end().len());
    title
}

fn is_plural_tail(mut rest: std::iter::Peekable<std::str::Chars<'_>>) -> bool {
    rest.next() == Some('s')
        && !rest
            .peek()
            .is_some_and(|n| n.is_lowercase() || n.is_ascii_digit())
}

/// A list as a table, an object as keys and values. The header of a list, and the blank line before an object, are
/// left out of a part that is not the first.
fn table(value: &Value, first: bool, layout: &Layout) -> String {
    // The columns the operation declares are for its response: what a query made of it has other fields.
    let declared = if query().is_none() {
        layout.table(value, first)
    } else {
        None
    };
    if let Some(text) = declared {
        return text;
    }
    if let Some(items) = list_of(value) {
        return item_table(items, first, layout);
    }
    let Value::Object(map) = value else {
        return cell(value);
    };
    let mut fields = flatten(map, "");
    fields.sort_by_cached_key(|(key, _)| layout.table_rank(key));
    pairs(fields, first)
}

/// Keys and values, the values lined up after the longest key.
pub fn pairs(fields: Vec<(String, String)>, first: bool) -> String {
    let width = fields
        .iter()
        .map(|(key, _)| key.chars().count())
        .max()
        .unwrap_or(0);
    let rows: Vec<String> = fields
        .iter()
        .map(|(key, cell)| format!("{key:width$}  {cell}").trim_end().to_string())
        .collect();
    if first {
        rows.join("\n")
    } else {
        format!("\n{}", rows.join("\n"))
    }
}

fn item_table(items: &[Value], first: bool, layout: &Layout) -> String {
    if items.is_empty() {
        return EMPTY.to_string();
    }
    if !items.iter().any(Value::is_object) {
        return items.iter().map(cell).collect::<Vec<_>>().join("\n");
    }
    let records: Vec<Vec<(String, String)>> = items
        .iter()
        .map(|item| match item {
            Value::Object(map) => flatten(map, ""),
            other => vec![("value".to_string(), cell(other))],
        })
        .collect();
    let mut columns: Vec<&str> = Vec::new();
    for (name, _) in records.iter().flatten() {
        if !columns.contains(&name.as_str()) {
            columns.push(name);
        }
    }
    columns.sort_by_cached_key(|column| layout.table_rank(column));
    let rows: Vec<Vec<String>> = records
        .iter()
        .map(|record| {
            let find = |column: &str| {
                record
                    .iter()
                    .find(|(name, _)| name == column)
                    .map(|(_, cell)| cell.clone())
            };
            columns
                .iter()
                .map(|column| find(column).unwrap_or_default())
                .collect()
        })
        .collect();
    let headings: Vec<Heading> = columns
        .iter()
        .map(|column| Heading::of_field(column))
        .collect();
    draw(&headings, rows, first)
}

/// A table: the cells lined up in columns as wide as their longest cell, up to the width the column allows, with the
/// headings and a rule under them when this is the first part.
pub fn draw(headings: &[Heading], rows: Vec<Vec<String>>, first: bool) -> String {
    let widths: Vec<usize> = headings
        .iter()
        .enumerate()
        .map(|(index, heading)| {
            let longest = rows
                .iter()
                .map(|row| row[index].chars().count())
                .max()
                .unwrap_or(0);
            heading
                .title
                .chars()
                .count()
                .max(longest)
                .min(heading.max_width)
        })
        .collect();
    let line = |cells: Vec<String>| {
        let padded: Vec<String> = cells
            .iter()
            .zip(headings.iter().zip(&widths))
            .map(|(cell, (heading, width))| {
                let cell = clip(cell, *width);
                if heading.right {
                    format!("{cell:>width$}")
                } else {
                    format!("{cell:width$}")
                }
            })
            .collect();
        padded.join("  ").trim_end().to_string()
    };
    let mut lines = Vec::new();
    if first {
        lines.push(line(
            headings
                .iter()
                .map(|heading| heading.title.clone())
                .collect(),
        ));
        lines.push(
            widths
                .iter()
                .map(|width| "─".repeat(*width))
                .collect::<Vec<_>>()
                .join("  "),
        );
    }
    lines.extend(rows.into_iter().map(line));
    lines.join("\n")
}

/// The text cut to `width` characters, with `…` where it was cut.
fn clip(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let kept: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn csv(value: &Value, first: bool, layout: &Layout) -> String {
    let items: Vec<&Value> = match list_of(value) {
        Some(items) => items.iter().collect(),
        None => vec![value],
    };
    if !items.iter().any(|item| item.is_object()) {
        return items
            .iter()
            .map(|item| match item {
                Value::Array(row) => row
                    .iter()
                    .map(|value| csv_escape(&cell(value)))
                    .collect::<Vec<_>>()
                    .join(","),
                other => csv_escape(&cell(other)),
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    let mut columns: Vec<&String> = Vec::new();
    for item in &items {
        if let Value::Object(map) = item {
            for key in map.keys() {
                if !columns.contains(&key) {
                    columns.push(key);
                }
            }
        }
    }
    columns.sort_by_cached_key(|column| layout.csv_rank(column));
    let mut lines = Vec::new();
    if first {
        lines.push(
            columns
                .iter()
                .map(|column| csv_escape(column))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    for item in items {
        let cells: Vec<String> = columns
            .iter()
            .map(|column| csv_escape(&cell(item.get(column.as_str()).unwrap_or(&Value::Null))))
            .collect();
        lines.push(cells.join(","));
    }
    lines.join("\n")
}

fn csv_escape(text: &str) -> String {
    let text = &sanitize(text);
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

fn yaml(value: &Value) -> String {
    let mut lines = Vec::new();
    match value {
        Value::Object(map) if !map.is_empty() => yaml_object(map, 0, &mut lines),
        Value::Array(items) if !items.is_empty() => yaml_array(items, 0, &mut lines),
        scalar => lines.push(yaml_scalar(scalar, 0)),
    }
    lines.join("\n")
}

fn yaml_object(map: &serde_json::Map<String, Value>, depth: usize, lines: &mut Vec<String>) {
    let pad = "  ".repeat(depth);
    for (key, value) in map {
        let key = yaml_key(key);
        match value {
            Value::Object(nested) if !nested.is_empty() => {
                lines.push(format!("{pad}{key}:"));
                yaml_object(nested, depth + 1, lines);
            }
            Value::Array(items) if !items.is_empty() => {
                lines.push(format!("{pad}{key}:"));
                yaml_array(items, depth + 1, lines);
            }
            scalar => lines.push(format!("{pad}{key}: {}", yaml_scalar(scalar, depth))),
        }
    }
}

fn yaml_array(items: &[Value], depth: usize, lines: &mut Vec<String>) {
    let pad = "  ".repeat(depth);
    for item in items {
        let mut nested = Vec::new();
        match item {
            Value::Object(map) if !map.is_empty() => yaml_object(map, depth + 1, &mut nested),
            Value::Array(inner) if !inner.is_empty() => yaml_array(inner, depth + 1, &mut nested),
            scalar => {
                lines.push(format!("{pad}- {}", yaml_scalar(scalar, depth)));
                continue;
            }
        }
        // The first line of a nested object or list shares the line of the dash.
        for (index, line) in nested.iter().enumerate() {
            let text = line.get(pad.len() + 2..).unwrap_or_default();
            lines.push(if index == 0 {
                format!("{pad}- {text}")
            } else {
                line.clone()
            });
        }
    }
}

/// A key that is not a plain word is quoted, so that a colon or a space cannot be misread.
fn yaml_key(key: &str) -> String {
    let plain = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if plain {
        key.to_string()
    } else {
        compact(&Value::String(key.to_string()))
    }
}

/// A scalar, or an empty list or object. A string is quoted, so that `#` and `:` are not misread; one with several
/// lines is a block of the lines under it, as deep as the container that holds it, plus one.
fn yaml_scalar(value: &Value, depth: usize) -> String {
    match value {
        Value::String(text)
            if text.contains('\n')
                && !text.starts_with(char::is_whitespace)
                && !text.ends_with('\n')
                && !text.contains('\r')
                && sanitize(text) == *text =>
        {
            let pad = "  ".repeat(depth + 1);
            let block: Vec<String> = text
                .lines()
                .map(|line| {
                    if line.is_empty() {
                        String::new()
                    } else {
                        format!("{pad}{line}")
                    }
                })
                .collect();
            format!("|\n{}", block.join("\n"))
        }
        Value::Array(_) => "[]".to_string(),
        Value::Object(_) => "{}".to_string(),
        other => compact(other),
    }
}

/// Removes what could act on the terminal from text that came from the API: control characters, which carry escape
/// sequences, and the invisible and bidirectional Unicode characters that make text read as something else. Newlines
/// and tabs stay.
pub fn sanitize(text: &str) -> String {
    text.chars()
        .filter(|&c| c == '\n' || c == '\t' || !(c.is_control() || is_invisible(c)))
        .collect()
}

/// The invisible and bidirectional Unicode characters that make text read as something else.
pub fn is_invisible(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200D}' | '\u{FEFF}' | '\u{202A}'..='\u{202E}' | '\u{2028}'..='\u{2029}' | '\u{2066}'..='\u{2069}')
}

/// The text in bold and the ANSI colour `code`, when standard error is a terminal and `NO_COLOR` is not set. Colour
/// is for messages on standard error only: standard output stays plain, and there is no flag to change that.
pub fn colorize(text: &str, code: &str) -> String {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    paint(text, code, std::io::stderr().is_terminal() && !no_color)
}

fn paint(text: &str, code: &str, enabled: bool) -> String {
    if enabled {
        format!("\x1b[1;{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}
