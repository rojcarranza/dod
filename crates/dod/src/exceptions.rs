//! The exceptions rule: every place where a check is silenced, by the mark above it, and what else
//! a change takes away from the checks.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use dod_core::{Site, Status, exceptions_status};

use crate::check::Outcome;
use crate::contents::{Contents, Main, Reader};
use crate::files::Project;
use crate::marked::{Marked, refused};
use crate::marks::Function;
use crate::report::{Check, Listed, timed};
use crate::sides::Sides;
use crate::sources::Sources;
use crate::test_facts::{is_of_tests, named, paired};
use crate::{honest_tests, languages, prop, release, tested, tests_run, tlc};

pub const RULE: &str = "exceptions";

pub struct Gathered<'a> {
    pub project: &'a Project,
    pub contents: &'a Contents,
    pub sources: &'a Sources<'a>,
    /// The day of main's commit, or why main could not be found.
    pub main_day: &'a Result<u64, String>,
    /// Where the project is, which says what names an issue.
    pub site: Site,
    /// `None` when no code file that dod judges is tracked.
    pub sides: Option<&'a Sides>,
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
        let marked = Marked::judge(gathered.site, files, &sources.main, day, |source| {
            &source.silenced
        });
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
    let of_tests = gathered.sides.map_or(0, |sides| {
        sides.change.unfollowed.len() + sides.change.unchecked.len()
    });
    if of_tests > 0 {
        rules.push(tests_run::RULE);
    }
    rules.dedup();
    entry("looser settings", count + of_tests, &rules);

    let checks = gathered.checks.iter();
    let stated = checks.filter(|check| check.status == Status::Stated);
    entry(
        "claims that nothing proves",
        stated.count(),
        &[release::RULE],
    );
    listed
}

/// The tests that main has and the change lacks.
fn deleted(gathered: &Gathered, main: &Main) -> Result<Vec<String>, String> {
    let sources = gathered.sources;
    let now = sources.change.values();
    let now: Vec<&Function> = now.flat_map(|read| &read.source.functions).collect();
    let gone = paired(sources)
        .into_iter()
        .filter(|(.., now)| now.is_none());
    let mut deleted: Vec<String> = gone
        .map(|(read, test, _)| {
            let same = now.iter().filter(|one| one.path == test.path);
            let mut left_out_by = same.filter_map(|one| one.left_out_by.as_ref());
            let by = left_out_by
                .next()
                .map(|name| format!(", which `{name}!` may leave out"));
            format!("{}{}", named(&read.name, test), by.unwrap_or_default())
        })
        .collect();

    let change = gathered.contents.change.iter();
    let change: HashSet<&str> = change.map(|file| file.name.as_str()).collect();
    let moved = main.moved.iter().map(|(new, old)| (old, new));
    let moved: HashMap<&String, &String> = moved.collect();
    let scripts = gathered.sides.and_then(Scripts::of);
    let mut reader = Reader::open(gathered.project)?;
    for file in &main.files {
        let new = moved.get(&file.name).copied();
        let is_there = new.is_some() || change.contains(file.name.as_str());
        let ran = scripts.as_ref();
        let ran = ran.filter(|scripts| scripts.of_main.contains(&file.name));
        if let (true, Some(scripts)) = (is_there, ran) {
            deleted.extend(scripts.lost(&file.name, new));
        }
        // Its tests are named one by one.
        let is_read = sources.main.get(&file.name).is_some_and(|read| {
            tested::of(read.language).is_told_by_tests || read.source.tests().next().is_some()
        });
        if is_there || is_read {
            continue;
        }
        let content = reader.read(file)?;
        let is_code =
            languages::is_code(&file.name, &content) || sources.main.contains_key(&file.name);
        let is_test = ran.is_some() || is_code && is_of_tests(&file.name);
        if is_test || tlc::is_config(&file.name, &content) {
            deleted.push(format!("the file {}", file.name));
        }
    }
    Ok(deleted)
}

/// The property and fuzz tests that `dod prop` runs on each side. In a folder it passes over a file
/// that does not start with `#!`, and says nothing of it.
struct Scripts<'a> {
    of_main: Vec<String>,
    of_change: Vec<String>,
    change: &'a Path,
}

impl<'a> Scripts<'a> {
    /// `None` when there is no main to compare with.
    fn of(sides: &'a Sides) -> Option<Self> {
        let main = sides.main.as_ref().ok()?;
        let change = &sides.change.tree;
        Some(Self {
            of_main: tests_run::scripts(&main.side.tree),
            of_change: tests_run::scripts(change),
            change: &change.root,
        })
    }

    /// Names a script of main that is still there and that no command runs any more, with why.
    /// `new` is the name it moved to.
    fn lost(&self, name: &String, new: Option<&String>) -> Option<String> {
        if self.of_change.contains(new.unwrap_or(name)) {
            return None;
        }
        let why = match new {
            Some(new) => format!(", since it moved to {new}"),
            None if prop::is_script(&self.change.join(name)) => String::new(),
            None => ", since its first line does not start with `#!`".into(),
        };
        Some(format!("{name}, which `dod prop` no longer runs{why}"))
    }
}
