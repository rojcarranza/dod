//! The types rule on Python files: mypy on every tracked one, with the packages that the project
//! installed, under the change's settings and under main's.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::process::{Command, Output};

use dod_core::{Finding, Language, Pin, Status, ToolRun, stricter};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule, counts};
use crate::lint::{Found, marked};
use crate::python::{Python, import_folders, module};
use crate::python_settings::{Tool, speaks_to_mypy};
use crate::report::Fix;
use crate::ruff::Sources;
use crate::toolchain::text;
use crate::under_main::{Batch, Settles, named};
use crate::{pins, types};

pub const RULE: Rule<Python> = Rule {
    name: types::NAME,
    language: Language::Python,
    tool: "mypy",
    pinned: &pins::MYPY,
    version: |python| {
        let root = &python.sides.change.tree.root;
        python.tools.version(Tool::Mypy, root)
    },
    looser: |python| python.tools.settled().change.looser_types(),
    judge,
};

/// One error or note, as `--output json` writes it.
#[derive(Deserialize)]
struct Printed {
    file: String,
    /// Under 1 for one that is about a whole file.
    line: i64,
    /// Counted from 0.
    column: i64,
    message: String,
    hint: Option<String>,
    code: Option<String>,
    severity: String,
}

/// What mypy gave under one side's settings.
struct Ran {
    run: ToolRun,
    errors: Vec<Found>,
    log: String,
}

fn judge(python: &Code<Python>, pin: Pin) -> Outcome {
    if let Err(why) = &python.sides.main {
        return python.no_main(pin, why);
    }
    // mypy takes the syntax and the library of the Python that it is given.
    let root = &python.sides.change.tree.root;
    let version = python.tools.python_version();
    let state = pins::PYTHON.judge(root, python.tracked, version, RULE.name, "Python");
    if let Some(fix) = state.fix {
        return Outcome {
            issues: state.issues,
            ..Outcome::refused(python.status(state.pin, None), fix, state.log)
        };
    }

    let own = check(&python.tools, &[python.own()]);
    let mains = python.under_main(Tool::Mypy);
    let mains = (!mains.is_empty()).then(|| check(&python.tools, &mains));
    let mains_run = mains.as_ref().map_or(own.run, |mains| mains.run);
    let status = python.status(pin, stricter(Some(own.run), Some(mains_run)));
    match mains {
        Some(mains) if own.run == ToolRun::Clean => outcome(python, status, mains, true),
        _ => outcome(python, status, own, false),
    }
}

fn outcome(python: &Code<Python>, status: Status, ran: Ran, is_mains: bool) -> Outcome {
    let under = if is_mains {
        "under main's settings, "
    } else {
        ""
    };
    match status {
        Status::Pass => Outcome {
            counts: Some((python.files.len(), 0)),
            log: ran.log,
            ..Outcome::new(
                status,
                format!("Python files read by mypy: {}", python.files.len()),
            )
        },
        Status::Fail => {
            let cause = match is_mains {
                true => {
                    "the change sets mypy otherwise than main, and the code has to pass under both"
                }
                false => "the whole project has to pass, whichever change broke it",
            };
            let places: Vec<String> = ran.errors.iter().map(Found::place).collect();
            let fix = Fix {
                saw: format!("{under}{}", places.join(", ")),
                cause: cause.into(),
                write: "mend each error that the log names, then run dod check again".into(),
            };
            let faulty = ran.errors.iter().map(|error| error.finding.file.as_str());
            // It reads no other file once one does not parse.
            let is_whole = !ran.errors.iter().any(|error| error.finding.check == SYNTAX);
            Outcome {
                counts: is_whole.then(|| counts(&python.files, faulty)),
                fix: Some(fix),
                issues: ran.errors.iter().map(|error| error.issue(cause)).collect(),
                log: ran.log,
                ..Outcome::new(
                    status,
                    format!("{under}mypy finds errors: {}", ran.errors.len()),
                )
            }
        }
        _ => {
            let fix = Fix {
                saw: format!("{under}mypy did not do its work"),
                cause: "mypy stopped before it judged every file, as it does where it cannot tell \
                        which module a file is"
                    .into(),
                write: "mend what the log names, then run dod check again".into(),
            };
            Outcome::refused(status, fix, ran.log)
        }
    }
}

/// The code of an error in a file that does not parse.
const SYNTAX: &str = "syntax";

fn check(python: &Python, batches: &[Batch]) -> Ran {
    let mut ran = Ran {
        run: ToolRun::Clean,
        errors: Vec::new(),
        log: String::new(),
    };
    for batch in batches {
        if let Err(why) = read(python, batch, &mut ran) {
            return Ran {
                run: ToolRun::Unavailable,
                errors: Vec::new(),
                log: why,
            };
        }
    }
    if !ran.errors.is_empty() {
        ran.run = ToolRun::Findings;
    }
    ran.errors
        .sort_by_cached_key(|found| (found.finding.file.clone(), found.at, found.shown.clone()));
    ran.log = ran
        .errors
        .iter()
        .map(|error| error.shown.as_str())
        .collect();
    ran
}

fn read(python: &Python, batch: &Batch, ran: &mut Ran) -> Result<(), String> {
    let interpreter = python.python()?;
    let mut sources = Sources::new(batch.root);
    let mut seen = HashSet::new();
    let groups = groups(batch);
    let folders = groups.first().into_iter().flatten().copied();
    let folders = import_folders(batch.root, folders);
    for (at, group) in groups.iter().enumerate() {
        let mut command = python.command(Tool::Mypy, batch.root)?;
        options(&mut command, python, interpreter, batch.root);
        if at > 0 {
            // The files of the first group are imported from here, as they are in that one.
            command.env("MYPYPATH", folders.join(":"));
        }
        let out = command
            .args(group.iter().map(|place| named(place)))
            .output()
            .map_err(|why| format!("mypy did not start: {why}"))?;
        for one in printed(&out)? {
            let line = usize::try_from(one.line).unwrap_or_default();
            let column = usize::try_from(one.column + 1).unwrap_or(1).max(1);
            let check = one.code.unwrap_or_else(|| "an error with no code".into());
            if !seen.insert((
                one.file.clone(),
                line,
                column,
                check.clone(),
                one.message.clone(),
            )) {
                continue;
            }
            let file = batch.in_change(&one.file);
            let whole = sources.line(&one.file, line);
            let code = whole.trim().to_string();
            let hint = one
                .hint
                .map(|hint| format!("\n    {}", hint.replace('\n', "\n    ")));
            ran.errors.push(Found {
                shown: format!(
                    "{file}:{line}:{column}: {check}: {}\n    {code}{}\n",
                    one.message,
                    hint.unwrap_or_default()
                ),
                finding: Finding {
                    check,
                    file,
                    line: code,
                },
                is_named: true,
                at: line,
                column: Some(column),
                words: one.message,
                code: marked(&whole, line, column),
            });
        }
    }
    Ok(())
}

fn options(command: &mut Command, python: &Python, interpreter: &Path, root: &Path) {
    command
        .arg("--python-executable")
        .arg(interpreter)
        .args([
            "--output=json",
            "--no-error-summary",
            "--cache-dir=/dev/null",
        ])
        // Two scripts with no ending would both be the module `__main__`.
        .arg("--scripts-are-modules")
        // dod installs nothing, whatever the settings ask.
        .args(["--no-install-types", "--interactive"]);
    if !speaks_to_mypy(root) {
        command
            .arg("--config-file")
            .arg(python.empty().join("mypy.ini"));
    }
}

/// The errors, or `Err` with what mypy said when it did not judge the files.
fn printed(out: &Output) -> Result<Vec<Printed>, String> {
    let lines = String::from_utf8_lossy(&out.stdout);
    let read = |line: &str| serde_json::from_str::<Printed>(line).ok();
    let errors: Vec<Printed> = lines
        .lines()
        .filter_map(read)
        .filter(|one| one.severity == "error")
        .collect();
    let did_work = match out.status.code() {
        Some(0) => true,
        Some(1) => !errors.is_empty(),
        // It stops at a file that it cannot parse, and says so as it says of any other error.
        Some(2) => {
            !errors.is_empty() && errors.iter().all(|one| one.code.as_deref() == Some(SYNTAX))
        }
        _ => false,
    };
    did_work.then_some(errors).ok_or_else(|| {
        let mut said = String::new();
        for line in text(out).lines() {
            match read(line) {
                Some(one) => {
                    let hint = one.hint.unwrap_or_default();
                    said.push_str(&format!("{}: {}\n{hint}\n", one.file, one.message));
                }
                None => said.push_str(&format!("{line}\n")),
            }
        }
        said
    })
}

/// The files in as few groups as hold no two of one module, which mypy would refuse. The stub of a
/// module comes before the module, as mypy itself takes it for whoever imports that.
fn groups<'b>(batch: &'b Batch) -> Vec<Vec<&'b String>> {
    let mut files: Vec<&String> = batch.files.keys().collect();
    files.sort_by_key(|file| !file.to_ascii_lowercase().ends_with(".pyi"));
    let mut groups: Vec<(BTreeSet<String>, Vec<&String>)> = Vec::new();
    for file in files {
        let (_, module) = module(batch.root, file);
        let free = groups.iter_mut().find(|(held, _)| !held.contains(&module));
        match free {
            Some((held, group)) => {
                held.insert(module);
                group.push(file);
            }
            None => groups.push(([module].into(), vec![file])),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}
