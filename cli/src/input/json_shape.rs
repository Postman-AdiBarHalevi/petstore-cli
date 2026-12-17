//! Checks the JSON of a flag against the JSON Schema the spec gives it.

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::json_flag::json;
use crate::error::CliError;

/// The JSON of a flag as `json` reads it, which must also fit the JSON Schema the spec gives it: the types, enum values
/// and required properties the SDK type alone would let through.
pub fn typed_json<T: DeserializeOwned>(
    flag: &str,
    text: Option<String>,
    stdin: bool,
    shape: &str,
) -> Result<Option<T>, CliError> {
    let Some(mut value) = json::<Value>(flag, text, stdin)? else {
        return Ok(None);
    };
    let shape: Value = serde_json::from_str(shape)
        .map_err(|error| CliError::other(format!("invalid shape of --{flag}: {error}")))?;
    check(&value, &shape, &shape["$defs"], "")
        .map_err(|message| CliError::Validation(format!("invalid --{flag}: {message}")))?;
    prune(&mut value, &shape, &shape["$defs"]);
    serde_json::from_value(value)
        .map(Some)
        .map_err(|error| CliError::Validation(format!("invalid --{flag}: {error}")))
}

fn check(value: &Value, shape: &Value, defs: &Value, path: &str) -> Result<(), String> {
    // A reference carries the nullable of the place that names it, the definition its own.
    let mut nullable = shape["nullable"].as_bool() == Some(true);
    let shape = match shape["$ref"]
        .as_str()
        .and_then(|name| name.strip_prefix("#/$defs/"))
    {
        Some(name) => &defs[name],
        None => shape,
    };
    nullable |= shape["nullable"].as_bool() == Some(true);
    if value.is_null() && nullable {
        return Ok(());
    }
    if let Some(allowed) = shape["enum"].as_array() {
        if allowed.contains(value) {
            return Ok(());
        }
        let names: Vec<String> = allowed
            .iter()
            .map(|name| {
                name.as_str()
                    .map_or_else(|| name.to_string(), str::to_string)
            })
            .collect();
        return Err(format!(
            "{}{value} is not one of {}",
            at(path),
            names.join(", ")
        ));
    }
    let Some(kind) = shape["type"].as_str() else {
        return Ok(());
    };
    let (fits, wanted) = match kind {
        "string" => (value.is_string(), "a string"),
        "integer" => (value.is_i64() || value.is_u64(), "an integer"),
        "number" => (value.is_number(), "a number"),
        "boolean" => (value.is_boolean(), "a boolean"),
        "array" => (value.is_array(), "an array"),
        "object" => (value.is_object(), "an object"),
        _ => return Ok(()),
    };
    if !fits {
        return Err(format!(
            "{}expected {wanted}, found {}",
            at(path),
            found(value)
        ));
    }
    if let (Some(items), Some(item_shape)) = (value.as_array(), shape.get("items")) {
        for (index, item) in items.iter().enumerate() {
            check(item, item_shape, defs, &format!("{path}[{index}]"))?;
        }
    }
    if let Some(object) = value.as_object() {
        check_members(object, shape, defs, path)?;
    }
    Ok(())
}

fn check_members(
    object: &serde_json::Map<String, Value>,
    shape: &Value,
    defs: &Value,
    path: &str,
) -> Result<(), String> {
    let required: Vec<&str> = shape["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if let Some(name) = required.iter().find(|name| !object.contains_key(**name)) {
        return Err(format!("missing required property {}", member(path, name)));
    }
    for (name, value) in object {
        let property = shape["properties"].get(name);
        // The SDK reads a null optional property as unset.
        if property.is_some() && value.is_null() && !required.contains(&name.as_str()) {
            continue;
        }
        if let Some(member_shape) = property.or_else(|| shape.get("additionalProperties")) {
            check(value, member_shape, defs, &member(path, name))?;
        }
    }
    Ok(())
}

/// Drops what the SDK type of the body would have dropped: a property the spec does not name, and a null that is the value of
/// an optional property. What is sent is then what the type would have sent.
fn prune(value: &mut Value, shape: &Value, defs: &Value) {
    let shape = match shape["$ref"]
        .as_str()
        .and_then(|name| name.strip_prefix("#/$defs/"))
    {
        Some(name) => &defs[name],
        None => shape,
    };
    match value {
        Value::Array(items) => {
            if let Some(item_shape) = shape.get("items") {
                items
                    .iter_mut()
                    .for_each(|item| prune(item, item_shape, defs));
            }
        }
        Value::Object(object) => prune_members(object, shape, defs),
        _ => {}
    }
}

fn prune_members(object: &mut serde_json::Map<String, Value>, shape: &Value, defs: &Value) {
    let others = shape.get("additionalProperties");
    if let Some(properties) = shape["properties"]
        .as_object()
        .filter(|properties| !properties.is_empty())
    {
        let required: Vec<&str> = shape["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        object.retain(|name, value| match properties.get(name) {
            Some(_) => !value.is_null() || required.contains(&name.as_str()),
            None => others.is_some(),
        });
    }
    for (name, value) in object.iter_mut() {
        if let Some(member_shape) = shape["properties"].get(name).or(others) {
            prune(value, member_shape, defs);
        }
    }
}

fn member(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{path}.{name}")
    }
}

fn at(path: &str) -> String {
    if path.is_empty() {
        String::new()
    } else {
        format!("{path}: ")
    }
}

fn found(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}
