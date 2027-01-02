//! Judges the exceptions of a change: its skips and its silenced checks, each by the mark above it.
//! `proofs/Rules/Exceptions.lean` holds a copy of every function: change both together.

use crate::{Finding, Language, Site, Status};

/// An end date may lie this many days after the day of main's commit, and no more.
pub const MOST_DAYS: u64 = 180;

/// The number of the first of January of 1970, from which Git counts its seconds.
const EPOCH: u64 = 719_163;

const SECONDS: u64 = 86_400;

fn is_leap(year: u64) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

fn month_days(year: u64, month: u64) -> u64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    }
}

/// Days have numbers, so that a later one has a higher number. The first of January of the year 1
/// is day 1. `None` is a day that no calendar has.
pub fn day_number(year: u64, month: u64, day: u64) -> Option<u64> {
    if year == 0 || day == 0 || day > month_days(year, month) {
        return None;
    }
    let past = year - 1;
    let years = 365 * past + past / 4 - past / 100 + past / 400;
    let months: u64 = (1..month).map(|month| month_days(year, month)).sum();
    Some(years + months + day)
}

/// The day of a commit in UTC, by the seconds that Git gives.
pub fn commit_day(seconds: u64) -> u64 {
    EPOCH + seconds / SECONDS
}

/// Reads `2027-03-01`, and no other way to write a day.
pub fn date(word: &str) -> Option<u64> {
    let &[a, b, c, d, b'-', e, f, b'-', g, h] = word.as_bytes() else {
        return None;
    };
    let number = |digits: &[u8]| {
        digits.iter().try_fold(0, |number, digit| {
            digit
                .is_ascii_digit()
                .then(|| 10 * number + u64::from(digit - b'0'))
        })
    };
    day_number(number(&[a, b, c, d])?, number(&[e, f])?, number(&[g, h])?)
}

/// A number as an issue has it. No host counts its issues from 0.
fn is_number(word: &str) -> bool {
    let digits = word.bytes().all(|byte| byte.is_ascii_digit());
    digits && !word.is_empty() && !word.starts_with('0')
}

/// Reads `ABC-123`, the key of an issue in a tracker such as Jira. Its project has a name of two
/// letters or more there.
fn is_key(word: &str) -> bool {
    let Some((project, number)) = word.split_once('-') else {
        return false;
    };
    let is_name = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_';
    project.len() > 1
        && project.starts_with(|first: char| first.is_ascii_uppercase())
        && project.bytes().all(is_name)
        && is_number(number)
}

/// Reads `#123`. A project on GitHub has its issues there, by their numbers, so a key counts for
/// nothing in it.
pub fn issue(site: Site, word: &str) -> Option<String> {
    let is_issue = match word.strip_prefix('#') {
        Some(digits) => is_number(digits),
        None => site == Site::Elsewhere && is_key(word),
    };
    is_issue.then(|| word.to_string())
}

/// What the mark above an exception names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Terms {
    /// As the mark writes it.
    pub issue: Option<String>,
    /// The number of its last day.
    pub ends: Option<u64>,
}

/// `words` is the whole line above the exception. A word too many makes it no mark, so that a slip
/// in one is never read as something else.
pub fn terms(site: Site, language: Language, words: &[&str]) -> Terms {
    let sign = match language {
        Language::Rust | Language::Java => "//",
        Language::Shell | Language::Python => "#",
    };
    let (number, day) = match words {
        [first, "dod:", number, "until", day] if *first == sign => (Some(number), Some(day)),
        [first, "dod:", "until", day] if *first == sign => (None, Some(day)),
        [first, "dod:", number] if *first == sign => (Some(number), None),
        _ => (None, None),
    };
    Terms {
        issue: number.and_then(|word| issue(site, word)),
        ends: day.and_then(|word| date(word)),
    }
}

/// A skip, or a place where a check is silenced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exception {
    /// Where it stands, as for a lint finding.
    pub finding: Finding,
    pub terms: Terms,
    /// A skip that lacks a condition or a reason.
    pub is_bare: bool,
}

/// How one exception stands on the day of main's commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionState {
    Holds,
    /// It lacks something that a new one needs, and main has it as it is.
    Older,
    Ended,
    Bare,
    Unnamed,
    TooFar,
}

impl ExceptionState {
    pub fn is_refused(self) -> bool {
        !matches!(self, Self::Holds | Self::Older)
    }
}

/// `is_old` says whether main has the same exception under the same mark.
pub fn exception_state(one: &Exception, is_old: bool, main_day: u64) -> ExceptionState {
    let lacks = match (&one.terms.issue, one.terms.ends) {
        (_, Some(ends)) if ends < main_day => return ExceptionState::Ended,
        _ if one.is_bare => ExceptionState::Bare,
        (Some(_), Some(ends)) if ends <= main_day + MOST_DAYS => return ExceptionState::Holds,
        (Some(_), Some(_)) => ExceptionState::TooFar,
        _ => ExceptionState::Unnamed,
    };
    if is_old { ExceptionState::Older } else { lacks }
}

/// How each exception of the change stands. Each of main's makes one of the change's old at most.
/// One whose mark differs from main's is judged as a new one, so that no change frees itself from
/// an end date by editing the mark.
pub fn exception_states(
    change: &[Exception],
    main: &[Exception],
    main_day: u64,
) -> Vec<ExceptionState> {
    let mut unpaired: Vec<&Exception> = main.iter().collect();
    let state = |one: &Exception| {
        let old = unpaired.iter().position(|old| *old == one);
        old.map(|at| unpaired.remove(at));
        exception_state(one, old.is_some(), main_day)
    };
    change.iter().map(state).collect()
}

/// Exceptions always applies. `None` is a change whose own code or whose main is not known.
pub fn exceptions_status(silenced: Option<&[ExceptionState]>) -> Status {
    match silenced {
        None => Status::NotRun,
        Some(states) if states.iter().any(|state| state.is_refused()) => Status::Fail,
        Some(_) => Status::Pass,
    }
}

/// `code` says of each tracked file whether it is code. `markers` counts the focus markers and the
/// retry settings of the whole project, and is `None` where the code cannot be read.
pub fn honest_tests_status(
    code: &[bool],
    markers: Option<usize>,
    skips: Option<&[ExceptionState]>,
) -> Status {
    if !code.contains(&true) {
        return Status::DoesNotApply;
    }
    match markers {
        None => Status::NotRun,
        Some(0) => exceptions_status(skips),
        Some(_) => Status::Fail,
    }
}

/// `touched` says of each file that the change touches whether it is code, and is `None` where
/// nobody knows what the change touches. The rule refuses nothing.
pub fn fixes_status(touched: Option<&[bool]>) -> Status {
    match touched {
        None => Status::NotRun,
        Some(files) if files.contains(&true) => Status::Pass,
        Some(_) => Status::DoesNotApply,
    }
}
