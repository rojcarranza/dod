//! The lint rule on Java files: PMD on the change and on main, and on the change once more under
//! main's rule sets where they differ. dod names each file to it, so no setting takes one out.

use std::collections::BTreeMap;

use dod_core::{Finding, Language, Pin};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule};
use crate::java::{self, Java, Program, output};
use crate::java_settings::{JavaSettings, Tool};
use crate::lint::{self, Beside, Found, Linted, Words, marked};
use crate::pins;
use crate::report::Listed;
use crate::ruff::Sources;
use crate::sides::put;
use crate::toolchain::text;
use crate::under_main::{Batch, Settles, named};

pub const RULE: Rule<Java> = Rule {
    name: lint::RULE,
    language: Language::Java,
    tool: "pmd",
    pinned: &pins::PMD,
    version: |java| java::version(java, Program::Pmd),
    looser: |java| java.tools.settled().change.looser_rules(),
    judge,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    files: Vec<Judged>,
    processing_errors: Vec<Failed>,
    /// A rule whose settings PMD cannot take, and that it then leaves out.
    configuration_errors: Vec<Misset>,
}

#[derive(Deserialize)]
struct Judged {
    filename: String,
    violations: Vec<Violation>,
}

#[derive(Deserialize)]
struct Violation {
    beginline: usize,
    begincolumn: usize,
    description: String,
    rule: String,
}

#[derive(Deserialize)]
struct Failed {
    filename: String,
    message: String,
}

#[derive(Deserialize)]
struct Misset {
    rule: String,
    message: String,
}

fn judge(java: &Code<Java>, pin: Pin) -> Outcome {
    if let Some(stop) = java::other_jdk(java, lint::RULE) {
        return stop;
    }
    let main = match &java.sides.main {
        Ok(main) => main,
        Err(why) => return java.no_main(pin, why),
    };
    let settled = java.tools.settled();
    let of_main = settled.of_main().unwrap_or(&settled.change);
    let mut on_main = check(java, of_main, &[java.on_main(main)]);
    lint::rename(&mut on_main.found, &main.renames);
    let mains = java.under_main(Tool::Pmd);

    let words = Words {
        tool: "PMD",
        passed: format!("Java files read by PMD: {}", java.files.len()),
        unread: "a file is missing or does not parse, or PMD cannot take one of its rule sets",
        main_unread: Listed {
            saw:
                "PMD cannot read every Java file of main, so a finding main has there reads as new"
                    .into(),
            write: "mend that file on main in a change of its own, if such a finding refuses this \
                    one"
            .into(),
        },
    };
    let beside = Beside {
        files: java.files.clone(),
        own: check(java, &settled.change, &[java.own()]),
        mains: (!mains.is_empty()).then(|| check(java, of_main, &mains)),
        main: on_main,
    };
    lint::judge(java, pin, beside, words)
}

/// `settings` are those that the copies hold.
fn check(java: &Code<Java>, settings: &JavaSettings, batches: &[Batch]) -> Linted {
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    for batch in batches {
        // Two modules may take two rule sets, and a start of PMD takes one for all of its files.
        let mut by_sets: BTreeMap<Vec<String>, Vec<&String>> = BTreeMap::new();
        for place in batch.files.keys() {
            match settings.rule_sets(place) {
                Ok(sets) => by_sets.entry(sets).or_default().push(place),
                Err(why) => {
                    linted.is_complete = false;
                    if !linted.log.contains(&why) {
                        linted.log.push_str(&format!("{why}\n"));
                    }
                }
            }
        }
        for (sets, files) in by_sets {
            if let Err(why) = read(java, batch, &sets, &files, &mut linted) {
                linted.is_complete = false;
                linted.log.push_str(&why);
            }
        }
    }
    linted
        .found
        .sort_by_cached_key(|found| (found.finding.file.clone(), found.at, found.shown.clone()));
    linted
}

fn read(
    java: &Code<Java>,
    batch: &Batch,
    sets: &[String],
    files: &[&String],
    linted: &mut Linted,
) -> Result<(), String> {
    const LIST: &str = "pmd-files";
    let list: String = files
        .iter()
        .map(|file| format!("{}\n", named(file)))
        .collect();
    put(java.sides.above(), LIST, list)?;
    // A set of the project's own is named from the root, and one of PMD's from its class path.
    let set = |set: &String| match batch.root.join(set).is_file() {
        true => named(set),
        false => set.clone(),
    };
    let sets: Vec<String> = sets.iter().map(set).collect();
    let mut command = java.tools.command(Program::Pmd, batch.root)?;
    command
        .args(["check", "--no-cache", "--no-progress", "--format", "json"])
        .args(["--rulesets", &sets.join(",")])
        .arg("--file-list")
        .arg(java.sides.above().join(LIST));
    let out = output(command)?;
    // 4 stands for findings and 5 for a file that it could not read, and with both comes the report.
    let report: Option<Report> = matches!(out.status.code(), Some(0 | 4 | 5))
        .then(|| serde_json::from_slice(&out.stdout).ok())
        .flatten();
    let report = report.ok_or_else(|| text(&out))?;
    // It goes on past a name in a rule set that no rule has.
    let said = String::from_utf8_lossy(&out.stderr);
    for line in said.lines().filter(|line| is_of_rules(line)) {
        linted.is_complete = false;
        linted.log.push_str(&format!("{line}\n"));
    }
    let errors = report.processing_errors.iter().map(|error| {
        let file = batch.in_change(&error.filename);
        format!("{file}: {}\n", error.message.trim_end())
    });
    let missets = report.configuration_errors.iter();
    let missets = missets.map(|error| format!("{}: {}\n", error.rule, error.message));
    for line in errors.chain(missets) {
        linted.is_complete = false;
        linted.log.push_str(&line);
    }
    let mut sources = Sources::new(batch.root);
    for file in report.files {
        for one in file.violations {
            linted
                .found
                .push(found(batch, &file.filename, one, &mut sources));
        }
    }
    Ok(())
}

/// PMD warns of these and ends as it does without them.
fn is_of_rules(line: &str) -> bool {
    line.starts_with("[ERROR]") || (line.starts_with("[WARN]") && line.contains("No rules found"))
}

fn found(batch: &Batch, file: &str, one: Violation, sources: &mut Sources) -> Found {
    let (at, column) = (one.beginline, one.begincolumn);
    let whole = sources.line(file, at);
    let line = whole.trim().to_string();
    let file = batch.in_change(file);
    let words = one
        .description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    Found {
        shown: format!("{file}:{at}:{column}: {}: {words}\n    {line}\n", one.rule),
        finding: Finding {
            check: one.rule,
            file,
            line,
        },
        is_named: true,
        at,
        column: Some(column),
        words,
        code: marked(&whole, at, column),
    }
}
