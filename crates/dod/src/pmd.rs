//! The lint rule on Java files: PMD on the change and on main, and on the change once more under
//! main's rule sets where they differ. dod names each file to it, so no setting takes one out.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use dod_core::{Finding, Language, Pin};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule};
use crate::java::{self, Java, Program, output};
use crate::java_settings::Tool;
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
    let there = java.on_main(main);
    let (mut on_main, unruled) = check(java, &|place| of_main.rule_sets(place), &[there]);
    // Where main's rules cannot be taken, the change's own judge both sides, or no change could mend
    // main's.
    let mut left = java.on_main(main);
    left.files.retain(|place, _| unruled.contains(place));
    let change = &java.sides.change.tree.root;
    let in_change = |place: &str| {
        main.renames
            .get(place)
            .map_or(place, String::as_str)
            .to_string()
    };
    let own_sets = |place: &str| {
        let sets = settled.change.rule_sets(&in_change(place))?.into_iter();
        let sets = sets.map(|set| match change.join(&set) {
            own if own.is_file() => own.to_string_lossy().into_owned(),
            _ => set,
        });
        Ok(sets.collect())
    };
    let (by_own, _) = check(java, &own_sets, &[left]);
    on_main.found.extend(by_own.found);
    on_main.is_complete &= by_own.is_complete;
    lint::rename(&mut on_main.found, &main.renames);
    let mut unruled: BTreeSet<String> = unruled.iter().map(|place| in_change(place)).collect();
    let mains = java.under_main(Tool::Pmd);
    let mains = (!mains.is_empty())
        .then(|| check(java, &|place| of_main.rule_sets(place), &mains))
        .map(|(linted, files)| {
            unruled.extend(files);
            linted
        });
    let (mut own, unread) = check(
        java,
        &|place| settled.change.rule_sets(place),
        &[java.own()],
    );
    own.is_complete &= unread.is_empty();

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
        own,
        mains,
        main: on_main,
    };
    let mut outcome = lint::judge(java, pin, beside, words);
    if unread.is_empty() && !unruled.is_empty() {
        let files: Vec<&str> = unruled.iter().map(String::as_str).collect();
        outcome.listed.push(Listed {
            saw: format!(
                "PMD cannot take the rules that main has for {}, so those of the change count alone \
                 there",
                files.join(", ")
            ),
            write: "look at the rules that this change gives PMD, since main's did not count"
                .into(),
        });
    }
    outcome
}

type RuleSets<'a> = &'a dyn Fn(&str) -> Result<Vec<String>, String>;

/// Beside what PMD found, the files whose rule sets it cannot take, which no finding is of. The log
/// says why.
fn check(java: &Code<Java>, rule_sets: RuleSets, batches: &[Batch]) -> (Linted, BTreeSet<String>) {
    let mut unruled = BTreeSet::new();
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    for batch in batches {
        // Two modules may take two rule sets, and a start of PMD takes one for all of its files.
        let mut by_sets: BTreeMap<Vec<String>, Vec<&String>> = BTreeMap::new();
        for place in batch.files.keys() {
            match rule_sets(place) {
                Ok(sets) => by_sets.entry(sets).or_default().push(place),
                Err(why) => {
                    unruled.insert(batch.in_change(place));
                    if !linted.log.contains(&why) {
                        linted.log.push_str(&format!("{why}\n"));
                    }
                }
            }
        }
        for (sets, files) in by_sets {
            match read(java, batch, &sets, &files, &mut linted) {
                Ok(true) => {}
                Ok(false) => unruled.extend(files.iter().map(|place| batch.in_change(place))),
                Err(why) => {
                    linted.is_complete = false;
                    linted.log.push_str(&why);
                }
            }
        }
    }
    linted
        .found
        .sort_by_cached_key(|found| (found.finding.file.clone(), found.at, found.shown.clone()));
    (linted, unruled)
}

/// Whether PMD could take the rule sets. Where it could not, it goes on with what it has of them.
fn read(
    java: &Code<Java>,
    batch: &Batch,
    sets: &[String],
    files: &[&String],
    linted: &mut Linted,
) -> Result<bool, String> {
    const LIST: &str = "pmd-files";
    let list: String = files
        .iter()
        .map(|file| format!("{}\n", named(file)))
        .collect();
    put(java.sides.above(), LIST, list)?;
    // A set of the project's own is named from the root, one of another copy whole, and one of PMD's from
    // its class path.
    let is_own = |set: &str| Path::new(set).is_relative() && batch.root.join(set).is_file();
    let set = |set: &String| match is_own(set) {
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
    let said = String::from_utf8_lossy(&out.stderr);
    let report = match report {
        Some(report) => report,
        None if said.contains("Cannot load ruleset") => {
            linted.log.push_str(&text(&out));
            return Ok(false);
        }
        None => return Err(text(&out)),
    };
    // It goes on past a name in a rule set that no rule has.
    let unknown = said.lines().filter(|line| is_of_rules(line));
    let unknown = unknown.map(|line| format!("{line}\n"));
    let missets = report.configuration_errors.iter();
    let missets = missets.map(|error| format!("{}: {}\n", error.rule, error.message));
    let of_rules: String = unknown.chain(missets).collect();
    if !of_rules.is_empty() {
        linted.log.push_str(&of_rules);
        return Ok(false);
    }
    let errors = report.processing_errors.iter().map(|error| {
        let file = batch.in_change(&error.filename);
        format!("{file}: {}\n", error.message.trim_end())
    });
    for line in errors {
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
    Ok(true)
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
