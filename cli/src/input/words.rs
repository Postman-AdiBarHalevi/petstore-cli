//! Splits the words of a list flag.

use serde_json::Value;

/// The words a list flag was given, with each word that is a JSON array replaced by its items: `--tag '["a","b"]'` is
/// `--tag a --tag b`. A word that is any other JSON, or no JSON, stays one word.
pub fn words(given: Vec<String>) -> Vec<String> {
    given
        .into_iter()
        .flat_map(|word| match serde_json::from_str::<Value>(&word) {
            Ok(Value::Array(items)) => items.into_iter().map(text_of).collect(),
            _ => vec![word],
        })
        .collect()
}

fn text_of(item: Value) -> String {
    match item {
        Value::String(text) => text,
        other => other.to_string(),
    }
}
