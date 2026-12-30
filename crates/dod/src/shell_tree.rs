//! Reads the syntax tree that shfmt gives of a script.

use std::collections::HashSet;
use std::fs::File;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::shell::Shell;
use crate::shell_settings::Tool;
use crate::toolchain::text;
use crate::under_main::named;

/// What `ask` finds in the tree of a script, or why there is no tree.
pub fn read<T: Send>(
    shell: &Shell,
    root: &Path,
    name: &str,
    ask: impl FnOnce(&Value) -> Option<T> + Send,
) -> Result<T, String> {
    let script = File::open(root.join(name)).map_err(|why| why.to_string())?;
    // It writes the tree of what it reads from its input alone. An option that names the dialect
    // keeps `.editorconfig` from naming another.
    let out = shell
        .command(Tool::Shfmt, root)?
        .args(["--to-json", "-ln=auto", "--filename", &named(name)])
        .stdin(script)
        .output()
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

/// What a script holds but for its layout and its comments. Two scripts that share this hold the
/// same commands.
pub fn commands(tree: &Value) -> Option<String> {
    let mut fields = tree.as_object()?.clone();
    // The script's own name may differ.
    fields.remove("Name");
    let mut commands = String::new();
    note_commands(&Value::Object(fields), None, &mut commands);
    Some(commands)
}

/// `here` is where the text of the here-document behind `<<-` starts that holds this node. The shell
/// drops each tab that starts a line of it.
fn note_commands(node: &Value, here: Option<&Value>, commands: &mut String) {
    match node {
        Value::Object(fields) => {
            let start = fields.get("Pos");
            let drops_tabs = fields.get("Op").is_some_and(|op| op == "<<-");
            commands.push('{');
            for (field, value) in fields {
                // shfmt writes `$(` for a backquote.
                if field == "Backquotes" || is_position(value) || holds_comments(value) {
                    continue;
                }
                commands.push_str(field);
                match (field.as_str(), value) {
                    ("Value", Value::String(text)) if here.is_some() => {
                        let text = without_tabs(text, start == here);
                        note_commands(&text.into(), None, commands);
                    }
                    ("Hdoc", text) if drops_tabs => {
                        note_commands(text, text.get("Pos"), commands);
                    }
                    (_, value) => note_commands(value, here, commands),
                }
            }
            commands.push('}');
        }
        Value::Array(nodes) => {
            commands.push('[');
            for node in nodes {
                note_commands(node, here, commands);
            }
            commands.push(']');
        }
        value => commands.push_str(&format!("{value},")),
    }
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

/// The text with no tab at the start of a line. A line behind one that ends in `\` goes on from it,
/// so the shell keeps its tabs. Where it joins the two, the tree has a text for each.
fn without_tabs(text: &str, starts_line: bool) -> String {
    let mut kept = String::new();
    let mut is_start = starts_line;
    for line in text.split_inclusive('\n') {
        kept.push_str(if is_start {
            line.trim_start_matches('\t')
        } else {
            line
        });
        is_start = !line.ends_with("\\\n");
    }
    kept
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
