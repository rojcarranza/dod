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
struct Place<'t> {
    /// What the smallest statement around it spans.
    statement: Option<Range>,
    /// Whether a statement here runs whenever that one does.
    is_part: bool,
    /// The first line of what Bash may pass over although that one runs, such as `${2:+...}`.
    optional: Option<usize>,
    /// Whether it is in a substitution that Bash may pass over, or in one of more than one command.
    /// Bash says nothing of what it ran there either, and may give the command around it the number
    /// of a line in there. So each line after the first of `optional` stands alone.
    is_unnamed: bool,
    /// The command that a substitution of more than one always runs, so it is no part of that.
    opening: Option<&'t Value>,
}

impl<'t> Reader<'_> {
    /// `None` where the tree does not say what dod asks of it.
    fn node(&mut self, node: &'t Value, mut at: Place<'t>) -> Option<()> {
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
                let (first, last) = span(fields)?;
                at.is_part = is_one_command(fields)?;
                if !at.is_part && at.optional.is_none() {
                    at.optional = Some(first);
                    at.opening = opening(fields)?;
                }
                at.is_unnamed = at.optional.is_some();
                if at.is_unnamed {
                    self.lines.unnamed.push((first, last));
                }
            }
            Some("ParamExp") => at.optional = at.optional.or(Some(span(fields)?.0)),
            // A statement carries no type.
            None if fields.contains_key("Cmd") => {
                if at
                    .opening
                    .is_some_and(|opening| std::ptr::eq(opening, node))
                {
                    at.optional = None;
                    at.is_unnamed = false;
                }
                if !at.is_part {
                    let (first, last) = span(fields)?;
                    at.statement = Some((first, last));
                    if first < last && !at.is_unnamed && is_command(fields.get("Cmd")?)? {
                        self.lines.commands.push((first, last));
                    }
                }
            }
            // Bash starts nothing for a redirection alone, such as `>file`, and never notes it. It
            // does start what the name of the file holds.
            None if fields.contains_key("Redirs") => {
                if !at.is_part {
                    at.statement = None;
                    at.optional = Some(span(fields)?.0);
                }
                let mut inside = Vec::new();
                substitutions(fields.get("Redirs")?, &mut inside);
                return inside.into_iter().try_for_each(|one| self.node(one, at));
            }
            _ => {}
        }
        if fields.contains_key("Parts") || fields.contains_key("ValuePos") {
            self.word(span(fields)?, at)?;
        }
        for (name, field) in fields {
            let mut at = at;
            if at.optional.is_none() && is_optional(fields, name) {
                at.optional = first_line(field);
            }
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
    /// `None` where no statement stands around it.
    fn word(&mut self, (first, last): Range, at: Place) -> Option<()> {
        for line in first..=last {
            let around = match (at.is_unnamed, at.optional) {
                (true, Some(optional)) if line > optional => (line, line),
                // The line of a redirection alone, which is no code.
                (true, _) if at.statement.is_none() => continue,
                _ => at.statement?,
            };
            let text = self.texts.get(line - 1).copied().unwrap_or_default();
            if text.iter().any(|byte| !b" \t(){}\"'`;&|\\".contains(byte)) {
                self.lines.around(line, around);
            }
        }
        Some(())
    }
}

/// Whether the field is a part of a `[[ ... ]]` or a pattern of a `case` that Bash may not come to,
/// since one before it decides.
fn is_optional(fields: &Map<String, Value>, name: &str) -> bool {
    let text = |key| fields.get(key).and_then(Value::as_str);
    let is_and_or =
        || text("Type") == Some("BinaryTest") && matches!(text("Op"), Some("&&" | "||"));
    name == "Patterns" || name == "Y" && is_and_or()
}

/// The line where the first node of these starts.
fn first_line(node: &Value) -> Option<usize> {
    match node {
        Value::Object(fields) => line(fields.get("Pos")?),
        Value::Array(nodes) => nodes.iter().find_map(first_line),
        _ => None,
    }
}

/// The outermost substitutions in a node.
fn substitutions<'t>(node: &'t Value, found: &mut Vec<&'t Value>) {
    match node {
        Value::Object(fields) => {
            let kind = fields.get("Type").and_then(Value::as_str);
            if let Some("CmdSubst" | "ProcSubst") = kind {
                found.push(node);
            } else {
                fields
                    .values()
                    .for_each(|field| substitutions(field, found));
            }
        }
        Value::Array(nodes) => nodes.iter().for_each(|node| substitutions(node, found)),
        _ => {}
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

/// The command or the pipeline that a substitution of more than one starts with, as in
/// `$(first || second)`. One that chooses what it runs, such as `if`, is none.
fn opening(substitution: &Map<String, Value>) -> Option<Option<&Value>> {
    let statements = substitution.get("Stmts").and_then(Value::as_array);
    let Some(mut statement) = statements.and_then(|statements| statements.first()) else {
        return Some(None);
    };
    while let Some(command) = statement.get("Cmd")
        && let Some("&&" | "||") = command.get("Op").and_then(Value::as_str)
    {
        statement = command.get("X")?;
    }
    Some(is_simple(statement)?.then_some(statement))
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
