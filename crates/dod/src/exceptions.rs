//! The exceptions rule: every place where a check is silenced, by the mark above it, and what else
//! a change takes away from the checks.

use std::collections::HashSet;

use dod_core::{Language, Status, exceptions_status};

use crate::check::Outcome;
use crate::contents::{Contents, Main, Reader};
use crate::files::Project;
use crate::marked::{Marked, refused};
use crate::report::{Check, Listed, timed};
use crate::sources::Sources;
use crate::test_facts::{is_of_tests, named};
use crate::{honest_tests, languages, release, tlc};

pub const RULE: &str = "exceptions";

pub struct Gathered<'a> {
    pub project: &'a Project,
    pub contents: &'a Contents,
    pub sources: &'a Sources<'a>,
    /// The day of main's commit, or why main could not be found.
    pub main_day: &'a Result<u64, String>,
    /// The settings of the test runs that dod does not follow.
    pub unfollowed: usize,
    /// The checks before this one, which name the settings and claims themselves.
    pub checks: &'a [Check],
}

pub fn check(gathered: &Gathered) -> Result<Check, String> {
    let (outcome, ran) = timed(|| judge(gathered));
    let files = gathered.sources.change.keys().cloned().collect();
    let version = Some(env!("CARGO_PKG_VERSION").into());
    Ok(outcome?.check(RULE, ("dod", version), files, Some(ran)))
}

fn judge(gathered: &Gathered) -> Result<Outcome, String> {
    let sources = gathered.sources;
    let (main, day) = match (&gathered.contents.main, gathered.main_day) {
        (Ok(main), Ok(day)) => (main, *day),
        (Err(why), _) | (_, Err(why)) => {
            return Ok(Outcome::no_main(exceptions_status(None), why));
        }
    };
    let mut outcome = if let Some(unknown) = sources.unknown(RULE, exceptions_status(None)) {
        unknown
    } else {
        let files = &sources.change;
        let marked = Marked::judge(files, &sources.main, day, |source| &source.silenced);
        let states = marked.states();
        let status = exceptions_status(Some(&states));
        let mut outcome = if status == Status::Fail {
            refused(
                status,
                &[("silenced checks that do not hold", marked.faults())],
                files,
                "a silenced check hides a finding, so each new one names the issue that ends it \
                 and an end date",
            )
        } else {
            Outcome {
                counts: Some((files.len(), 0)),
                ..Outcome::new(status, format!("silenced checks: {}", states.len()))
            }
        };
        outcome.listed.extend(marked.listed());
        outcome
    };
    let deleted = deleted(gathered, main)?;
    outcome
        .listed
        .extend(deleted.into_iter().map(|test| Listed {
            saw: format!("deleted test: {test}"),
            write: "see that the change says why nothing needs it".into(),
        }));
    let main_unread = sources.main_unread();
    if !main_unread.is_empty() {
        outcome.listed.push(Listed {
            saw: format!(
                "files of main that dod cannot read, so what they silence reads as new: {}",
                main_unread.join(", ")
            ),
            write: "mend them on main in a change of their own, if that refuses this one".into(),
        });
    }
    outcome.listed.extend(named_elsewhere(gathered));
    Ok(outcome)
}

/// The exceptions that another rule names one by one.
fn named_elsewhere(gathered: &Gathered) -> Vec<Listed> {
    let mut listed = Vec::new();
    let mut entry = |what: &str, count: usize, rules: &[&str]| {
        if count > 0 {
            listed.push(Listed {
                saw: format!("{what}: {count}, named under {}", rules.join(", ")),
                write: "read each one there".into(),
            });
        }
    };
    let files = gathered.sources.change.values();
    let skips = files.map(|read| read.source.skips.len()).sum();
    entry("skips", skips, &[honest_tests::RULE]);

    let looser = || gathered.checks.iter().filter(|check| check.looser > 0);
    let count: usize = looser().map(|check| check.looser).sum();
    let mut rules: Vec<&str> = looser().map(|check| check.rule).collect();
    if gathered.unfollowed > 0 {
        rules.push(crate::tests_run::RULE);
    }
    rules.dedup();
    entry("looser settings", count + gathered.unfollowed, &rules);

    let checks = gathered.checks.iter();
    let stated = checks.filter(|check| check.status == Status::Stated);
    entry(
        "claims that nothing proves",
        stated.count(),
        &[release::RULE],
    );
    listed
}

/// The tests that main has and the change lacks. One of the same name that is new in another file
/// is the same test, moved.
fn deleted(gathered: &Gathered, main: &Main) -> Result<Vec<String>, String> {
    let sources = gathered.sources;
    let mut new = Vec::new();
    for (file, read) in &sources.change {
        let old = sources.main.get(file);
        let is_old = |path: &Vec<String>| {
            old.is_some_and(|old| old.source.tests().any(|test| test.path == *path))
        };
        let tests = read.source.tests();
        new.extend(
            tests
                .filter(|test| !is_old(&test.path))
                .map(|test| test.name()),
        );
    }
    let mut deleted = Vec::new();
    for (file, read) in &sources.main {
        let own = sources.change.get(file);
        for test in read.source.tests() {
            if own.is_some_and(|own| own.source.tests().any(|one| one.path == test.path)) {
                continue;
            }
            match new.iter().position(|name| *name == test.name()) {
                Some(moved) => {
                    new.remove(moved);
                }
                None => deleted.push(named(&read.name, test)),
            }
        }
    }

    let change = gathered.contents.change.iter();
    let change: HashSet<&str> = change.map(|file| file.name.as_str()).collect();
    let moved: HashSet<&String> = main.moved.values().collect();
    let mut reader = Reader::open(gathered.project)?;
    for file in &main.files {
        let is_there = change.contains(file.name.as_str()) || moved.contains(&file.name);
        // Its tests are named one by one.
        let is_read = sources.main.get(&file.name).is_some_and(|read| {
            read.language == Language::Rust || read.source.tests().next().is_some()
        });
        if is_there || is_read {
            continue;
        }
        let content = reader.read(file)?;
        let is_code = languages::is_code(&file.name, &content);
        if is_code && is_of_tests(&file.name) || tlc::is_config(&file.name, &content) {
            deleted.push(format!("the file {}", file.name));
        }
    }
    Ok(deleted)
}
