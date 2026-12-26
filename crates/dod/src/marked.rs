//! The skips or the silenced checks of a change beside main's, each with the issue and the end date
//! that the line above it names.

use dod_core::{
    Exception, ExceptionState, Finding, Language, MOST_DAYS, Status, Terms, day_number,
    exception_states, terms,
};

use crate::check::{Outcome, counts};
use crate::marks::{Place, Source};
use crate::report::{Fix, Listed};
use crate::sources::Files;

/// One exception, and where it stands.
pub struct Noted<'a> {
    pub file: &'a str,
    pub place: &'a Place,
    language: Language,
    exception: Exception,
}

/// Every exception of one kind, with how it stands on the day of main's commit.
pub struct Marked<'a> {
    pub noted: Vec<(Noted<'a>, ExceptionState)>,
    main: Vec<Exception>,
    main_day: u64,
}

/// What is wrong at a place in a file, and what mends it.
pub struct Fault {
    pub file: String,
    pub saw: String,
    pub write: String,
}

impl<'a> Marked<'a> {
    pub fn judge(
        change: &'a Files,
        main: &Files,
        main_day: u64,
        pick: fn(&Source) -> &[Place],
    ) -> Self {
        let noted = noted(change, pick);
        let own: Vec<Exception> = noted.iter().map(|one| one.exception.clone()).collect();
        let main = crate::marked::noted(main, pick);
        let main: Vec<Exception> = main.into_iter().map(|one| one.exception).collect();
        let states = exception_states(&own, &main, main_day);
        Self {
            noted: noted.into_iter().zip(states).collect(),
            main,
            main_day,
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
                format!("has not {}", one.place.lacks.unwrap_or("all it needs")),
                format!(
                    "have a skip say when it holds and why, as in {}",
                    match one.language {
                        Language::Rust => "`#[cfg_attr(windows, ignore = \"needs a pipe\")]`",
                        Language::Shell => "`[ -e /dev/kvm ] || skip \"needs KVM\"`",
                    }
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
            saw: format!("{} {why}", one.shown()),
            write,
        }
    }

    /// The mark to write above an exception.
    fn mark(&self, one: &Noted) -> String {
        let sign = match one.language {
            Language::Rust => "//",
            Language::Shell => "#",
        };
        format!(
            "`{sign} dod: #123 until {}` on the line right above it, with the issue that ends it \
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
                        format!("#{issue} until {}", written(ends)),
                        format!("mend what #{issue} says, and take this out by its end date"),
                    ),
                    _ if one.exception.is_bare => (
                        format!(
                            "has not {}, as on main",
                            one.place.lacks.unwrap_or("all it needs")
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
    let saw: Vec<&str> = faults().map(|fault| fault.saw.as_str()).collect();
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
        ..Outcome::new(status, found.join(", "))
    }
}

impl Noted<'_> {
    /// Such as `` tests/a.rs:3 `#[ignore]` on fn one ``.
    fn shown(&self) -> String {
        let Place { what, at, on, .. } = self.place;
        let on = match on.as_str() {
            "" => String::new(),
            on => format!(" on {on}"),
        };
        format!("{}:{at} `{what}`{on}", self.file)
    }
}

fn lacking(terms: &Terms) -> &'static str {
    match (&terms.issue, terms.ends) {
        (None, None) => "no issue and no end date",
        (None, Some(_)) => "no issue",
        _ => "no end date",
    }
}

fn noted(files: &Files, pick: fn(&Source) -> &[Place]) -> Vec<Noted<'_>> {
    let mut noted = Vec::new();
    for (file, read) in files {
        let lines: Vec<&str> = read.text.lines().collect();
        for place in pick(&read.source) {
            let above = place.at.checked_sub(2).and_then(|above| lines.get(above));
            let above: Vec<&str> = above.map_or("", |line| *line).split_whitespace().collect();
            noted.push(Noted {
                file,
                place,
                language: read.language,
                exception: Exception {
                    finding: Finding {
                        check: place.what.clone(),
                        file: file.clone(),
                        line: place.on.clone(),
                    },
                    terms: terms(read.language, &above),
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
