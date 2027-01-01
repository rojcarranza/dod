//! The skips or the silenced checks of a change beside main's, each with the issue and the end date
//! that the line above it names.

use std::ops::RangeInclusive;

use dod_core::{
    Exception, ExceptionState, Finding, Language, MOST_DAYS, Site, Status, Terms, day_number,
    exception_states, issue, terms,
};

use crate::check::{Outcome, counts};
use crate::issues::Issue;
use crate::marks::{Place, Source};
use crate::report::{Fix, Listed};
use crate::sources::Files;
use crate::tested;

/// One exception, and where it stands.
pub struct Noted<'a> {
    file: &'a str,
    place: &'a Place,
    text: &'a str,
    language: Language,
    exception: Exception,
}

/// Every exception of one kind, with how it stands on the day of main's commit.
pub struct Marked<'a> {
    pub noted: Vec<(Noted<'a>, ExceptionState)>,
    main: Vec<Exception>,
    main_day: u64,
    /// Where the project is, which says what names an issue.
    site: Site,
}

/// What is wrong at a place in a file, and what mends it.
pub struct Fault {
    pub file: String,
    /// `None` for a setting, whose file is read as a whole.
    pub at: Option<usize>,
    pub saw: String,
    /// The lines of the source that show it, each with its number.
    pub code: String,
    pub write: String,
}

impl Fault {
    /// With the place in front, for a sentence that names more than one.
    fn placed(&self) -> String {
        match self.at {
            Some(at) => format!("{}:{at} {}", self.file, self.saw),
            None => format!("{} {}", self.file, self.saw),
        }
    }

    fn issue(&self, cause: &str) -> Issue {
        let fix = Fix {
            saw: self.saw.clone(),
            cause: cause.into(),
            write: self.write.clone(),
        };
        Issue {
            line: self.at,
            code: self.code.clone(),
            ..Issue::of(&fix).at(&self.file)
        }
    }
}

/// Whether the report lists a silenced check so that names its issue and an end date.
pub fn is_named(saw: &str) -> bool {
    let named = saw.rsplit_once(": ").and_then(|(_, mark)| {
        let (word, ends) = mark.split_once(" until ")?;
        dod_core::date(ends)?;
        // Each host's marks take a number.
        issue(Site::Elsewhere, word)
    });
    named.is_some()
}

impl<'a> Marked<'a> {
    pub fn judge(
        site: Site,
        change: &'a Files,
        main: &Files,
        main_day: u64,
        pick: fn(&Source) -> &[Place],
    ) -> Self {
        let main = noted(site, main, pick);
        let main: Vec<Exception> = main.into_iter().map(|one| one.exception).collect();
        let mut noted = noted(site, change, pick);
        let of_main = noted.iter_mut().filter(|one| change[one.file].is_relaid);
        as_on_main(of_main, &main);
        let own: Vec<Exception> = noted.iter().map(|one| one.exception.clone()).collect();
        let states = exception_states(&own, &main, main_day);
        Self {
            noted: noted.into_iter().zip(states).collect(),
            main,
            main_day,
            site,
        }
    }

    pub fn states(&self) -> Vec<ExceptionState> {
        self.noted.iter().map(|(_, state)| *state).collect()
    }

    pub fn faults(&self) -> Vec<Fault> {
        let refused = self.noted.iter().filter(|(_, state)| state.is_refused());
        refused
            .map(|(one, state)| self.fault(one, *state))
            .collect()
    }

    fn fault(&self, one: &Noted, state: ExceptionState) -> Fault {
        let latest = written(self.main_day + MOST_DAYS);
        let (why, write) = match state {
            ExceptionState::Ended => (
                format!(
                    "ended on {}, before main's commit of {}",
                    written(one.exception.terms.ends.unwrap_or_default()),
                    written(self.main_day)
                ),
                "mend what an ended exception covers and take it out, or give it a new end date in \
                 a change that says why"
                    .to_string(),
            ),
            ExceptionState::Bare => (
                format!("lacks {}", one.place.lacks.unwrap_or("something it needs")),
                format!(
                    "have a skip say when it holds and why, as in {}",
                    tested::of(one.language).skip
                ),
            ),
            ExceptionState::TooFar => (
                format!(
                    "ends on {}, more than {MOST_DAYS} days after main's commit of {}",
                    written(one.exception.terms.ends.unwrap_or_default()),
                    written(self.main_day)
                ),
                format!("name an end date no later than {latest}"),
            ),
            _ => (
                format!("names {}", lacking(&one.exception.terms)),
                self.mark(one),
            ),
        };
        Fault {
            file: one.file.into(),
            at: Some(one.place.at),
            saw: format!("{} {why}", one.what()),
            // The mark belongs on the line above, so that one is shown too.
            code: quoted(one.text, one.place.at - 1..=one.place.at),
            write,
        }
    }

    /// The mark to write above an exception.
    fn mark(&self, one: &Noted) -> String {
        let sign = tested::of(one.language).comment;
        let issue = match self.site {
            Site::GitHub => "#123",
            Site::Elsewhere => "ABC-123",
        };
        format!(
            "`{sign} dod: {issue} until {}` on the line right above it, with the issue that ends it \
             and no later date",
            written(self.main_day + MOST_DAYS)
        )
    }

    /// Those that are not refused, and each end date that the change moves to a later day.
    pub fn listed(&self) -> Vec<Listed> {
        let mut unpaired: Vec<&Exception> = self.main.iter().collect();
        let mut new = Vec::new();
        for (one, _) in &self.noted {
            let old = unpaired.iter().position(|old| **old == one.exception);
            match old {
                Some(at) => {
                    unpaired.remove(at);
                }
                None => new.push(one),
            }
        }
        let accepted = self.noted.iter().filter(|(_, state)| !state.is_refused());
        let mut listed: Vec<Listed> = accepted
            .map(|(one, state)| {
                let terms = &one.exception.terms;
                let (says, write) = match (&terms.issue, terms.ends, state) {
                    (Some(issue), Some(ends), ExceptionState::Holds) => (
                        format!("{issue} until {}", written(ends)),
                        format!("mend what {issue} says, and take this out by its end date"),
                    ),
                    _ if one.exception.is_bare => (
                        format!(
                            "lacks {}, as on main",
                            one.place.lacks.unwrap_or("something it needs")
                        ),
                        "take it out, or have it say when it holds and why".into(),
                    ),
                    (Some(_), Some(ends), _) => (
                        format!("ends on {}, as on main", written(ends)),
                        self.mark(one),
                    ),
                    _ => (
                        format!("names {}, as on main", lacking(terms)),
                        self.mark(one),
                    ),
                };
                Listed {
                    saw: format!("{}: {says}", one.shown()),
                    write,
                }
            })
            .collect();
        for one in new {
            let same = |old: &&Exception| old.finding == one.exception.finding;
            let Some(at) = unpaired.iter().position(same) else {
                continue;
            };
            let old = unpaired.remove(at).terms.ends;
            if let (Some(old), Some(ends)) = (old, one.exception.terms.ends)
                && old < ends
            {
                listed.push(Listed {
                    saw: format!(
                        "{}: its end date moves from {} to {}",
                        one.shown(),
                        written(old),
                        written(ends)
                    ),
                    write: "see that the change says why it needs longer".into(),
                });
            }
        }
        listed
    }
}

/// Refuses for every fault, kind by kind. What mends several of them is said once.
pub fn refused(
    status: Status,
    kinds: &[(&str, Vec<Fault>)],
    files: &Files,
    cause: &str,
) -> Outcome {
    let found = kinds.iter().filter(|(_, faults)| !faults.is_empty());
    let found: Vec<String> = found
        .map(|(kind, faults)| format!("{kind}: {}", faults.len()))
        .collect();
    let faults = || kinds.iter().flat_map(|(_, faults)| faults);
    let saw: Vec<String> = faults().map(Fault::placed).collect();
    let mut write: Vec<&str> = Vec::new();
    for fault in faults() {
        if !write.contains(&&*fault.write) {
            write.push(&fault.write);
        }
    }
    let names: Vec<String> = files.keys().cloned().collect();
    Outcome {
        counts: Some(counts(&names, faults().map(|fault| fault.file.as_str()))),
        fix: Some(Fix {
            saw: saw.join("; "),
            cause: cause.into(),
            write: write.join("; "),
        }),
        issues: faults().map(|fault| fault.issue(cause)).collect(),
        ..Outcome::new(status, found.join(", "))
    }
}

/// These lines of a text, counted from 1, without the blank ones and what all of them begin with.
pub fn quoted(text: &str, lines: RangeInclusive<usize>) -> String {
    let wide = lines.end().to_string().len();
    let numbered = (1..).zip(text.lines());
    let numbered = numbered.filter(|(at, line)| lines.contains(at) && !line.trim().is_empty());
    let numbered: Vec<(usize, &str)> = numbered.collect();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let cut = numbered.iter().map(|(_, line)| indent(line)).min();
    let quoted = numbered.iter().map(|(at, line)| {
        // A blank may have more than one byte, so two lines may not share the place to cut.
        let line = line.get(cut.unwrap_or_default()..).unwrap_or(line);
        format!("{at:>wide$} | {}", line.trim_end())
    });
    quoted.collect::<Vec<_>>().join("\n")
}

impl Noted<'_> {
    /// Such as `` `#[ignore]` on fn one ``.
    fn what(&self) -> String {
        let Place { what, on, .. } = self.place;
        match on.as_str() {
            "" => format!("`{what}`"),
            on => format!("`{what}` on {on}"),
        }
    }

    fn shown(&self) -> String {
        format!("{}:{} {}", self.file, self.place.at, self.what())
    }
}

/// Each exception of a file that is only laid out anew is one of main's. The new layout may write its
/// line another way, or put lines between it and its mark, and keeps the order in which they stand.
fn as_on_main<'n, 'a: 'n>(noted: impl Iterator<Item = &'n mut Noted<'a>>, main: &[Exception]) {
    let mut left: Vec<&Exception> = main.iter().collect();
    let mut other = Vec::new();
    for one in noted {
        match left.iter().position(|old| **old == one.exception) {
            Some(at) => _ = left.remove(at),
            None => other.push(one),
        }
    }
    for one in other {
        let file = &one.exception.finding.file;
        if let Some(at) = left.iter().position(|old| old.finding.file == *file) {
            one.exception = left.remove(at).clone();
        }
    }
}

fn lacking(terms: &Terms) -> &'static str {
    match (&terms.issue, terms.ends) {
        (None, None) => "no issue and no end date",
        (None, Some(_)) => "no issue",
        _ => "no end date",
    }
}

fn noted(site: Site, files: &Files, pick: fn(&Source) -> &[Place]) -> Vec<Noted<'_>> {
    let mut noted = Vec::new();
    for (file, read) in files {
        let lines: Vec<&str> = read.text.lines().collect();
        for place in pick(&read.source) {
            let above = place.at.checked_sub(2).and_then(|above| lines.get(above));
            let above: Vec<&str> = above.map_or("", |line| *line).split_whitespace().collect();
            noted.push(Noted {
                file,
                place,
                text: &read.text,
                language: read.language,
                exception: Exception {
                    finding: Finding {
                        check: place.what.clone(),
                        file: file.clone(),
                        line: place.on.clone(),
                    },
                    terms: terms(site, read.language, &above),
                    is_bare: place.lacks.is_some(),
                },
            });
        }
    }
    noted
}

/// A day by its number, as in `2027-03-01`.
fn written(day: u64) -> String {
    let starts_by = |year: &u64| day_number(*year, 1, 1).is_some_and(|first| first <= day);
    // No year has more than 366 days, so the search starts at most a few years early.
    let year = (day / 366 + 1..).take_while(starts_by).last().unwrap_or(1);
    let starts_by = |month: &u64| day_number(year, *month, 1).is_some_and(|first| first <= day);
    let month = (1..=12).take_while(starts_by).last().unwrap_or(1);
    let first = day_number(year, month, 1).unwrap_or(day);
    format!("{year:04}-{month:02}-{:02}", day + 1 - first)
}
