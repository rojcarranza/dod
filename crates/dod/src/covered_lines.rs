//! The changed lines in one language beside what the tests ran of them, and the verdict on them.
//! One system's run judges its own lines, and `dod join` those of every system's run together.

use dod_core::{
    Changed, Command, Covered, Hits, Language, Pin, Reach, Status, count_once, coverage_status,
    joined_lines, reach, share,
};
use serde::{Deserialize, Serialize};

use crate::check::Outcome;
use crate::code_lines::Range;
use crate::coverage_words::{self as words, ranges, told};
use crate::issues::{Issue, and};
use crate::report::{Fix, Listed};

/// What is known of the changed lines in one language.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct CoveredLines {
    pub files: Vec<FileLines>,
    /// How much of the whole project ran on each system, which is compared with nothing.
    pub whole: Vec<Whole>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Whole {
    pub system: String,
    pub ran: usize,
    pub of: usize,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct FileLines {
    pub name: String,
    /// The changed lines that hold more than a comment.
    pub changed: Vec<ChangedLine>,
    /// How often each line that the coverage file holds ran, whichever line of a command of Shell
    /// it names.
    pub hits: Hits,
    /// The commands of Shell that stand on more than one line.
    pub commands: Vec<LongCommand>,
    /// What each part spans whose own lines no tool names.
    pub unnamed: Vec<Range>,
    /// Whether it is a script for another shell than Bash, which notes no line.
    pub is_not_bash: bool,
}

/// A changed line, as the core judges it.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct ChangedLine {
    line: usize,
    statement: Option<Range>,
    in_macro_test: bool,
}

/// A command over several lines, as the core counts it.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct LongCommand {
    span: Range,
    shares_first: bool,
    shares_last: bool,
}

impl From<Changed> for ChangedLine {
    fn from(changed: Changed) -> Self {
        Self {
            line: changed.line,
            statement: changed.statement,
            in_macro_test: changed.in_macro_test,
        }
    }
}

impl From<Command> for LongCommand {
    fn from(command: Command) -> Self {
        Self {
            span: command.span,
            shares_first: command.shares_first,
            shares_last: command.shares_last,
        }
    }
}

impl FileLines {
    /// The lines beside the hits as the coverage file holds them.
    fn noted(&self) -> Covered {
        let changed = self.changed.iter().map(|line| Changed {
            line: line.line,
            statement: line.statement,
            in_macro_test: line.in_macro_test,
        });
        Covered {
            changed: changed.collect(),
            hits: self.hits.clone(),
        }
    }

    /// The same, with each command of Shell counted once.
    pub fn covered(&self) -> Covered {
        let Covered { changed, mut hits } = self.noted();
        for command in &self.commands {
            let command = Command {
                span: command.span,
                shares_first: command.shares_first,
                shares_last: command.shares_last,
            };
            hits = count_once(&command, &changed, &hits);
        }
        Covered { changed, hits }
    }
}

impl CoveredLines {
    /// Several systems' runs of one commit as if they were one run.
    pub fn joined(runs: &[&Self]) -> Self {
        let mut files: Vec<(FileLines, Vec<Covered>)> = Vec::new();
        for run in runs {
            for (at, file) in run.files.iter().enumerate() {
                // A secret in a name is masked, so two files of one run may read the same.
                let is_same = |other: &&FileLines| other.name == file.name;
                let earlier = run.files[..at].iter().filter(is_same).count();
                let mut known = files.iter_mut().filter(|(other, _)| is_same(&other));
                match known.nth(earlier) {
                    Some((_, noted)) => noted.push(file.noted()),
                    None => files.push((file.clone(), vec![file.noted()])),
                }
            }
        }
        let files = files.into_iter().map(|(file, noted)| {
            let Covered { changed, hits } = joined_lines(&noted);
            let changed = changed.into_iter().map(ChangedLine::from);
            FileLines {
                changed: changed.collect(),
                hits,
                ..file
            }
        });
        Self {
            files: files.collect(),
            whole: runs.iter().flat_map(|run| run.whole.clone()).collect(),
        }
    }

    fn covered(&self) -> Vec<Covered> {
        self.files.iter().map(FileLines::covered).collect()
    }

    /// The result where nobody could tell which lines ran.
    pub fn unmeasured(&self, pin: Pin) -> Status {
        coverage_status(pin, Some(&self.covered()), false)
    }

    /// What one system's run says of lines that wait for those of the other `systems`.
    pub fn left(&self, pin: Pin, systems: &[String]) -> Outcome {
        let covered = self.covered();
        let lines = share(&covered);
        let detail = format!("{}, on this system alone", told(lines));
        let mut outcome = Outcome::new(self.unmeasured(pin), detail);
        outcome.counts = Some((lines.ran, lines.of - lines.ran));
        let untested = self.untested(&covered, |_, _| true);
        if !untested.is_empty() {
            outcome.listed.push(Listed {
                saw: format!("changed lines of code that no test ran on this system: {untested}"),
                write: format!(
                    "a test that runs them on {}, where one that runs a line on either is enough",
                    and(systems)
                ),
            });
        }
        outcome
    }

    /// `alone` says why lines that another system runs are untested here, and `text` gives what a
    /// file holds.
    pub fn judge(
        &self,
        language: Language,
        pin: Pin,
        alone: &str,
        text: impl Fn(&str) -> Option<String>,
    ) -> Outcome {
        let covered = self.covered();
        let status = coverage_status(pin, Some(&covered), true);
        let untested = self.untested(&covered, |_, _| true);
        let untold = self.untold(&covered);
        if status == Status::DoesNotApply {
            let detail = match &*untold {
                "" => words::NO_CODE.into(),
                untold => format!("the change adds no line of code but {untold}"),
            };
            return Outcome::new(status, detail);
        }
        let lines = share(&covered);
        let whole = words::whole(&self.whole);
        let mut outcome = if status == Status::Pass {
            Outcome::new(status, format!("{}. {whole}", told(lines)))
        } else {
            let hint = match language {
                Language::Rust if self.whole.iter().all(|whole| whole.of == 0) => String::new(),
                Language::Rust => {
                    let is_left_out = |at: usize, line| !covered[at].hits.contains_key(&line);
                    words::left_out(&self.untested(&covered, is_left_out))
                }
                Language::Shell => self.unnoted(&covered),
                Language::Python => String::new(),
            };
            let fix = words::too_few(language, lines, &whole, &untested, &(hint + alone));
            let issues = self
                .files
                .iter()
                .zip(&covered)
                .filter_map(|(file, covered)| {
                    let lines = covered.changed.iter();
                    let lines = lines.filter(|line| reach(line, &covered.hits) == Reach::Untested);
                    let lines: Vec<usize> = lines.map(|line| line.line).collect();
                    issue(&file.name, &lines, &fix, &text)
                });
            Outcome {
                issues: issues.collect(),
                ..Outcome::refused(status, fix.clone(), String::new())
            }
        };
        outcome.counts = Some((lines.ran, lines.of - lines.ran));
        if status == Status::Pass && !untested.is_empty() {
            outcome.listed.push(Listed {
                saw: format!("changed lines of code that no test ran: {untested}"),
                write: "a test that runs them, since the target is 100%".into(),
            });
        }
        if !untold.is_empty() {
            outcome.listed.push(Listed {
                saw: format!("changed lines that count neither way: {untold}"),
                write: "move the code into a function that these call, whose lines are counted"
                    .into(),
            });
        }
        outcome
    }

    /// The untested lines that `which` holds for, given the place of the file and the line.
    fn untested(&self, covered: &[Covered], which: impl Fn(usize, usize) -> bool) -> String {
        let files = self.files.iter().zip(covered).enumerate();
        let named = files.filter_map(|(at, (file, covered))| {
            let lines = covered
                .changed
                .iter()
                .filter(|line| reach(line, &covered.hits) == Reach::Untested)
                .filter(|line| which(at, line.line));
            let lines = ranges(lines.map(|line| line.line));
            (!lines.is_empty()).then(|| format!("{} {lines}", file.name))
        });
        named.collect::<Vec<_>>().join("; ")
    }

    /// The untested lines of Shell that Bash may have run and does not name.
    fn unnoted(&self, covered: &[Covered]) -> String {
        let is_within = |at: usize, line| {
            let mut ranges = self.files[at].unnamed.iter();
            ranges.any(|(first, last)| (*first..=*last).contains(&line))
        };
        let within = self.untested(covered, is_within);
        let others = self.files.iter().zip(covered).filter(|(file, covered)| {
            let mut lines = covered.changed.iter();
            file.is_not_bash && lines.any(|line| reach(line, &covered.hits) == Reach::Untested)
        });
        let others: Vec<&str> = others.map(|(file, _)| file.name.as_str()).collect();
        words::unnoted(&within, &others.join(", "))
    }

    /// The changed lines of code that no coverage file can hold, whether or not they ran.
    fn untold(&self, covered: &[Covered]) -> String {
        let mut said = Vec::new();
        for (file, covered) in self.files.iter().zip(covered) {
            let is_uncounted = |line: &&Changed| reach(line, &covered.hits) == Reach::Uncounted;
            let lines = || covered.changed.iter().filter(is_uncounted);
            let is_defined = |line: &&Changed| {
                let mut definitions = file.unnamed.iter();
                line.statement.is_none()
                    && definitions.any(|(first, last)| (*first..=*last).contains(&line.line))
            };
            let of_macros = ranges(lines().filter(is_defined).map(|line| line.line));
            let is_test = |line: &&Changed| line.in_macro_test && line.statement.is_some();
            let of_tests = ranges(lines().filter(is_test).map(|line| line.line));
            for (lines, what) in [
                (of_macros, "in the definition of a macro"),
                (of_tests, "in a test that a macro wrote"),
            ] {
                if !lines.is_empty() {
                    said.push(format!("{} {lines}, {what}", file.name));
                }
            }
        }
        said.join("; ")
    }
}

/// One line of the list for each file, at the first line that no test ran.
fn issue(
    name: &str,
    lines: &[usize],
    fix: &Fix,
    text: impl Fn(&str) -> Option<String>,
) -> Option<Issue> {
    /// A new file may hold hundreds of them.
    const QUOTED: usize = 10;
    let first = *lines.first()?;
    let of = if lines.len() == 1 { "line" } else { "lines" };
    let text = text(name).unwrap_or_default();
    let text: Vec<&str> = text.lines().collect();
    let quoted = lines.iter().take(QUOTED);
    let quoted = quoted.filter_map(|line| Some(format!("{line} | {}", text.get(line - 1)?)));
    let words = format!("no test runs {of} {}", ranges(lines.iter().copied()));
    Some(Issue {
        line: Some(first),
        saw: words.clone(),
        code: quoted.collect::<Vec<_>>().join("\n"),
        fix: fix.write.clone(),
        cause: fix.cause.clone(),
        ..Issue::default().at(name).says(words)
    })
}
