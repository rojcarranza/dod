//! Reads the syntax tree that shfmt gives of a script.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::shell::Shell;
use crate::shell_settings::Tool;
use crate::toolchain::{on_text, text};
use crate::under_main::named;

/// What `ask` finds in the tree of a script, or why there is no tree.
pub fn read<T: Send>(
    shell: &Shell,
    root: &Path,
    name: &str,
    ask: impl FnOnce(&Value) -> Option<T> + Send,
) -> Result<T, String> {
    let script = std::fs::read(root.join(name)).map_err(|why| why.to_string())?;
    // An option that names the dialect keeps `.editorconfig` from naming another.
    in_tree(shell, root, name, &["-ln=auto"], &script, ask)
}

/// What a text holds but for its layout and its comments, as shfmt reads it at the place of a script
/// with the settings that count there. Two texts that share this hold the same commands to shfmt.
pub fn commands(shell: &Shell, root: &Path, name: &str, text: &[u8]) -> Result<String, String> {
    in_tree(shell, root, name, &[], text, |tree| {
        let mut commands = String::new();
        note_commands(tree, None, &mut commands);
        Some(commands)
    })
}

fn in_tree<T: Send>(
    shell: &Shell,
    root: &Path,
    name: &str,
    options: &[&str],
    script: &[u8],
    ask: impl FnOnce(&Value) -> Option<T> + Send,
) -> Result<T, String> {
    let mut shfmt = shell.command(Tool::Shfmt, root)?;
    // It writes the tree of what it reads from its input alone.
    shfmt.args(["--to-json", "--filename", &named(name)]);
    let out = on_text(shfmt.args(options), script)
        .map_err(|why| format!("shfmt did not start: {why}"))?;
    if !out.status.success() {
        return Err(text(&out));
    }
    // A chain of a hundred commands nests the tree that deep, and reading it takes stack.
    const STACK: usize = 256 << 20;
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || {
                let mut json = serde_json::Deserializer::from_slice(&out.stdout);
                json.disable_recursion_limit();
                let tree = Value::deserialize(&mut json).map_err(|why| why.to_string())?;
                let unread = "shfmt's syntax tree is not one that dod can read";
                ask(&tree).ok_or_else(|| unread.into())
            })
            .map_err(|why| why.to_string())?
            .join()
            .unwrap_or_else(|_| Err("the syntax tree could not be read".into()))
    })
}

/// What a shell does to the lines of a here-document. bash does it before it reads a command that
/// stands in them, and dash leaves such a command its tabs. Either may run a script, so what has to
/// hold there holds for both.
#[derive(Clone, Copy)]
struct Here<'a> {
    /// Where its text starts.
    start: Option<&'a Value>,
    /// Behind `<<-` it drops each tab that starts a line.
    drops_tabs: bool,
    /// Where its word has no quotes, or it stands in one like that, bash first joins a line to one
    /// that ends in `\`, whose tabs can then stay.
    joins: bool,
}

impl<'a> Here<'a> {
    /// What it does to the text of this redirection, which may stand in another.
    fn of(redirection: &'a Map<String, Value>, within: Option<Self>) -> Self {
        let is_quoted = redirection.get("Word").is_some_and(is_quoted);
        Self {
            start: redirection.get("Hdoc").and_then(|text| text.get("Pos")),
            drops_tabs: redirection.get("Op").is_some_and(|op| op == "<<-"),
            joins: within.is_some_and(|here| here.joins) || !is_quoted,
        }
    }

    /// What the shell keeps of this part of the text.
    fn keeps(&self, text: &str, start: Option<&Value>) -> String {
        if !self.drops_tabs {
            return text.into();
        }
        let mut kept = String::new();
        let mut is_start = start == self.start;
        for line in text.split_inclusive('\n') {
            kept.push_str(if is_start {
                line.trim_start_matches('\t')
            } else {
                line
            });
            let line = line.trim_end_matches('\n');
            // A pair of `\` stands for one and joins nothing.
            let backslashes = line.len() - line.trim_end_matches('\\').len();
            is_start = !(self.joins && backslashes % 2 == 1);
        }
        kept
    }

    /// Whether this is nothing but tabs that go, in front of what the shell fills in.
    fn drops(&self, node: &Value) -> bool {
        let is_dropped =
            |text: &str| !text.is_empty() && self.keeps(text, node.get("Pos")).is_empty();
        node["Value"].as_str().is_some_and(is_dropped)
    }
}

/// `here` is the here-document that holds this node.
fn note_commands(node: &Value, here: Option<Here>, commands: &mut String) {
    match node {
        Value::Object(fields) => {
            let is_command = fields.get("Type").is_some_and(|kind| kind == "CmdSubst");
            let here = here.map(|here| Here {
                drops_tabs: here.drops_tabs && !is_command,
                ..here
            });
            commands.push('{');
            for (field, value) in fields {
                // The older or longer ways to write the same: a backquote, `${a}`, `$[1]` and a
                // loop in braces.
                let is_way = ["Backquotes", "Short", "Bracket", "Braces"].contains(&&**field);
                // Where shfmt finds no end of a here-document, it writes one.
                if field == "ClosePos" {
                    commands.push_str(field);
                }
                if is_way || is_position(value) || holds_comments(value) {
                    continue;
                }
                if field == "Hdoc" {
                    let mut text = String::new();
                    note_commands(&value["Parts"], Some(Here::of(fields, here)), &mut text);
                    // One with no text has no tree either.
                    if text != "[]" {
                        commands.push_str(field);
                        commands.push_str(&text);
                    }
                    continue;
                }
                commands.push_str(field);
                match (value, here) {
                    (Value::String(text), Some(here)) if field == "Value" => {
                        let text = here.keeps(text, fields.get("Pos"));
                        note_commands(&text.into(), None, commands);
                    }
                    _ => note_commands(value, here, commands),
                }
            }
            commands.push('}');
        }
        Value::Array(nodes) => {
            commands.push('[');
            for node in nodes {
                if !here.is_some_and(|here| here.drops(node)) {
                    note_commands(node, here, commands);
                }
            }
            commands.push(']');
        }
        value => commands.push_str(&format!("{value},")),
    }
}

/// Whether the word that ends a here-document is quoted, in part or as a whole.
fn is_quoted(word: &Value) -> bool {
    let parts = word.get("Parts").and_then(Value::as_array);
    let is_quote = |part: &Value| match part["Type"].as_str() {
        Some("SglQuoted" | "DblQuoted") => true,
        _ => part["Value"]
            .as_str()
            .is_some_and(|text| text.contains('\\')),
    };
    parts.is_some_and(|parts| parts.iter().any(is_quote))
}

fn is_position(value: &Value) -> bool {
    let fields = value.as_object().filter(|fields| !fields.is_empty());
    let is_part = |name: &String| matches!(name.as_str(), "Offset" | "Line" | "Col");
    fields.is_some_and(|fields| fields.keys().all(is_part))
}

/// Whether these are the comments that stand before a command, or behind the last one of a block.
fn holds_comments(value: &Value) -> bool {
    let nodes = value.as_array().filter(|nodes| !nodes.is_empty());
    nodes.is_some_and(|nodes| nodes.iter().all(|node| node.get("Hash").is_some()))
}

/// Where a position is in the script, in bytes.
pub fn offset(position: &Value) -> Option<usize> {
    position.get("Offset")?.as_u64()?.try_into().ok()
}

/// The line of a position, counted from 1.
pub fn line(position: &Value) -> Option<usize> {
    position.get("Line")?.as_u64()?.try_into().ok()
}

/// Where each comment starts. A `#` in a here-document is text, which only the tree can tell.
pub fn comments(tree: &Value) -> HashSet<usize> {
    let mut comments = HashSet::new();
    note_comments(tree, &mut comments);
    comments
}

fn note_comments(node: &Value, comments: &mut HashSet<usize>) {
    match node {
        Value::Object(fields) => {
            comments.extend(fields.get("Hash").and_then(offset));
            fields.values().for_each(|f| note_comments(f, comments));
        }
        Value::Array(nodes) => nodes.iter().for_each(|n| note_comments(n, comments)),
        _ => {}
    }
}
