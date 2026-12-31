//! ruff on Python files: the format rule, where the project names no other formatter, and the lint
//! rule on the change and on main, and on the change once more under main's settings where they
//! differ. Each file is named to it, so that no `exclude` takes one out.

use std::collections::HashMap;
use std::path::Path;
use std::process::Output;

use dod_core::{Finding, Language, Pin};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule};
use crate::lint::{self, Beside, Found, Linted, Words, marked};
use crate::python::Python;
use crate::python_format::Run;
use crate::python_settings::Tool;
use crate::report::Listed;
use crate::toolchain::text;
use crate::under_main::{Batch, Settles};
use crate::{pins, python_format};

pub const FORMAT: Rule<Python> = python_format::rule(
    "ruff",
    &pins::RUFF,
    version,
    |python| {
        let settings = &python.tools.settled().change;
        settings.looser_formats(Tool::Ruff)
    },
    |python, pin| python_format::judge(python, pin, Tool::Ruff),
);

pub const LINT: Rule<Python> = Rule {
    name: lint::RULE,
    language: Language::Python,
    tool: "ruff",
    pinned: &pins::RUFF,
    version,
    looser: |python| python.tools.settled().change.looser_lints(),
    judge,
};

fn version(python: &Code<Python>) -> Result<String, String> {
    let root = &python.sides.change.tree.root;
    python.tools.version(Tool::Ruff, root)
}

/// `ruff format` on each file of a batch, where it prints what it would change or writes it.
pub fn format(python: &Python, batch: &Batch, run: Run) -> Result<Vec<Output>, String> {
    let files: Vec<&String> = batch.files.keys().collect();
    python.run(Tool::Ruff, batch, &files, |command| {
        // Under `--quiet` it does not say which file it cannot parse.
        command.args(["format", "--no-cache", "--no-force-exclude"]);
        if run == Run::Prints {
            command.arg("--diff");
        }
    })
}

#[derive(Deserialize)]
struct Printed {
    /// `None` for code that does not parse, in some releases.
    code: Option<String>,
    filename: String,
    location: Option<Location>,
    message: String,
}

#[derive(Deserialize)]
struct Location {
    row: usize,
    column: usize,
}

fn judge(python: &Code<Python>, pin: Pin) -> Outcome {
    let main = match &python.sides.main {
        Ok(main) => main,
        Err(why) => return python.no_main(pin, why),
    };
    let ruff = |batches: &[Batch]| check(&python.tools, batches);
    let mut on_main = ruff(&[python.on_main(main)]);
    lint::rename(&mut on_main.found, &main.renames);
    let mains = python.under_main(Tool::Ruff);

    let words = Words {
        tool: "ruff",
        passed: format!("Python files read by ruff: {}", python.files.len()),
        unread: "a file is missing or does not parse, or ruff does not know one of its settings",
        main_unread: Listed {
            saw:
                "ruff cannot read every Python file of main, so a finding main has there reads as \
                  new"
                .into(),
            write: "mend that file on main in a change of its own, if such a finding refuses this \
                    one"
            .into(),
        },
    };
    let beside = Beside {
        files: python.files.clone(),
        own: ruff(&[python.own()]),
        mains: (!mains.is_empty()).then(|| ruff(&mains)),
        main: on_main,
    };
    lint::judge(python, pin, beside, words)
}

fn check(python: &Python, batches: &[Batch]) -> Linted {
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    for batch in batches.iter().filter(|batch| !batch.files.is_empty()) {
        if let Err(why) = read(python, batch, &mut linted) {
            linted.is_complete = false;
            linted.log.push_str(&why);
        }
    }
    linted
        .found
        .sort_by_cached_key(|found| (found.finding.file.clone(), found.at, found.shown.clone()));
    linted
}

fn read(python: &Python, batch: &Batch, linted: &mut Linted) -> Result<(), String> {
    let files: Vec<&String> = batch.files.keys().collect();
    let outs = python.run(Tool::Ruff, batch, &files, |command| {
        command.args(["check", "--no-fix", "--no-cache", "--no-force-exclude"]);
        command.arg("--output-format=json");
    })?;
    let mut sources = Sources::new(batch.root);
    for out in outs {
        // It exits with 2 where it did not do its work.
        let printed: Option<Vec<Printed>> = matches!(out.status.code(), Some(0 | 1))
            .then(|| serde_json::from_slice(&out.stdout).ok())
            .flatten();
        for one in printed.ok_or_else(|| text(&out))? {
            let (at, column) = one.location.map_or((0, 1), |at| (at.row, at.column));
            let whole = sources.line(&one.filename, at);
            let line = whole.trim().to_string();
            let file = batch.in_change(&one.filename);
            let is_unread = matches!(one.code.as_deref(), None | Some("invalid-syntax" | "E902"));
            let check = one.code.unwrap_or_else(|| "invalid-syntax".into());
            let words = one.message;
            let shown = format!("{file}:{at}:{column}: {check}: {words}\n    {line}\n");
            if is_unread {
                linted.is_complete = false;
                linted.log.push_str(&shown);
            }
            linted.found.push(Found {
                finding: Finding { check, file, line },
                is_named: true,
                at,
                column: Some(column),
                words,
                code: marked(&whole, at, column),
                shown,
            });
        }
    }
    Ok(())
}

/// The lines of the files that a tool names, each file read once.
pub struct Sources<'a> {
    root: &'a Path,
    read: HashMap<String, Vec<String>>,
}

impl<'a> Sources<'a> {
    pub fn new(root: &'a Path) -> Self {
        Self {
            root,
            read: HashMap::new(),
        }
    }

    /// One line, counted from 1.
    pub fn line(&mut self, file: &str, number: usize) -> String {
        let root = self.root;
        let lines = self.read.entry(file.into()).or_insert_with(|| {
            let text = std::fs::read(root.join(file)).unwrap_or_default();
            String::from_utf8_lossy(&text)
                .lines()
                .map(String::from)
                .collect()
        });
        let line = number.checked_sub(1).and_then(|at| lines.get(at));
        line.cloned().unwrap_or_default()
    }
}
