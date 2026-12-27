//! Judges the lines a change brings against what a coverage file holds.
//! `proofs/Rules/Coverage.lean` holds a copy of every function: change both together.

use std::collections::BTreeMap;

use crate::{Pin, Status, ToolRun, ran_status};

/// Of each hundred changed lines of code, the tests run this many or more. No setting lowers it.
pub const LEAST_PERCENT: usize = 95;

/// How often the tests ran each line that the coverage file holds, by the line's number.
pub type Hits = BTreeMap<usize, u64>;

/// A line that the change adds or edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changed {
    pub line: usize,
    /// The first and the last line of the smallest statement around it. `None` where dod reads no
    /// code in it. No mark in the source has a place here, so none can take a line out.
    pub statement: Option<(usize, usize)>,
    /// Whether it stands in a test that ran and that a macro wrote anew. The coverage tool files
    /// what such a test ran under the macro's own source, if at all.
    pub in_macro_test: bool,
}

/// What the tests did with a changed line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Ran,
    Untested,
    /// It is no code, or the file cannot tell of it by itself.
    Uncounted,
}

/// Only a hit on the line itself says that it ran. The compiler gives some lines of a statement no
/// place in the file, such as the last call of a chain, so a line the file lacks is untested when
/// no line of its statement ran either.
pub fn reach(changed: &Changed, hits: &Hits) -> Reach {
    let ran = |first: usize, last: usize| {
        let mut hits = hits.iter();
        hits.any(|(line, times)| first <= *line && *line <= last && *times > 0)
    };
    match (hits.get(&changed.line), changed.statement) {
        (Some(0), _) => Reach::Untested,
        (Some(_), _) => Reach::Ran,
        (None, Some((first, last))) if !changed.in_macro_test && !ran(first, last) => {
            Reach::Untested
        }
        (None, _) => Reach::Uncounted,
    }
}

/// A command of Shell that stands on more than one line. Bash names one of them for it: 5.3 the
/// first, and an older one mostly the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    /// Its first and its last line.
    pub span: (usize, usize),
    /// Whether another statement ends on its first line, whose hit that line may hold.
    pub shares_first: bool,
    /// Whether another statement starts on its last line. That one runs after it, or beside it in a
    /// pipeline, so a hit there says that this one ran too.
    pub shares_last: bool,
}

/// The hits with those of a command at the same lines whichever line Bash named: at the first
/// changed line that is the command's own, and at each one that it shares.
pub fn count_once(command: &Command, changed: &[Changed], hits: &Hits) -> Hits {
    let (first, last) = command.span;
    let is_within = |line: usize| first <= line && line <= last;
    let is_told = |line: usize| is_within(line) && !(command.shares_first && line == first);
    let told = hits.iter().filter(|(line, _)| is_told(**line));
    let times = told.map(|(_, times)| *times).max().unwrap_or(0);
    if times == 0 {
        return hits.clone();
    }
    let place = if command.shares_first {
        first
    } else {
        let mut own = changed.iter();
        own.find(|line| line.statement == Some(command.span))
            .map_or(first, |line| line.line)
    };
    let others = hits.iter().filter(|(line, _)| !is_within(**line));
    let mut once: Hits = others.map(|(line, times)| (*line, *times)).collect();
    once.insert(place, times);
    if command.shares_last {
        once.insert(last, times);
    }
    once
}

/// The hits that count for a file, out of those before the last stage ran and those after it. The
/// product's lines count for the stages before it alone (CHG-2), since its end-to-end layer may wait
/// for the merge. The tests of the last stage have no other that could run them.
pub fn counted(is_test: bool, before: &Hits, after: &Hits) -> Hits {
    if is_test { after } else { before }.clone()
}

/// The changed lines of one file, and what the coverage file holds of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Covered {
    pub changed: Vec<Changed>,
    pub hits: Hits,
}

impl Covered {
    /// A line that the coverage file holds is code, even where dod reads none in it.
    fn has_code(&self) -> bool {
        let is_code =
            |line: &Changed| line.statement.is_some() || self.hits.contains_key(&line.line);
        self.changed.iter().any(is_code)
    }
}

/// How many changed lines the tests ran, out of those that count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share {
    pub ran: usize,
    pub of: usize,
}

pub fn share(files: &[Covered]) -> Share {
    let reached = |file: &Covered, which: Reach| {
        let lines = file.changed.iter();
        lines
            .filter(|line| reach(line, &file.hits) == which)
            .count()
    };
    let count = |which: Reach| files.iter().map(|file| reached(file, which)).sum::<usize>();
    let ran = count(Reach::Ran);
    Share {
        ran,
        of: ran + count(Reach::Untested),
    }
}

/// Whole numbers, so that no rounding lets 94.96% pass as 95%.
pub fn is_enough(share: Share) -> bool {
    share.of * LEAST_PERCENT <= share.ran * 100
}

/// `files` holds the changed lines that are more than a comment. It is `None` when nobody knows what
/// the change brings, or how the code in it reads. `is_measured` says whether the tests left a
/// coverage file. Without one nobody knows whether a line that dod reads no code in, such as the
/// first of a function, is one the file would hold.
pub fn coverage_status(pin: Pin, files: Option<&[Covered]>, is_measured: bool) -> Status {
    let Some(files) = files else {
        return Status::NotRun;
    };
    if files.iter().any(Covered::has_code) {
        let run = is_measured.then(|| {
            if is_enough(share(files)) {
                ToolRun::Clean
            } else {
                ToolRun::Findings
            }
        });
        return ran_status(pin, run);
    }
    let is_known = pin == Pin::Matches && is_measured;
    if is_known || files.iter().all(|file| file.changed.is_empty()) {
        Status::DoesNotApply
    } else {
        Status::NotRun
    }
}
