//! The lint rule's limit on the length of a Python function, which ruff does not count. The Python
//! of the project reads its own syntax, and no setting of the project moves the limit.

use std::io::Write;
use std::process::{Command, Stdio};

use dod_core::{Language, Pin};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule};
use crate::function_lines::{self, Function};
use crate::lint::{self, Beside, Linted, Words};
use crate::pins;
use crate::python::{Python, clean};
use crate::report::Listed;
use crate::toolchain::text;
use crate::under_main::{Batch, named};

pub const RULE: Rule<Python> = Rule {
    name: lint::RULE,
    language: Language::Python,
    tool: "python",
    pinned: &pins::PYTHON,
    version: |python| python.tools.python_version(),
    looser: |_| Vec::new(),
    judge,
};

const COUNT: &str = include_str!("python_functions.py");

/// What Python answers for one file.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Answer {
    /// The line of each function, and how many lines it holds.
    Functions(Vec<(usize, usize)>),
    Error(String),
}

fn judge(python: &Code<Python>, pin: Pin) -> Outcome {
    let main = match &python.sides.main {
        Ok(main) => main,
        Err(why) => return python.no_main(pin, why),
    };
    let (mut on_main, _) = measure(&python.tools, &python.on_main(main));
    lint::rename(&mut on_main.found, &main.renames);
    let (own, measured) = measure(&python.tools, &python.own());
    let words = Words {
        tool: "python",
        passed: format!("Python functions measured: {measured}"),
        unread: "a file is missing or does not parse, so its functions have no known length",
        main_unread: Listed {
            saw:
                "Python cannot read every file of main, so a long function main has there reads as \
                  new"
                .into(),
            write:
                "mend that file on main in a change of its own, if such a function refuses this \
                    one"
                .into(),
        },
    };
    let beside = Beside {
        files: python.files.clone(),
        own,
        mains: None,
        main: on_main,
    };
    lint::judge(python, pin, beside, words)
}

/// The functions that are too long, and how many there are in all.
fn measure(python: &Python, batch: &Batch) -> (Linted, usize) {
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    let answers = match ask(python, batch) {
        Ok(answers) => answers,
        Err(why) => {
            linted.is_complete = false;
            linted.log = why;
            return (linted, 0);
        }
    };
    let mut measured = 0;
    for (name, answer) in batch.files.keys().zip(answers) {
        let functions = match answer {
            Answer::Functions(functions) => functions,
            Answer::Error(why) => {
                linted.is_complete = false;
                linted.log.push_str(&format!("{name}: {why}\n"));
                continue;
            }
        };
        measured += functions.len();
        let functions: Vec<Function> = functions
            .into_iter()
            .map(|(at, lines)| Function { at, lines })
            .collect();
        let source = std::fs::read(batch.root.join(name)).unwrap_or_default();
        let too_long = function_lines::too_long(name, &source, &functions);
        linted.found.extend(too_long);
    }
    (linted, measured)
}

/// One answer for each file, in their order.
fn ask(python: &Python, batch: &Batch) -> Result<Vec<Answer>, String> {
    if batch.files.is_empty() {
        return Ok(Vec::new());
    }
    let mut command = Command::new(python.python()?);
    let mut asked = clean(&mut command)
        .current_dir(batch.root)
        // The first two keep the project's own modules from standing in for Python's.
        .args(["-I", "-S", "-W", "ignore", "-c", COUNT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| format!("Python did not start: {why}"))?;
    let names: String = batch
        .files
        .keys()
        .map(|name| format!("{}\0", named(name)))
        .collect();
    if let Some(mut input) = asked.stdin.take() {
        // It reads every name before it answers. One that ended early says why itself.
        input.write_all(names.as_bytes()).ok();
    }
    let out = asked
        .wait_with_output()
        .map_err(|why| format!("Python did not end: {why}"))?;
    let printed = String::from_utf8_lossy(&out.stdout);
    let answers: Option<Vec<Answer>> = printed
        .lines()
        .map(|line| serde_json::from_str(line).ok())
        .collect();
    let answers = answers.filter(|all| all.len() == batch.files.len() && out.status.success());
    answers.ok_or_else(|| text(&out))
}
