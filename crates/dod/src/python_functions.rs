//! The lint rule's limit on the length of a Python function, which ruff does not count. The Python
//! of the project reads its own syntax, and no setting of the project moves the limit.

use dod_core::{Language, Pin};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule};
use crate::function_lines::{self, Function};
use crate::lint::{self, Beside, Linted, Words};
use crate::pins;
use crate::python::Python;
use crate::report::Listed;
use crate::under_main::Batch;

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
    let names: Vec<&str> = batch.files.keys().map(String::as_str).collect();
    let answers: Vec<Answer> = match python.read(COUNT, batch.root, &names) {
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
