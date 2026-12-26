//! The honest tests rule: what keeps a test from running or runs it again, and what a test that
//! runs does not show.

use dod_core::{ExceptionState, Status, honest_tests_status};

use crate::check::Outcome;
use crate::marked::{Fault, Marked, refused};
use crate::marks::{Place, Source};
use crate::report::{Check, Listed, timed};
use crate::sides::Sides;
use crate::sources::{Files, Sources};
use crate::test_facts;

pub const RULE: &str = "honest tests";

pub struct Project<'a> {
    /// Of each tracked file, whether it is code.
    pub code: &'a [bool],
    /// `None` when no Rust or Shell file is tracked.
    pub sides: Option<&'a Sides>,
    pub sources: &'a Sources<'a>,
    /// The day of main's commit, or why main could not be found.
    pub main_day: &'a Result<u64, String>,
    /// The files and folders that the unit layer has bats run.
    pub unit: &'a [String],
}

pub fn check(project: &Project) -> Check {
    let (outcome, ran) = timed(|| judge(project));
    let is_set_aside = outcome.status == Status::DoesNotApply;
    let files = project.sources.change.keys().cloned().collect();
    let version = Some(env!("CARGO_PKG_VERSION").into());
    outcome.check(
        RULE,
        ("dod", version),
        files,
        (!is_set_aside).then_some(ran),
    )
}

fn judge(project: &Project) -> Outcome {
    let status = |markers: Option<usize>, skips: Option<&[ExceptionState]>| {
        honest_tests_status(project.code, markers, skips)
    };
    if !project.code.contains(&true) {
        return Outcome::new(status(None, None), "no code is tracked".into());
    }
    if let Some((fix, log)) = project.sources.unknown(RULE) {
        return Outcome::refused(status(None, None), fix, log);
    }
    let files = &project.sources.change;
    let focus = faults(files, FOCUS, |source| &source.focus);
    let mut retries = faults(files, RETRIES, |source| &source.retries);
    let settings = project.sides.iter().flat_map(|sides| &sides.change.retries);
    retries.extend(settings.map(|saw| Fault {
        file: String::new(),
        saw: saw.clone(),
        write: RETRIES.into(),
    }));
    let main = &project.sources.main;
    let marked = project.main_day.as_ref();
    let marked = marked.map(|day| Marked::judge(files, main, *day, |source| &source.skips));
    let states = marked.as_ref().ok().map(Marked::states);
    let status = status(Some(focus.len() + retries.len()), states.as_deref());

    let skips = marked.as_ref().map(Marked::faults).unwrap_or_default();
    let mut outcome = match (status, &marked) {
        (Status::NotRun, Err(why)) => Outcome::no_main(status, why),
        (Status::Fail, _) => refused(
            status,
            &[
                ("focus markers", focus),
                ("retry settings", retries),
                ("skips that do not hold", skips),
            ],
            files,
            "a test that is left out or run until it passes hides a failure, so a skip needs a \
             condition, a reason, an issue and an end date",
        ),
        _ => {
            let tests: usize = files.values().map(|read| read.source.tests().count()).sum();
            let skips = states.unwrap_or_default().len();
            Outcome {
                counts: Some((files.len(), 0)),
                ..Outcome::new(status, format!("tests read: {tests}, skips: {skips}"))
            }
        }
    };
    outcome
        .listed
        .extend(marked.iter().flat_map(Marked::listed));
    outcome.listed.extend(facts(project));
    outcome
}

const FOCUS: &str = "take each focus marker out, so that every test runs";
const RETRIES: &str = "take each retry setting out, and mend the test that fails at times";

fn faults(files: &Files, write: &str, pick: fn(&Source) -> &[Place]) -> Vec<Fault> {
    let places = files
        .iter()
        .flat_map(|(file, read)| pick(&read.source).iter().map(move |place| (file, place)));
    places
        .map(|(file, place)| Fault {
            file: file.clone(),
            saw: format!("{file}:{} `{}`", place.at, place.what),
            write: write.into(),
        })
        .collect()
}

/// What the tests that run do not show.
fn facts(project: &Project) -> Vec<Listed> {
    let files = &project.sources.change;
    let entry = |what: &str, places: Vec<String>, write: &str| {
        (!places.is_empty()).then(|| Listed {
            saw: format!("{what}: {}", places.join(", ")),
            write: write.into(),
        })
    };
    [
        entry(
            "tests that check nothing",
            test_facts::check_nothing(files),
            "have each compare what the code did with what it should do, or take it out",
        ),
        entry(
            "fixed sleeps in tests",
            test_facts::sleeps(files),
            "wait for what the test needs, and not for a time",
        ),
        entry(
            "unit tests that start a program",
            test_facts::starting(files, project.unit),
            "test the code without it, or move them to the integration layer",
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}
