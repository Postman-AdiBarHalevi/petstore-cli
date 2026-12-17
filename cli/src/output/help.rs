//! `--help --format json`: what the help of a command says, as JSON for a script or an agent.

use std::any::TypeId;

use clap::{Arg, ArgAction, Command};
use serde_json::{json, Map, Value};

/// The flag whose possible values are the output fields of a command, which the help lists apart from the flags.
const PROPERTIES: &str = "properties";

/// The flags that take JSON, as the words of their command and the name of the flag. The generator made them, and clap
/// does not keep what they take: the value name cannot tell them from the flag of a spec parameter named `json`.
const JSON_FLAGS: &[(&str, &str)] = &[
    ("pet add", "body"),
    ("pet add", "category"),
    ("pet add", "tags"),
    ("pet add", "params"),
    ("pet update", "body"),
    ("pet update", "category"),
    ("pet update", "tags"),
    ("pet update", "params"),
    ("pet find-pets-by-status", "params"),
    ("pet find-pets-by-tags", "params"),
    ("pet get-pet-by-id", "params"),
    ("pet update-pet-with-form", "params"),
    ("pet delete", "params"),
    ("pet upload-file", "params"),
    ("store get-inventory", "params"),
    ("store place-order", "body"),
    ("store place-order", "params"),
    ("store get-order-by-id", "params"),
    ("store delete-order", "params"),
    ("user create", "body"),
    ("user create", "params"),
    ("user create-users-with-list-input", "body"),
    ("user create-users-with-list-input", "params"),
    ("user login", "params"),
    ("user logout", "params"),
    ("user get-user-by-name", "params"),
    ("user update", "body"),
    ("user update", "params"),
    ("user delete", "params"),
];

/// The flags that take the path of a file, listed as the flags that take JSON are.
const FILE_FLAGS: &[(&str, &str)] = &[("pet upload-file", "file")];

/// The flags of required parameters, listed as the flags that take JSON are. `--params` may give the value, so clap
/// does not ask for the flag, but the command does.
const REQUIRED_BY_PARAMS: &[(&str, &str)] = &[
    ("pet get-pet-by-id", "pet-id"),
    ("pet update-pet-with-form", "pet-id"),
    ("pet delete", "pet-id"),
    ("pet upload-file", "pet-id"),
    ("store get-order-by-id", "order-id"),
    ("store delete-order", "order-id"),
    ("user get-user-by-name", "username"),
    ("user update", "username"),
    ("user delete", "username"),
];

/// Whether each generated command changes data, as the words of the command: true when its HTTP method is not a read. A
/// command the generator did not make is not listed, so its help says nothing about it.
const CHANGES_DATA: &[(&str, bool)] = &[
    ("pet add", true),
    ("pet update", true),
    ("pet find-pets-by-status", false),
    ("pet find-pets-by-tags", false),
    ("pet get-pet-by-id", false),
    ("pet update-pet-with-form", true),
    ("pet delete", true),
    ("pet upload-file", true),
    ("store get-inventory", false),
    ("store place-order", true),
    ("store get-order-by-id", false),
    ("store delete-order", true),
    ("user create", true),
    ("user create-users-with-list-input", true),
    ("user login", false),
    ("user logout", false),
    ("user get-user-by-name", false),
    ("user update", true),
    ("user delete", true),
];

/// The page each command that names one has as its documentation, as the words of the command and the address.
const DOCS_URLS: &[(&str, &str)] = &[
    ("pet add", "http://swagger.io"),
    ("pet update", "http://swagger.io"),
    ("pet find-pets-by-status", "http://swagger.io"),
    ("pet find-pets-by-tags", "http://swagger.io"),
    ("pet get-pet-by-id", "http://swagger.io"),
    ("pet update-pet-with-form", "http://swagger.io"),
    ("pet delete", "http://swagger.io"),
    ("pet upload-file", "http://swagger.io"),
    ("store get-inventory", "http://swagger.io"),
    ("store place-order", "http://swagger.io"),
    ("store get-order-by-id", "http://swagger.io"),
    ("store delete-order", "http://swagger.io"),
    ("user create", "http://swagger.io"),
    ("user create-users-with-list-input", "http://swagger.io"),
    ("user login", "http://swagger.io"),
    ("user logout", "http://swagger.io"),
    ("user get-user-by-name", "http://swagger.io"),
    ("user update", "http://swagger.io"),
    ("user delete", "http://swagger.io"),
];

/// What a flag takes: a word, a number, a switch, one of a few words, JSON, or the path of a file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FlagType {
    Boolean,
    Enum,
    Json,
    File,
    Integer,
    Number,
    String,
    /// The fields `--properties` names: words in the help of the command, not values of the flag.
    Fields,
}

impl FlagType {
    fn name(self) -> &'static str {
        match self {
            Self::Boolean => "boolean",
            Self::Enum => "enum",
            Self::Json => "json",
            Self::File => "file",
            Self::Integer => "integer",
            Self::Number => "number",
            Self::String | Self::Fields => "string",
        }
    }
}

/// The types of the integers a flag can be parsed into.
fn integer_types() -> [TypeId; 10] {
    [
        TypeId::of::<i8>(),
        TypeId::of::<i16>(),
        TypeId::of::<i32>(),
        TypeId::of::<i64>(),
        TypeId::of::<isize>(),
        TypeId::of::<u8>(),
        TypeId::of::<u16>(),
        TypeId::of::<u32>(),
        TypeId::of::<u64>(),
        TypeId::of::<usize>(),
    ]
}

/// The help of the command that the words name, or `None` when they name none. `root` must be built, so that its
/// commands hold the global flags. Words after the command, the values of its flags, are left alone. `custom` holds the
/// words of the commands written by hand: the generator did not make them, so the help does not say if they change data
/// and has no documentation page for them.
pub fn describe(
    root: &Command,
    generated: &Command,
    words: &[&str],
    custom: &[String],
) -> Option<Value> {
    describe_with(
        root,
        generated,
        words,
        custom,
        special,
        required_by_params,
        changes_data,
        docs_url,
    )
}

fn describe_with(
    root: &Command,
    generated: &Command,
    words: &[&str],
    custom: &[String],
    special: fn(&str, &str) -> Option<FlagType>,
    required_by_params: fn(&str, &str) -> bool,
    changes_data: fn(&str) -> Option<bool>,
    docs_url: fn(&str) -> Option<&'static str>,
) -> Option<Value> {
    let mut command = root;
    let mut source = generated;
    let mut names = vec![root.get_name()];
    let mut generated_names = vec![generated.get_name()];
    for word in words {
        if !command.has_subcommands() {
            break;
        }
        command = command.find_subcommand(word)?;
        source = source.find_subcommand(word)?;
        names.push(command.get_name());
        generated_names.push(source.get_name());
    }
    let path = generated_names[1..].join(" ");
    let mut help = Map::new();
    help.insert("name".into(), names.join(" ").into());
    help.insert(
        "description".into(),
        command.get_about().map(ToString::to_string).into(),
    );
    if command.has_subcommands() {
        help.insert("commands".into(), commands(command).into());
    } else {
        help.insert("outputFields".into(), output_fields(command).into());
        if let Some(changes) = changes_data(&path).filter(|_| !custom.contains(&path)) {
            help.insert("changesData".into(), changes.into());
        }
        if let Some(url) = docs_url(&path).filter(|_| !custom.contains(&path)) {
            help.insert("docsUrl".into(), url.into());
        }
    }
    let flags: Vec<Value> = command
        .get_arguments()
        .filter(|arg| !arg.is_hide_set() && !matches!(arg.get_id().as_str(), "help" | "version"))
        .map(|arg| {
            let long = arg.get_long().unwrap_or_default();
            let kind = special(&path, long).unwrap_or_else(|| type_of(arg));
            flag(
                arg,
                root,
                kind,
                arg.is_required_set() || required_by_params(&path, long),
            )
        })
        .collect();
    help.insert("flags".into(), flags.into());
    Some(Value::Object(help))
}

fn commands(command: &Command) -> Vec<Value> {
    command
        .get_subcommands()
        .filter(|sub| !sub.is_hide_set() && sub.get_name() != "help")
        .map(|sub| json!({ "name": sub.get_name(), "description": sub.get_about().map(ToString::to_string) }))
        .collect()
}

/// The fields the command can print, which are the values its `--properties` flag takes.
fn output_fields(command: &Command) -> Vec<String> {
    command
        .get_arguments()
        .find(|arg| arg.get_id() == PROPERTIES)
        .map(values)
        .unwrap_or_default()
}

/// The words a flag takes, when it takes only some.
fn values(arg: &Arg) -> Vec<String> {
    arg.get_possible_values()
        .iter()
        .map(|value| value.get_name().to_string())
        .collect()
}

fn flag(arg: &Arg, root: &Command, kind: FlagType, required: bool) -> Value {
    let mut flag = Map::new();
    flag.insert(
        "name".into(),
        arg.get_long().unwrap_or(arg.get_id().as_str()).into(),
    );
    if arg.get_long().is_none() {
        flag.insert("positional".into(), true.into());
    }
    if let Some(short) = arg.get_short() {
        flag.insert("short".into(), short.to_string().into());
    }
    flag.insert("type".into(), kind.name().into());
    flag.insert("required".into(), required.into());
    if let Some(help) = arg.get_help() {
        flag.insert("description".into(), help.to_string().into());
    }
    if is_list(arg) {
        flag.insert("list".into(), true.into());
    }
    if kind == FlagType::Enum {
        flag.insert("values".into(), values(arg).into());
    }
    if let Some(default) = default_of(arg, kind) {
        flag.insert("default".into(), default);
    }
    if let Some(env) = arg.get_env() {
        flag.insert("env".into(), env.to_string_lossy().into_owned().into());
    }
    if root
        .get_arguments()
        .any(|top| top.get_id() == arg.get_id() && top.is_global_set())
    {
        flag.insert("global".into(), true.into());
    }
    Value::Object(flag)
}

/// The flag the generator made for JSON or for the path of a file, when `flag` of `command` is one.
fn special(command: &str, flag: &str) -> Option<FlagType> {
    let listed = |table: &[(&str, &str)]| {
        table
            .iter()
            .any(|(listed_command, listed_flag)| *listed_command == command && *listed_flag == flag)
    };
    if listed(JSON_FLAGS) {
        Some(FlagType::Json)
    } else if listed(FILE_FLAGS) {
        Some(FlagType::File)
    } else {
        None
    }
}

fn required_by_params(command: &str, flag: &str) -> bool {
    REQUIRED_BY_PARAMS
        .iter()
        .any(|(listed_command, listed_flag)| *listed_command == command && *listed_flag == flag)
}

fn changes_data(command: &str) -> Option<bool> {
    CHANGES_DATA
        .iter()
        .find(|(listed, _)| *listed == command)
        .map(|(_, changes)| *changes)
}

fn docs_url(command: &str) -> Option<&'static str> {
    DOCS_URLS
        .iter()
        .find(|(listed, _)| *listed == command)
        .map(|(_, url)| *url)
}

/// What a flag takes, as far as clap tells: a switch, one of a few words, a number, or else a word.
fn type_of(arg: &Arg) -> FlagType {
    let id = arg.get_value_parser().type_id();
    if matches!(arg.get_action(), ArgAction::SetTrue | ArgAction::SetFalse)
        || id == TypeId::of::<bool>()
    {
        FlagType::Boolean
    } else if arg.get_id() == PROPERTIES {
        FlagType::Fields
    } else if !arg.get_possible_values().is_empty() {
        FlagType::Enum
    } else if matches!(arg.get_action(), ArgAction::Count)
        || integer_types().iter().any(|integer| id == *integer)
    {
        FlagType::Integer
    } else if id == TypeId::of::<f64>() || id == TypeId::of::<f32>() {
        FlagType::Number
    } else {
        FlagType::String
    }
}

/// A flag the line can repeat, or that takes its values separated by commas.
fn is_list(arg: &Arg) -> bool {
    matches!(arg.get_action(), ArgAction::Append) || arg.get_value_delimiter().is_some()
}

/// The default as the type of the flag has it: `10` for a number, not `"10"`.
fn default_of(arg: &Arg, kind: FlagType) -> Option<Value> {
    let text = arg
        .get_default_values()
        .first()?
        .to_string_lossy()
        .into_owned();
    let typed = match kind {
        FlagType::Integer => text.parse::<i64>().ok().map(Value::from),
        FlagType::Number => text.parse::<f64>().ok().map(Value::from),
        FlagType::Boolean => text.parse::<bool>().ok().map(Value::from),
        _ => None,
    };
    Some(typed.unwrap_or(Value::String(text)))
}
