//! The lint rule on Java files: PMD on the change and on main, and on the change once more under
//! main's rule sets where they differ. dod names each file to it, so no setting takes one out.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use dod_core::{Finding, Language, Pin};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule};
use crate::java::{self, Java, Program, output};
use crate::java_settings::Tool;
use crate::lint::{self, Beside, Found, Linted, Words, marked};
use crate::pins;
use crate::report::Listed;
use crate::ruff::Sources;
use crate::sides::{Main, Tree, put};
use crate::toolchain::text;
use crate::under_main::{Batch, Settles, named, ran, replace};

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
    let mains_sets = |place: &str| of_main.rule_sets(place);
    let (mut on_main, untaken) = check(java, &mains_sets, &[java.on_main(main)]);
    if judge_by_own(java, main, &mut on_main, &untaken).is_err() {
        on_main.is_complete = false;
    }
    lint::rename(&mut on_main.found, &main.renames);

    let mains = java.under_main(Tool::Pmd);
    let mut pins_another = false;
    let (mut without, mut in_part) = (BTreeSet::new(), BTreeSet::new());
    let run = |mains: &[Batch]| {
        let (mut linted, untaken_here) = check(java, &mains_sets, mains);
        for one in untaken_here {
            // Only what is wrong on main itself may be set aside. Else a change could pin a PMD that
            // lacks a rule of main's, and its own rules would judge it alone.
            pins_another = pins_another || is_other_pin(java, main);
            let is_mains = one.sets.as_ref().is_none_or(|sets| {
                let as_here = |on_main: &Untaken| {
                    (&on_main.sets, on_main.is_in_part) == (&one.sets, one.is_in_part)
                };
                untaken.iter().any(as_here)
                    || is_in_part_on_main(java, main, sets) == Some(one.is_in_part)
            });
            linted.is_complete &= is_mains && !pins_another;
            match one.is_in_part {
                true => in_part.extend(one.files.into_values()),
                false => without.extend(one.files.into_values()),
            }
        }
        linted
    };
    let mains = ran(mains, run, Linted::unread);
    let own_sets = |place: &str| settled.change.rule_sets(place);
    let (mut own, unread) = check(java, &own_sets, &[java.own()]);
    own.is_complete &= unread.is_empty();
    let is_own_read = own.is_complete;
    let is_mains_read = mains.as_ref().is_none_or(|mains| mains.is_complete);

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
    if !is_own_read {
        return outcome;
    }
    if !is_mains_read {
        if let Some(fix) = outcome.fix.as_mut().filter(|_| pins_another) {
            fix.cause = "main pins another PMD, and the one here cannot take main's rules".into();
            fix.write = "change the rule set first, and pin another PMD in the next change".into();
        }
        return outcome;
    }
    let listed = |files: &BTreeSet<String>, saw: [&str; 2]| {
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        (!files.is_empty()).then(|| Listed {
            saw: format!("{}{}{}", saw[0], files.join(", "), saw[1]),
            write: "look at the rules that this change gives PMD, since not all of main's counted"
                .into(),
        })
    };
    outcome.listed.extend(listed(
        &without,
        [
            "PMD cannot take the rules that main has for ",
            ", so those of the change count alone there",
        ],
    ));
    outcome.listed.extend(listed(
        &in_part,
        [
            "PMD leaves a rule out that main sets up wrongly for ",
            ", so only main's other rules count there",
        ],
    ));
    outcome
}

/// Where main's rules cannot be taken, the change's own judge main's code too, or no change could mend
/// main's. They stand there with every file they name.
fn judge_by_own(
    java: &Code<Java>,
    main: &Main,
    on_main: &mut Linted,
    untaken: &[Untaken],
) -> Result<(), String> {
    let settled = java.tools.settled();
    let Some(of_main) = settled.of_main().filter(|_| !untaken.is_empty()) else {
        return Ok(());
    };
    let root = java
        .sides
        .scratch(&main.side.tree.root, "java-main-by-own")?;
    let copy = Tree {
        root,
        tracked: main.side.tree.tracked.clone(),
        as_shell: HashSet::new(),
    };
    let change = (&java.sides.change.tree, &settled.change);
    let copy = replace(copy, of_main, change, &[])?;
    let mut left = java.on_main(main);
    left.root = copy.root_for(Tool::Pmd)?;
    left.files
        .retain(|place, _| untaken.iter().any(|one| one.files.contains_key(place)));
    let own_sets = |place: &str| {
        let place = main.renames.get(place).map_or(place, String::as_str);
        settled.change.rule_sets(place)
    };
    let (by_own, still) = check(java, &own_sets, &[left]);
    // Both may have a rule, and one finding of main's may stand for one of the change's alone.
    for found in by_own.found {
        let is_it = |other: &Found| (&other.shown, other.at) == (&found.shown, found.at);
        if !on_main.found.iter().any(is_it) {
            on_main.found.push(found);
        }
    }
    on_main.is_complete &= by_own.is_complete && still.is_empty();
    Ok(())
}

fn is_other_pin(java: &Code<Java>, main: &Main) -> bool {
    let tree = &main.side.tree;
    let found = java::version(java, Program::Pmd);
    let state = pins::PMD.judge(&tree.root, &tree.files(), found, lint::RULE, "PMD");
    state.pin == Pin::Differs
}

/// Whether PMD takes some of these rule sets on main itself, or `None` where it takes all of them. No Java
/// file of main may be under them, so that PMD was not yet asked there.
fn is_in_part_on_main(java: &Code<Java>, main: &Main, sets: &[String]) -> Option<bool> {
    let mut batch = java.on_main(main);
    batch.files.clear();
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    match read(java, &batch, sets, &[], &mut linted).ok()? {
        Taken::Whole => None,
        Taken::InPart => Some(true),
        Taken::Not => Some(false),
    }
}

type RuleSets<'a> = &'a dyn Fn(&str) -> Result<Vec<String>, String>;

enum Taken {
    Whole,
    /// It left a rule out and went on with the others.
    InPart,
    Not,
}

/// Files for which PMD could not take every rule.
struct Untaken {
    /// `None` where dod cannot tell them from the project's files.
    sets: Option<Vec<String>>,
    is_in_part: bool,
    /// The place in the copy, and then the name in the change.
    files: BTreeMap<String, String>,
}

/// Beside what PMD found, the files that it did not judge by every rule. The log says why.
fn check(java: &Code<Java>, rule_sets: RuleSets, batches: &[Batch]) -> (Linted, Vec<Untaken>) {
    let mut untaken = Vec::new();
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    for batch in batches {
        let named = |files: &[&String]| {
            let files = files.iter().map(|place| (*place).clone());
            files
                .map(|place| (place.clone(), batch.in_change(&place)))
                .collect()
        };
        // Two modules may take two rule sets, and a start of PMD takes one for all of its files.
        let mut by_sets: BTreeMap<Vec<String>, Vec<&String>> = BTreeMap::new();
        for place in batch.files.keys() {
            match rule_sets(place) {
                Ok(sets) => by_sets.entry(sets).or_default().push(place),
                Err(why) => {
                    untaken.push(Untaken {
                        sets: None,
                        is_in_part: false,
                        files: named(&[place]),
                    });
                    if !linted.log.contains(&why) {
                        linted.log.push_str(&format!("{why}\n"));
                    }
                }
            }
        }
        for (sets, files) in by_sets {
            let is_in_part = match read(java, batch, &sets, &files, &mut linted) {
                Ok(Taken::Whole) => continue,
                Ok(Taken::InPart) => true,
                Ok(Taken::Not) => false,
                Err(why) => {
                    linted.is_complete = false;
                    linted.log.push_str(&why);
                    continue;
                }
            };
            untaken.push(Untaken {
                sets: Some(sets),
                is_in_part,
                files: named(&files),
            });
        }
    }
    linted
        .found
        .sort_by_cached_key(|found| (found.finding.file.clone(), found.at, found.shown.clone()));
    (linted, untaken)
}

/// What PMD could take of the rule sets. 7.31.0 ends with no report where it cannot load one of them, and
/// it only warns of a rule that is set up wrongly.
fn read(
    java: &Code<Java>,
    batch: &Batch,
    sets: &[String],
    files: &[&String],
    linted: &mut Linted,
) -> Result<Taken, String> {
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
    let said = String::from_utf8_lossy(&out.stderr);
    let report = match report {
        Some(report) => report,
        None if said.contains("Cannot load ruleset") => {
            linted.log.push_str(&text(&out));
            return Ok(Taken::Not);
        }
        None => return Err(text(&out)),
    };
    // It goes on past a name in a rule set that no rule has.
    let unknown = said.lines().filter(|line| is_of_rules(line));
    let unknown = unknown.map(|line| format!("{line}\n"));
    let missets = report.configuration_errors.iter();
    let missets = missets.map(|error| format!("{}: {}\n", error.rule, error.message));
    let of_rules: String = unknown.chain(missets).collect();
    linted.log.push_str(&of_rules);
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
    Ok(match of_rules.is_empty() {
        true => Taken::Whole,
        false => Taken::InPart,
    })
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
