//! `petstore __docs [DIR]`: adds the commands the spec does not describe to `reference.md`.
//!
//! The generator writes `reference.md` from the spec, so it does not list the custom commands of `commands/custom` nor the
//! built-in commands. This command walks the tree of the CLI, where both are, and writes each one under its group in the
//! format of the spec commands; a custom command that replaces a spec command replaces its entry. What it adds sits between
//! marker comments, which the next run takes out first. The `reference.yml` workflow runs it on every branch. Like
//! `man`, it is answered before the parser runs, so the help does not show it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use clap::{Arg, Command};

use crate::error::CliError;

const NAME: &str = "petstore";
const FILE: &str = "reference.md";
const START: &str = "<!-- cli:start -->\n";
const END: &str = "<!-- cli:end -->\n\n";
const COMMANDS: &str = "## Commands\n\n";
const GLOBAL_FLAGS: &str = "\n---\n\n## Global flags";

/// Merges the commands of `cli` that the spec does not describe into `dir/reference.md`. `generated` is the same tree with the
/// names the generator gave, which the spec sections carry, and `custom` are the paths of the custom commands, as `owners count`.
pub fn write(
    cli: &Command,
    generated: &Command,
    custom: &[String],
    dir: &Path,
) -> Result<(), CliError> {
    let path = dir.join(FILE);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| CliError::other(format!("cannot read {}: {error}", path.display())))?;
    let merged = merge(&text, cli, generated, custom);
    if merged != text {
        std::fs::write(&path, merged).map_err(|error| {
            CliError::other(format!("cannot write {}: {error}", path.display()))
        })?;
    }
    Ok(())
}

fn merge(text: &str, cli: &Command, generated: &Command, custom: &[String]) -> String {
    let custom: BTreeSet<&str> = custom.iter().map(String::as_str).collect();
    let mut text = without_markers(text);
    for path in &custom {
        text = without_section(&text, &format!("#### `{NAME} {path}`\n"));
    }
    let documented = documented(&text);
    let mut groups: BTreeMap<Vec<String>, (Vec<String>, String)> = BTreeMap::new();
    leaves(
        cli,
        generated,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut |words, original, command| {
            if custom.contains(original.join(" ").as_str())
                || !documented.contains(&original.join(" "))
            {
                groups
                    .entry(original[..original.len() - 1].to_vec())
                    .or_insert_with(|| (words[..words.len() - 1].to_vec(), String::new()))
                    .1
                    .push_str(&section(&words.join(" "), command));
            }
        },
    );
    let toc = text
        .find(COMMANDS)
        .and_then(|commands| find_from(&text, commands + COMMANDS.len(), "\n\n---"))
        .map_or(text.len(), |at| at + 1);
    let global_flags = text.find(GLOBAL_FLAGS).map_or(text.len(), |at| at + 1);
    let mut inserts: Vec<(usize, bool, String)> = Vec::new();
    for (parent, (shown, sections)) in groups {
        match text.find(&format!("### `{}`\n", group_title(&parent))) {
            Some(heading) => {
                let at = find_from(&text, heading, "\n---\n\n").map_or(text.len(), |at| at + 1);
                inserts.push((at, false, sections));
            }
            None => {
                let title = group_title(&shown);
                inserts.push((toc, true, format!("- [`{title}`](#{})\n", anchor(&title))));
                inserts.push((
                    global_flags,
                    true,
                    format!("---\n\n### `{title}`\n\n{sections}"),
                ));
            }
        }
    }
    // The positions are of the text without markers: inserting from the end keeps the others valid. At one position, the
    // commands of an existing group go before the new groups, and the new groups keep their order.
    inserts.sort_by_key(|&(at, new_group, _)| (at, new_group));
    for (at, _, content) in inserts.into_iter().rev() {
        text.insert_str(at, &format!("{START}{content}{END}"));
    }
    text
}

fn group_title(parent: &[String]) -> String {
    if parent.is_empty() {
        NAME.to_string()
    } else {
        format!("{NAME} {}", parent.join(" "))
    }
}

fn find_from(text: &str, from: usize, pattern: &str) -> Option<usize> {
    text[from..].find(pattern).map(|at| at + from)
}

fn without_markers(text: &str) -> String {
    let mut text = text.to_string();
    while let Some(start) = text.find(START) {
        let Some(end) = find_from(&text, start, END) else {
            break;
        };
        text.replace_range(start..end + END.len(), "");
    }
    text
}

fn without_section(text: &str, heading: &str) -> String {
    let Some(start) = text.find(heading) else {
        return text.to_string();
    };
    let after = start + heading.len();
    let end = [
        find_from(text, after, "\n#### "),
        find_from(text, after, "\n---"),
    ]
    .into_iter()
    .flatten()
    .min()
    .map_or(text.len(), |end| end + 1);
    format!("{}{}", &text[..start], &text[end..])
}

/// The paths of the commands the file already has a section for.
fn documented(text: &str) -> BTreeSet<String> {
    let prefix = format!("#### `{NAME} ");
    text.lines()
        .filter_map(|line| {
            line.strip_prefix(&prefix)?
                .strip_suffix('`')
                .map(String::from)
        })
        .collect()
}

fn visible(command: &Command) -> impl Iterator<Item = &Command> {
    command
        .get_subcommands()
        .filter(|sub| !sub.is_hide_set() && sub.get_name() != "help")
}

/// The command of `generated` that `sub` is, once an edit has renamed it: the new name is an alias there.
fn source<'a>(generated: &'a Command, sub: &Command) -> Option<&'a Command> {
    generated.find_subcommand(sub.get_name())
}

/// Visits the commands that have no commands beneath them, with their words as help shows them and the words the generator gave them.
fn leaves(
    command: &Command,
    generated: &Command,
    words: &mut Vec<String>,
    original: &mut Vec<String>,
    visit: &mut dyn FnMut(&[String], &[String], &Command),
) {
    for sub in visible(command) {
        let from = source(generated, sub);
        words.push(sub.get_name().to_string());
        original.push(from.unwrap_or(sub).get_name().to_string());
        if visible(sub).next().is_some() {
            leaves(sub, from.unwrap_or(sub), words, original, visit);
        } else {
            visit(words, original, sub);
        }
        words.pop();
        original.pop();
    }
}

fn section(path: &str, command: &Command) -> String {
    let mut lines = vec![format!("#### `{NAME} {path}`"), String::new()];
    let about = command
        .get_long_about()
        .or(command.get_about())
        .map(|about| paragraph(&about.to_string()));
    if let Some(about) = about.filter(|about| !about.is_empty()) {
        lines.extend([about, String::new()]);
    }
    let rows: Vec<String> = command
        .get_arguments()
        .filter(|arg| documents(arg))
        .map(row)
        .collect();
    if !rows.is_empty() {
        lines.push("| Flag | Type | Required | Description |".to_string());
        lines.push("|------|------|----------|-------------|".to_string());
        lines.extend(rows);
        lines.push(String::new());
    }
    lines.push(String::new());
    lines.join("\n")
}

fn documents(arg: &Arg) -> bool {
    !arg.is_hide_set()
        && !arg.is_global_set()
        && !matches!(arg.get_id().as_str(), "help" | "version")
}

fn row(arg: &Arg) -> String {
    let value = arg
        .get_value_names()
        .and_then(|names| names.first())
        .map(|name| name.to_string());
    let flag = match (arg.get_long(), arg.get_short()) {
        _ if arg.is_positional() => format!(
            "<{}>",
            value.unwrap_or_else(|| arg.get_id().to_string().to_uppercase())
        ),
        (Some(long), _) => format!("--{long}"),
        (None, Some(short)) => format!("-{short}"),
        (None, None) => arg.get_id().to_string(),
    };
    let kind = if arg.get_action().takes_values() {
        "string"
    } else {
        "boolean"
    };
    let help = arg
        .get_long_help()
        .or(arg.get_help())
        .map(|help| help.to_string())
        .unwrap_or_default();
    let required = if arg.is_required_set() { "Yes" } else { "No" };
    format!("| `{flag}` | {kind} | {required} | {} |", cell(&help))
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cell(text: &str) -> String {
    one_line(text).replace('\\', "\\\\").replace('|', "\\|")
}

/// One line that cannot start a heading, a quote, a list, a rule, a table or a code fence.
fn paragraph(text: &str) -> String {
    let line = one_line(text);
    if line.starts_with(['#', '>', '*', '+', '-', '`', '~', '|', '=', '_']) {
        format!("\\{line}")
    } else {
        line
    }
}

/// The anchor GitHub gives a heading: lower case, punctuation dropped, spaces as hyphens.
fn anchor(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '_' || c == '-' => Some(c),
            _ => None,
        })
        .collect()
}
