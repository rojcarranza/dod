//! The types rule on Python files: mypy on every tracked one, with the packages that the project
//! installed, under the change's settings and under main's.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::process::{Command, Output};

use dod_core::{Finding, Language, Pin, Status, ToolRun, stricter};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule, counts};
use crate::lint::{Found, marked};
use crate::python::{Python, import_folder};
use crate::python_settings::{Tool, names_modules_by_path, speaks_to_mypy};
use crate::report::Fix;
use crate::ruff::Sources;
use crate::toolchain::text;
use crate::under_main::{Batch, Settles, named, ran};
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
    /// What mypy said of the settings that it passed over.
    unknown: String,
}

impl Ran {
    fn unavailable(why: String) -> Self {
        Self {
            run: ToolRun::Unavailable,
            errors: Vec::new(),
            log: why,
            unknown: String::new(),
        }
    }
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

    let mut own = check(&python.tools, &[python.own()]);
    // Under main's settings it counts for nothing, or no change could mend main's.
    if !own.unknown.is_empty() {
        own = Ran::unavailable(own.unknown);
    }
    let mains = python.under_main(Tool::Mypy);
    let mains = ran(mains, |mains| check(&python.tools, mains), Ran::unavailable);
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
                        which module a file is, or it passed over a setting that it does not know"
                    .into(),
                write: "mend what the log names, then run dod check again".into(),
            };
            Outcome::refused(status, fix, ran.log)
        }
    }
}

/// The files that it reads its settings from.
const SETTINGS: [&str; 4] = ["mypy.ini", ".mypy.ini", "pyproject.toml", "setup.cfg"];

/// The code of an error in a file that does not parse.
const SYNTAX: &str = "syntax";

fn check(python: &Python, batches: &[Batch]) -> Ran {
    let mut ran = Ran {
        run: ToolRun::Clean,
        errors: Vec::new(),
        log: String::new(),
        unknown: String::new(),
    };
    for batch in batches {
        if let Err(why) = read(python, batch, &mut ran) {
            return Ran::unavailable(why);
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
    let path_names_modules = names_modules_by_path(batch.root);
    let mut left = groups(batch);
    let mut done: Vec<Vec<&String>> = Vec::new();
    while let Some(group) = left.pop() {
        let mut command = python.command(Tool::Mypy, batch.root)?;
        options(&mut command, python, interpreter, batch.root);
        let others = done.iter().chain(&left).flatten();
        let folders = path(batch.root, &group, others.copied());
        if !path_names_modules && !(done.is_empty() && left.is_empty()) {
            command.env("MYPYPATH", folders.join(":"));
        }
        let out = command
            .args(group.iter().map(|place| named(place)))
            .output()
            .map_err(|why| format!("mypy did not start: {why}"))?;
        if let Some((kept, moved)) = twice(batch, &out).and_then(|twice| split(&group, &twice)) {
            left.extend([moved, kept]);
            continue;
        }
        ran.unknown = passed_over(&out);
        for one in printed(&out)? {
            // What another group holds is judged there, beside the files that it imports.
            let place = batch.place(&one.file);
            if batch.files.contains_key(&place) && !group.contains(&&place) {
                continue;
            }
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
        done.push(group);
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
        .args(["--no-install-types", "--interactive"])
        // It refuses the project's own number of workers where it has no cache. A release that knows
        // no workers reads past the variable, and would stop at the option.
        .env("MYPY_NUM_WORKERS", "0");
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

/// What mypy said of a setting that it does not know or cannot read. It goes on without the setting,
/// and exits as if the settings had never asked for it.
fn passed_over(out: &Output) -> String {
    let said = String::from_utf8_lossy(&out.stderr);
    let is_of_settings = |line: &&str| {
        SETTINGS.iter().any(|name| {
            let said = line
                .strip_prefix(name)
                .and_then(|line| line.strip_prefix(": "));
            // This it says of a file with settings for some modules alone, and takes those.
            said.is_some_and(|said| !said.starts_with("No [mypy]"))
        })
    };
    let lines = said.lines().filter(is_of_settings);
    lines.map(|line| format!("{line}\n")).collect()
}

/// The files to start mypy on. A module that has a stub beside it is one module twice, so it comes in
/// another group: one for each folder that such files are imported from, since what stands beside them
/// is found by the path alone, which names one folder first. The group of all the rest is last.
fn groups<'b>(batch: &'b Batch) -> Vec<Vec<&'b String>> {
    let has_stub = |file: &&String| {
        let stub = file.strip_suffix(".py").map(|stem| format!("{stem}.pyi"));
        stub.is_some_and(|stub| batch.files.contains_key(&stub))
    };
    let (stubbed, rest): (Vec<_>, Vec<_>) = batch.files.keys().partition(has_stub);
    let mut by_folder: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    for file in stubbed {
        let folder = import_folder(batch.root, file);
        by_folder.entry(folder).or_default().push(file);
    }
    let groups = by_folder.into_values().chain([rest]);
    groups.filter(|group| !group.is_empty()).collect()
}

/// Where the files of a group find what they import: beside themselves first, and then where the files
/// of the other groups stand, which one start of mypy on them all would have on its path too.
fn path<'b>(
    root: &Path,
    own: &[&'b String],
    others: impl Iterator<Item = &'b String>,
) -> Vec<&'b str> {
    // mypy looks in the root last by itself, so it is named only where it comes before others.
    let own = own.iter().map(|file| match import_folder(root, file) {
        "" => ".",
        folder => folder,
    });
    let others = others.map(|file| import_folder(root, file));
    let mut folders = Vec::new();
    for folder in own.chain(others.filter(|folder| !folder.is_empty())) {
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    folders
}

/// Two files that mypy takes for one module, at which it stops.
struct Twice {
    module: String,
    files: [String; 2],
}

fn twice(batch: &Batch, out: &Output) -> Option<Twice> {
    let lines = String::from_utf8_lossy(&out.stdout);
    lines.lines().find_map(|line| {
        let one: Printed = serde_json::from_str(line).ok()?;
        let said = one.message.strip_prefix("Duplicate module named \"")?;
        let (module, other) = said.strip_suffix("\")")?.split_once("\" (also at \"")?;
        Some(Twice {
            module: module.into(),
            files: [batch.place(&one.file), batch.place(other)],
        })
    })
}

impl Twice {
    /// The folder that a file is this module from, by the name that mypy gave it.
    fn folder<'f>(&self, file: &'f str) -> &'f str {
        let is_package = file
            .rsplit('/')
            .next()
            .is_some_and(|name| name.starts_with("__init__.py"));
        let names = self.module.split('.').count() + usize::from(is_package);
        file.rsplitn(names + 1, '/').nth(names).unwrap_or("")
    }
}

/// The group without one of the two files, and what is taken out: all that stands in the folder this
/// file is imported from, since those files import each other from there.
fn split<'b>(group: &[&'b String], twice: &Twice) -> Option<(Vec<&'b String>, Vec<&'b String>)> {
    let [one, other] = &twice.files;
    let depth = |file: &String| match twice.folder(file) {
        "" => 0,
        folder => folder.split('/').count(),
    };
    // From the root all would come along.
    let (out, stays) = match depth(one) >= depth(other) {
        true => (one, other),
        false => (other, one),
    };
    let folder = Path::new(twice.folder(out));
    let parts = |moves: &dyn Fn(&str) -> bool| -> (Vec<&'b String>, Vec<&'b String>) {
        group.iter().copied().partition(|file| !moves(file))
    };
    let whole = |file: &str| Path::new(file).starts_with(folder);
    let (kept, moved) = match whole(stays) {
        true => parts(&|file| file == out),
        false => parts(&whole),
    };
    (!kept.is_empty() && !moved.is_empty()).then_some((kept, moved))
}
