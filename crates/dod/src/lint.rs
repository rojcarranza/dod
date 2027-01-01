//! The lint rule for any linter: the change's findings beside main's. Only one that main lacks
//! refuses.

use std::collections::BTreeMap;

use dod_core::{Finding, Pin, Status, lint_status, new_findings};

use crate::check::{Code, Outcome, counts};
use crate::issues::Issue;
use crate::report::{Fix, Listed};

pub const RULE: &str = "lint";

/// One finding and where it stands in its own side's files.
pub struct Found {
    pub finding: Finding,
    /// Whether its check has a name. The compiler gives some errors none, and the words of the
    /// error stand there, which may quote the code.
    pub is_named: bool,
    pub at: usize,
    pub column: Option<usize>,
    /// What the linter says of it, on one line.
    pub words: String,
    /// The code as the linter shows it.
    pub code: String,
    pub shown: String,
}

impl AsRef<Finding> for Found {
    fn as_ref(&self) -> &Finding {
        &self.finding
    }
}

impl Found {
    pub fn place(&self) -> String {
        let Finding { check, file, .. } = &self.finding;
        let check = match self.is_named {
            true => check,
            false => "an error with no code",
        };
        match self.at {
            _ if file.is_empty() => check.into(),
            0 => format!("{check} at {file}"),
            line => format!("{check} at {file}:{line}"),
        }
    }

    pub fn issue(&self, cause: &str) -> Issue {
        let Finding { check, file, .. } = &self.finding;
        Issue {
            file: (!file.is_empty()).then(|| file.clone()),
            line: (self.at > 0).then_some(self.at),
            column: self.column,
            name: self.is_named.then(|| check.clone()),
            words: self.words.clone(),
            saw: self.words.clone(),
            code: self.code.clone(),
            cause: cause.into(),
            fix: MEND.into(),
            ..Issue::default()
        }
    }

    fn is(&self, other: &Self) -> bool {
        self.at == other.at && self.finding == other.finding
    }
}

const MEND: &str = "mend it, then run `dod check` again";

/// What a linter gave on one side.
pub struct Linted {
    pub found: Vec<Found>,
    /// Whether it read all of the code. Where it stopped, the findings are not all known.
    pub is_complete: bool,
    pub log: String,
}

impl Linted {
    pub fn unread(why: String) -> Self {
        Self {
            found: Vec::new(),
            is_complete: false,
            log: why,
        }
    }
}

/// The linter on each side.
pub struct Beside {
    /// The files it read in the change.
    pub files: Vec<String>,
    pub own: Linted,
    /// On the change under main's settings, for the files where those differ from its own.
    pub mains: Option<Linted>,
    pub main: Linted,
}

/// What the report says of a linter.
pub struct Words {
    pub tool: &'static str,
    pub passed: String,
    /// Why it may not have read all of the code.
    pub unread: &'static str,
    /// What to say when it did not on main.
    pub main_unread: Listed,
}

/// Gives main's findings the names that their files have in the change.
pub fn rename(found: &mut [Found], renames: &BTreeMap<String, String>) {
    for Found { finding, .. } in found {
        if let Some(moved) = renames.get(&finding.file) {
            finding.file.clone_from(moved);
        }
    }
}

pub fn judge<T>(code: &Code<T>, pin: Pin, sides: Beside, words: Words) -> Outcome {
    let Beside {
        files,
        own,
        mains,
        main,
    } = sides;
    let mains = mains.as_ref().unwrap_or(&own);
    let known = |side: &'_ Linted| side.is_complete;
    let status = lint_status(
        code.language,
        code.tracked,
        pin,
        known(&own).then_some(&own.found[..]),
        known(mains).then_some(&mains.found[..]),
        // A main that the linter cannot read gives what it can. Without that no change could
        // mend it.
        Some(&main.found[..]),
    );
    let new = new_findings(&own.found, &main.found);
    let only_mains: Vec<&Found> = new_findings(&mains.found, &main.found)
        .into_iter()
        .filter(|found| !new.iter().any(|own| own.is(found)))
        .collect();

    let mut outcome = match status {
        Status::Pass => Outcome {
            counts: Some((files.len(), 0)),
            ..Outcome::new(status, words.passed)
        },
        Status::Fail => fail(status, &new, &only_mains),
        _ => {
            let (side, ran) = if known(&own) {
                ("under main's settings, ", mains)
            } else {
                ("", &own)
            };
            let fix = Fix {
                saw: format!("{side}{} could not read all of the code", words.tool),
                cause: words.unread.into(),
                write: "mend what the log names, then run dod check again".into(),
            };
            Outcome::refused(status, fix, ran.log.clone())
        }
    };
    if known(&own) {
        if status == Status::Fail {
            let faulty = new.iter().chain(&only_mains);
            let faulty = faulty.map(|found| found.finding.file.as_str());
            outcome.counts = Some(counts(&files, faulty));
        }
        outcome.files = Some(files);
        outcome.older = own
            .found
            .iter()
            .filter(|found| !new.iter().any(|new| new.is(found)))
            .map(Found::place)
            .collect();
    }
    if !main.is_complete {
        outcome.listed.push(words.main_unread);
    }
    outcome
}

fn fail(status: Status, new: &[&Found], only_mains: &[&Found]) -> Outcome {
    let own = new.iter().map(|found| found.place());
    let mains = only_mains
        .iter()
        .map(|found| format!("{} (under main's settings)", found.place()));
    let places: Vec<String> = own.chain(mains).collect();
    let mut write = "mend each finding that the log names, then run dod check again".to_string();
    const LOOSER: &str = ". A setting that the change loosens does not count for the change itself";
    if !only_mains.is_empty() {
        write.push_str(LOOSER);
    }
    let cause = "main does not have these findings, so the change brings them";
    let own = new.iter().map(|found| found.issue(cause));
    let mains = only_mains.iter().map(|found| {
        let mut issue = found.issue(cause);
        issue.words.push_str(" (under main's settings)");
        issue.saw.clone_from(&issue.words);
        issue.fix.push_str(LOOSER);
        issue
    });
    let issues = own.chain(mains).collect();
    let shown = new.iter().chain(only_mains);
    Outcome {
        log: shown.map(|found| found.shown.as_str()).collect(),
        fix: Some(Fix {
            saw: places.join(", "),
            cause: cause.into(),
            write,
        }),
        issues,
        ..Outcome::new(
            status,
            format!("findings that main lacks: {}", places.len()),
        )
    }
}

/// A line of code with its number, and a mark under the column that is meant.
pub fn marked(line: &str, number: usize, column: usize) -> String {
    let code = line.trim_end();
    let start = code.trim_start();
    let cut = code.chars().count() - start.chars().count();
    let margin = " ".repeat(number.to_string().len());
    let before = " ".repeat(column.saturating_sub(cut + 1));
    format!("{number} | {start}\n{margin} | {before}^")
}
