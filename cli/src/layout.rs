//! What a command tells the printer about its result: the fields of its response schema, the ones `--properties`
//! named, and the columns its operation declares for a table. It is handed to the printer, not kept in a global.

use serde_json::{Map, Value};

use crate::printer::{self, Heading};

/// A column of the table an operation declares (`x-fern-cli-table`).
pub struct Column {
    pub header: &'static str,
    /// The dotted path of the value in a row.
    pub path: &'static str,
    /// The cells lean to the right.
    pub right: bool,
    /// Longer cells are cut to this many characters.
    pub max_width: Option<usize>,
    /// A timestamp is shortened to its date.
    pub date: bool,
    /// The column is shown unless `--properties` names other columns.
    pub shown: bool,
}

/// A command with no fields and no table has the default layout, which prints a result whole.
#[derive(Default)]
pub struct Layout {
    /// The fields of the response schema, as paths in the order of the schema.
    pub fields: &'static [&'static str],
    /// The fields `--properties` named, in the order given. Empty: the result is printed whole.
    pub properties: Vec<String>,
    /// The columns the operation declares. Empty: the table has the fields of the result.
    pub table: &'static [Column],
}

impl Layout {
    /// What `--properties` makes of a result: for an object, only the fields it names, and for a list the same for
    /// each item. A field the result does not have is left out. Without `--properties` the result itself.
    pub fn project(&self, value: Value) -> Value {
        if self.properties.is_empty() {
            return value;
        }
        let paths: Vec<Vec<&str>> = self
            .properties
            .iter()
            .map(|property| property.split('.').collect())
            .collect();
        pick(value, &paths)
    }

    /// The place of a column of CSV in the order of `--properties`. A column that the properties do not name, and
    /// every column without `--properties`, comes last in the order it had: the columns are sorted by this rank with a
    /// stable sort, so that unmatched columns, which all share the last rank, keep their order.
    pub fn csv_rank(&self, column: &str) -> usize {
        place(&self.properties, column)
    }

    /// The place of a column of a table: in the order of `--properties`, or without it in the order of the response
    /// schema.
    pub fn table_rank(&self, column: &str) -> usize {
        if self.properties.is_empty() {
            place(self.fields, column)
        } else {
            place(&self.properties, column)
        }
    }

    /// The table of a result in the columns the operation declares, or `None` when it declares none. A list is a row
    /// for each item, an object a line for each column.
    pub fn table(&self, value: &Value, first: bool) -> Option<String> {
        if self.table.is_empty() {
            return None;
        }
        Some(draw(self.table, &self.properties, value, first))
    }
}

/// A column that a field names has the place of that field, and a column inside a field that is named whole shares
/// the place of that field.
fn place<T: AsRef<str>>(fields: &[T], column: &str) -> usize {
    let named = |field: &T| field.as_ref() == column;
    let inside = |field: &T| {
        column
            .strip_prefix(field.as_ref())
            .is_some_and(|rest| rest.starts_with('.'))
    };
    fields
        .iter()
        .position(named)
        .or_else(|| fields.iter().position(inside))
        .unwrap_or(usize::MAX)
}

fn pick(value: Value, paths: &[Vec<&str>]) -> Value {
    match value {
        Value::Array(items) => {
            Value::Array(items.into_iter().map(|item| pick(item, paths)).collect())
        }
        Value::Object(object) => {
            let mut picked = Map::new();
            for path in paths {
                if let Some(found) = find(&object, path) {
                    put(&mut picked, path, found.clone());
                }
            }
            Value::Object(picked)
        }
        other => other,
    }
}

fn find<'a>(object: &'a Map<String, Value>, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    let value = object.get(*first)?;
    if rest.is_empty() {
        Some(value)
    } else {
        find(value.as_object()?, rest)
    }
}

/// Puts the value at the path, in objects made on the way, so that `owner.city` comes out as `{"owner": {"city": ...}}`.
fn put(object: &mut Map<String, Value>, path: &[&str], value: Value) {
    match path {
        [] => {}
        [last] => {
            object.insert((*last).to_string(), value);
        }
        [first, rest @ ..] => {
            let inner = object
                .entry((*first).to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(inner) = inner {
                put(inner, rest, value);
            }
        }
    }
}

/// A column to draw: one the operation declares, or a field `--properties` names that it does not.
struct Shown {
    heading: Heading,
    path: String,
    date: bool,
}

impl Shown {
    fn declared(column: &Column) -> Self {
        let heading = Heading {
            title: column.header.to_string(),
            right: column.right,
            max_width: column.max_width.unwrap_or(printer::MAX_COLUMN_WIDTH),
        };
        Self {
            heading,
            path: column.path.to_string(),
            date: column.date,
        }
    }

    fn field(path: &str) -> Self {
        let heading = Heading {
            title: path.to_string(),
            right: false,
            max_width: printer::MAX_COLUMN_WIDTH,
        };
        Self {
            heading,
            path: path.to_string(),
            date: false,
        }
    }
}

/// The columns of the run: those the operation shows, or those `--properties` names, in the order given, each as the
/// operation declares it when it does.
fn shown(columns: &[Column], selected: &[String]) -> Vec<Shown> {
    if selected.is_empty() {
        return columns
            .iter()
            .filter(|column| column.shown)
            .map(Shown::declared)
            .collect();
    }
    selected
        .iter()
        .map(|field| {
            columns
                .iter()
                .find(|column| column.path == field)
                .map_or_else(|| Shown::field(field), Shown::declared)
        })
        .collect()
}

fn draw(columns: &[Column], selected: &[String], value: &Value, first: bool) -> String {
    let shown = shown(columns, selected);
    // An object that has the field of a column is one record, drawn as a line for each column; any other is a list.
    if value.is_object()
        && shown
            .iter()
            .any(|column| lookup(value, &column.path).is_some())
    {
        let fields = shown
            .iter()
            .map(|column| (column.heading.title.clone(), cell(value, column)))
            .collect();
        return printer::pairs(fields, first);
    }
    let rows = printer::list_of(value).unwrap_or_default();
    if rows.is_empty() {
        return printer::EMPTY.to_string();
    }
    let cells = rows
        .iter()
        .map(|row| shown.iter().map(|column| cell(row, column)).collect())
        .collect();
    let headings: Vec<Heading> = shown.into_iter().map(|column| column.heading).collect();
    printer::draw(&headings, cells, first)
}

/// The value at a dotted path in a row. A key that holds a dot itself is found before the path is split, so a row with
/// both a key `a.b` and a nested `a -> b` gives the key.
fn lookup<'a>(row: &'a Value, path: &str) -> Option<&'a Value> {
    row.get(path)
        .or_else(|| path.split('.').try_fold(row, |value, key| value.get(key)))
}

fn cell(row: &Value, column: &Shown) -> String {
    let Some(value) = lookup(row, &column.path) else {
        return String::new();
    };
    let text = printer::cell(value);
    match (column.date, date(&text)) {
        (true, Some(day)) => day.to_string(),
        _ => text,
    }
}

/// The date at the start of an ISO 8601 timestamp.
fn date(text: &str) -> Option<&str> {
    let day = text.get(..10)?;
    let is_date = day.bytes().enumerate().all(|(index, byte)| {
        if matches!(index, 4 | 7) {
            byte == b'-'
        } else {
            byte.is_ascii_digit()
        }
    });
    is_date.then_some(day)
}
