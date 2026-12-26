//! Reads which lines of a script hold commands. No comment takes one out, or a change could say
//! that its own lines need no test.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Map, Value};

use crate::code_lines::{Lines, Range};
use crate::shell::Shell;
use crate::shell_tree::{self, line};

pub fn read(shell: &Shell, root: &Path, name: &str) -> Result<Lines, String> {
    let source = std::fs::read(root.join(name)).map_err(|why| why.to_string())?;
    shell_tree::read(shell, root, name, |tree| {
        let comments = shell_tree::comments(tree);
        let mut reader = Reader {
            texts: texts(&source, &comments),
            lines: Lines::default(),
        };
        reader.node(tree, Place::default())?;
        reader.lines.written = reader.lines.statements.keys().copied().collect();
        Some(reader.lines)
    })
}

/// Each line without the space around it, and as an empty one where it holds a comment alone.
fn texts<'s>(source: &'s [u8], comments: &HashSet<usize>) -> Vec<&'s [u8]> {
    let mut start = 0;
    let lines = source.split(|byte| *byte == b'\n').map(|line| {
        let text = line.trim_ascii_start();
        let first = start + line.len() - text.len();
        start += line.len() + 1;
        match comments.contains(&first) {
            true => &[],
            false => text.trim_ascii_end(),
        }
    });
    lines.collect()
}

struct Reader<'s> {
    texts: Vec<&'s [u8]>,
    lines: Lines,
}

/// Where a node of the tree stands.
#[derive(Clone, Copy, Default)]
struct Place {
    /// What the smallest statement around it spans.
    statement: Option<Range>,
    /// Whether a statement here runs whenever that one does.
    is_part: bool,
}

impl Reader<'_> {
    /// `None` where the tree does not say what dod asks of it.
    fn node(&mut self, node: &Value, mut at: Place) -> Option<()> {
        let fields = match node {
            Value::Object(fields) => fields,
            Value::Array(nodes) => {
                return nodes.iter().try_for_each(|node| self.node(node, at));
            }
            _ => return Some(()),
        };
        match fields.get("Type").and_then(Value::as_str) {
            Some("FuncDecl" | "TestDecl") => {
                return self.node(fields.get("Body")?, Place::default());
            }
            Some("CmdSubst" | "ProcSubst") => {
                at.is_part = is_one_command(fields)?;
                if !at.is_part {
                    self.lines.unnamed.push(span(fields)?);
                }
            }
            // A statement carries no type.
            None if fields.contains_key("Cmd") => {
                if !at.is_part {
                    let (first, last) = span(fields)?;
                    at.statement = Some((first, last));
                    if first < last && is_command(fields.get("Cmd")?)? {
                        self.lines.commands.push((first, last));
                    }
                }
            }
            // Bash starts nothing for a redirection alone, such as `>file`, and never notes it.
            None if fields.contains_key("Redirs") => return Some(()),
            _ => {}
        }
        if fields.contains_key("Parts") || fields.contains_key("ValuePos") {
            self.word(span(fields)?, at.statement?);
        }
        for (name, field) in fields {
            self.node(field, at)?;
            if name == "Hdoc" {
                // The word that ends a here-document stands there alone.
                let (_, last) = span(field.as_object()?)?;
                self.lines.statements.remove(&last);
            }
        }
        Some(())
    }

    /// Notes the statement around each line of a word but those of brackets and quotes alone.
    fn word(&mut self, (first, last): Range, around: Range) {
        for line in first..=last {
            let text = self.texts.get(line - 1).copied().unwrap_or_default();
            if text.iter().any(|byte| !b" \t(){}\"'`;&|\\".contains(byte)) {
                self.lines.around(line, around);
            }
        }
    }
}

fn span(fields: &Map<String, Value>) -> Option<Range> {
    Some((line(fields.get("Pos")?)?, line(fields.get("End")?)?))
}

/// Whether a command substitution holds one command or one pipeline, which runs whenever the
/// statement around it does. Of any other, Bash names no line that ran.
fn is_one_command(substitution: &Map<String, Value>) -> Option<bool> {
    let statements = substitution.get("Stmts").and_then(Value::as_array);
    Some(match statements.map_or(&[][..], Vec::as_slice) {
        [] => true,
        [one] => is_simple(one)?,
        _ => false,
    })
}

fn is_simple(statement: &Value) -> Option<bool> {
    let Some(command) = statement.get("Cmd") else {
        return Some(true);
    };
    if command.get("Type")?.as_str()? != "BinaryCmd" {
        return is_command(command);
    }
    let is_pipe = matches!(command.get("Op")?.as_str()?, "|" | "|&");
    Some(is_pipe && is_simple(command.get("X")?)? && is_simple(command.get("Y")?)?)
}

/// Whether Bash runs it as one command, with no other statement inside but in a substitution.
fn is_command(command: &Value) -> Option<bool> {
    let kinds = [
        "CallExpr",
        "DeclClause",
        "TestClause",
        "ArithmCmd",
        "LetClause",
    ];
    Some(kinds.contains(&command.get("Type")?.as_str()?))
}
