//! Judges a change by the tests that the acceptance lines of its issues name.
//! `proofs/Rules/Acceptance.lean` holds a copy of every function: change both together.

use crate::{Layer, Site, Status, Test, is_sound, rule_status};

/// A test that dod ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RanTest {
    pub layer: Layer,
    /// As its runner reports it: where it stands, a space, and its own name. A script of `dod prop`
    /// and a config of TLC have their path alone.
    pub name: String,
    pub test: Test,
}

/// Whether an acceptance line's words name a test. They give its whole name, or leave out where it
/// stands: `adds` names `sample tests::adds`. A part of a word names nothing, so `adds` is not
/// `tests::adds_two`.
pub fn is_named(test: &str, name: &str) -> bool {
    let (separator, own) = match test.split_once(' ') {
        Some((_, own)) => ("::", own),
        None => ("/", test),
    };
    let before = own
        .strip_suffix(name)
        .and_then(|rest| rest.strip_suffix(separator));
    // bats names a test by a sentence, in which `::` ends no module.
    test == name || own == name || before.is_some_and(|before| !before.contains(' '))
}

/// What became of the test that an acceptance line names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Passed,
    Failed,
    /// No test that ran has the name.
    Missing,
}

/// Every test that has the name counts, so that a second one hides no failure of the first.
pub fn named(name: &str, ran: &[RanTest]) -> Named {
    let has_name = |test: &&RanTest| is_named(&test.name, name);
    let tests: Vec<&RanTest> = ran.iter().filter(has_name).collect();
    if tests.is_empty() {
        Named::Missing
    } else if tests.iter().all(|ran| is_sound(ran.layer, ran.test)) {
        Named::Passed
    } else {
        Named::Failed
    }
}

/// The acceptance lines of an issue, each by the test it names, where it names one.
pub type Lines = Vec<Option<String>>;

/// `is_whole` says whether every layer that dod runs did. A test that is missing while one of them
/// waits may stand in that one.
pub fn line_status(line: Option<&str>, ran: &[RanTest], is_whole: bool) -> Status {
    match line.map(|name| named(name, ran)) {
        Some(Named::Passed) => Status::Pass,
        Some(Named::Missing) if !is_whole => Status::NotRun,
        Some(Named::Missing | Named::Failed) | None => Status::Fail,
    }
}

/// `None` is an issue whose text could not be read.
pub fn issue_status(lines: Option<&Lines>, ran: &[RanTest], is_whole: bool) -> Status {
    match lines {
        None => Status::NotRun,
        Some(lines) if lines.is_empty() => Status::Fail,
        Some(lines) => {
            let status = |line: &Option<String>| line_status(line.as_deref(), ran, is_whole);
            rule_status(&lines.iter().map(status).collect::<Vec<_>>())
        }
    }
}

/// What was asked for always applies, and dod reads the issues of a project on GitHub alone.
pub fn asked_status(
    site: Site,
    issues: Option<&[Option<Lines>]>,
    ran: &[RanTest],
    is_whole: bool,
) -> Status {
    match site {
        Site::GitHub => issues_status(issues, ran, is_whole),
        Site::Elsewhere => Status::NotRun,
    }
}

/// `issues` holds every issue that the change names, so that an easy one beside a hard one helps
/// nobody. It is `None` when nobody knows which the change names.
fn issues_status(issues: Option<&[Option<Lines>]>, ran: &[RanTest], is_whole: bool) -> Status {
    match issues {
        None => Status::NotRun,
        Some([]) => Status::Fail,
        Some(issues) => {
            let status = |lines: &Option<Lines>| issue_status(lines.as_ref(), ran, is_whole);
            rule_status(&issues.iter().map(status).collect::<Vec<_>>())
        }
    }
}
