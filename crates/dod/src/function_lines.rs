//! The lint rule's limit on the length of a Shell function, which shellcheck does not count. dod
//! reads shfmt's syntax tree, and no setting of the project moves the limit.

use std::collections::HashSet;

use dod_core::{Finding, Language, Pin};
use serde_json::Value;

use crate::check::{Code, Outcome, Rule};
use crate::lint::{self, Beside, Found, Linted, Words};
use crate::report::Listed;
use crate::settings::FUNCTION_LINES;
use crate::shell::Shell;
use crate::shell_tree::{self, line, offset};
use crate::under_main::Batch;
use crate::{pins, shfmt};

pub const RULE: Rule<Shell> = Rule {
    name: lint::RULE,
    language: Language::Shell,
    tool: "shfmt",
    pinned: &pins::SHFMT,
    version: shfmt::version,
    looser: |_| Vec::new(),
    judge,
};

const CHECK: &str = "function length";

pub struct Function {
    /// The line it is declared in, counted from 1.
    pub at: usize,
    pub lines: usize,
}

fn judge(shell: &Code<Shell>, pin: Pin) -> Outcome {
    let main = match &shell.sides.main {
        Ok(main) => main,
        Err(why) => return shell.no_main(pin, why),
    };
    let (mut on_main, _) = measure(&shell.tools, &shell.on_main(main));
    lint::rename(&mut on_main.found, &main.renames);
    let (own, measured) = measure(&shell.tools, &shell.own());
    let words = Words {
        tool: "shfmt",
        passed: format!("Shell functions measured: {measured}"),
        unread: "a script is missing or does not parse, so its functions have no known length",
        main_unread: Listed {
            saw: "shfmt cannot read every script of main, so a long function main has there reads \
                  as new"
                .into(),
            write: "mend that script on main in a change of its own, if such a function refuses \
                    this one"
                .into(),
        },
    };
    let beside = Beside {
        files: shell.files.clone(),
        own,
        mains: None,
        main: on_main,
    };
    lint::judge(shell, pin, beside, words)
}

/// The functions that are too long, and how many there are in all.
fn measure(shell: &Shell, batch: &Batch) -> (Linted, usize) {
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    let mut measured = 0;
    for name in batch.files.keys() {
        let source = std::fs::read(batch.root.join(name)).unwrap_or_default();
        let functions = match functions(shell, batch, name, &source) {
            Ok(functions) => functions,
            Err(why) => {
                linted.is_complete = false;
                linted.log.push_str(&format!("{name}: {}\n", why.trim()));
                continue;
            }
        };
        measured += functions.len();
        linted.found.extend(too_long(name, &source, &functions));
    }
    (linted, measured)
}

/// The functions of a file that hold more lines than the standard takes.
pub fn too_long(name: &str, source: &[u8], functions: &[Function]) -> Vec<Found> {
    let long = functions.iter();
    let long = long.filter(|function| function.lines > FUNCTION_LINES as usize);
    long.map(|Function { at, lines }| {
        let line = source.split(|byte| *byte == b'\n').nth(at - 1);
        let line = String::from_utf8_lossy(line.unwrap_or_default().trim_ascii());
        Found {
            shown: format!(
                "{name}:{at}: {CHECK}: {lines} lines, over the standard's {FUNCTION_LINES}\n    \
                 {line}\n"
            ),
            code: format!("{at} | {line}"),
            finding: Finding {
                check: CHECK.into(),
                file: name.into(),
                line: line.into(),
            },
            is_named: true,
            at: *at,
            column: None,
            words: format!("{lines} lines, and the limit is {FUNCTION_LINES}"),
        }
    })
    .collect()
}

fn functions(
    shell: &Shell,
    batch: &Batch,
    name: &str,
    source: &[u8],
) -> Result<Vec<Function>, String> {
    shell_tree::read(shell, batch.root, name, |tree| {
        let mut functions = Vec::new();
        find(tree, source, &shell_tree::comments(tree), &mut functions)?;
        Some(functions)
    })
}

/// `None` where the tree does not say what dod asks of it.
fn find(
    node: &Value,
    source: &[u8],
    comments: &HashSet<usize>,
    functions: &mut Vec<Function>,
) -> Option<()> {
    let fields = match node {
        Value::Object(fields) => fields,
        Value::Array(nodes) => {
            return nodes
                .iter()
                .try_for_each(|node| find(node, source, comments, functions));
        }
        _ => return Some(()),
    };
    // A test of bats is a function too.
    if let Some("FuncDecl" | "TestDecl") = fields.get("Type").and_then(Value::as_str) {
        let body = fields.get("Body")?.get("Cmd")?;
        let (start, end) = (offset(body.get("Pos")?)?, offset(body.get("End")?)?);
        // The brackets are no part of what they hold.
        let bracket = match body.get("Type")?.as_str()? {
            "Block" | "Subshell" => 1,
            _ => 0,
        };
        let held = source.get(start + bracket..end.checked_sub(bracket)?)?;
        functions.push(Function {
            at: line(fields.get("Pos")?)?,
            lines: count(held, start + bracket, comments),
        });
    }
    fields
        .values()
        .try_for_each(|field| find(field, source, comments, functions))
}

/// The lines of a function's body, without blank ones and those of a comment alone, as clippy
/// counts them. `from` is where the body stands in the script.
fn count(body: &[u8], from: usize, comments: &HashSet<usize>) -> usize {
    let mut start = from;
    let mut lines = 0;
    for line in body.split(|byte| *byte == b'\n') {
        let text = line.trim_ascii_start();
        let first = start + line.len() - text.len();
        if !text.is_empty() && !comments.contains(&first) {
            lines += 1;
        }
        start += line.len() + 1;
    }
    lines
}
