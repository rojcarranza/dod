//! The format rule for any formatter: the code has to be laid out as the pinned formatter writes
//! it, under the change's settings and under main's.

use dod_core::{Pin, Status, ToolRun, stricter};

use crate::check::{Code, Outcome, counts};
use crate::issues::Issue;
use crate::languages;
use crate::report::Fix;

pub const RULE: &str = "format";

/// What a formatter gave under one side's settings.
pub struct Formatted {
    pub run: ToolRun,
    /// The files it would change, by the name they have in the change.
    pub would_change: Vec<String>,
    /// Whether it could read every file. One that it could not is in no list.
    pub is_complete: bool,
    /// The commands that lay those files out.
    pub commands: Vec<String>,
    /// What it would change in each of those files.
    pub changes: Vec<Change>,
    pub log: String,
}

/// What a formatter would change in one file.
pub struct Change {
    pub file: String,
    pub parts: Vec<Part>,
    /// The command that lays this file out alone.
    pub command: String,
}

/// Lines that change, with some around them. The first letter of each says whether it goes, comes
/// or stays.
#[derive(Clone, PartialEq, Eq)]
pub struct Part {
    pub start: usize,
    pub lines: Vec<String>,
}

impl Part {
    /// The first line that changes, as the file is now.
    fn at(&self) -> usize {
        let same = self.lines.iter().take_while(|line| line.starts_with(' '));
        self.start + same.count()
    }
}

impl Change {
    fn code(&self) -> String {
        let parts = self.parts.iter().map(|part| match self.parts.len() {
            1 => part.lines.join("\n"),
            _ => format!("line {}\n{}", part.at(), part.lines.join("\n")),
        });
        parts.collect::<Vec<_>>().join("\n\n")
    }
}

const UNREAD: &str = "mend the error the log names, then run dod check again";

impl Formatted {
    pub fn unavailable(log: String) -> Self {
        Self {
            run: ToolRun::Unavailable,
            would_change: Vec::new(),
            is_complete: false,
            commands: Vec::new(),
            changes: Vec::new(),
            log,
        }
    }

    /// What two runs on two parts of the code gave together.
    pub fn and(self, other: Self) -> Self {
        let run = match (self.run, other.run) {
            (ToolRun::Unavailable, _) | (_, ToolRun::Unavailable) => ToolRun::Unavailable,
            (ToolRun::Findings, _) | (_, ToolRun::Findings) => ToolRun::Findings,
            _ => ToolRun::Clean,
        };
        let mut commands = self.commands;
        for command in other.commands {
            if !commands.contains(&command) {
                commands.push(command);
            }
        }
        Self {
            run,
            would_change: [self.would_change, other.would_change].concat(),
            is_complete: self.is_complete && other.is_complete,
            commands,
            changes: self.changes.into_iter().chain(other.changes).collect(),
            log: self.log + &other.log,
        }
    }

    fn fix(&self, tool: &str) -> Fix {
        let (saw, write) = if self.commands.is_empty() {
            (format!("{tool} could not read the code"), UNREAD.into())
        } else {
            (
                format!("{tool} would change {}", self.would_change.join(", ")),
                format!("run {}", self.commands.join(" and ")),
            )
        };
        Fix {
            saw,
            cause: format!(
                "the code is not laid out as the pinned {tool} writes it, or {tool} cannot read it"
            ),
            write,
        }
    }

    /// One for each file, and one for those that it could not read.
    fn issues(&self, tool: &str) -> Vec<(Fix, Issue)> {
        let mut issues = Vec::new();
        for change in &self.changes {
            let fix = Fix {
                saw: format!("{tool} would change {}", change.file),
                write: format!("run {}", change.command),
                ..self.fix(tool)
            };
            let issue = Issue {
                line: change.parts.first().map(Part::at),
                code: change.code(),
                ..Issue::of(&fix)
                    .at(&change.file)
                    .says(format!("{tool} would lay this out differently"))
            };
            issues.push((fix, issue));
        }
        if !self.is_complete {
            let fix = Fix {
                saw: format!("{tool} could not read the code"),
                write: UNREAD.into(),
                ..self.fix(tool)
            };
            let issue = Issue {
                code: self.log.trim_end().into(),
                ..Issue::of(&fix)
            };
            issues.push((fix, issue));
        }
        issues
    }
}

/// What main's settings make of the change, by the formatter that main names.
pub struct Mains {
    pub tool: &'static str,
    /// What may keep that tool from its work.
    pub stops: &'static str,
    pub formatted: Formatted,
}

/// `mains` is `None` where main's settings are the change's own. `stops` says what may keep the
/// tool from its work.
pub fn judge<T>(
    code: &Code<T>,
    pin: Pin,
    tool: &str,
    own: Formatted,
    mains: Option<Mains>,
    stops: &str,
) -> Outcome {
    let mains_run = mains.as_ref().map_or(own.run, |mains| mains.formatted.run);
    let status = code.status(pin, stricter(Some(own.run), Some(mains_run)));

    let mut under = "";
    let (tool, stops, ran, fix) = match mains {
        Some(Mains {
            tool,
            stops,
            formatted,
        }) if own.run == ToolRun::Clean => {
            let fix = mains_fix(tool, formatted.fix(tool));
            under = " under main's settings";
            (tool, stops, formatted, fix)
        }
        _ => {
            let fix = own.fix(tool);
            (tool, stops, own, fix)
        }
    };
    match status {
        Status::Pass => {
            let language = languages::name(code.language);
            Outcome {
                counts: Some((code.files.len(), 0)),
                log: ran.log,
                ..Outcome::new(
                    status,
                    format!("{language} files read by {tool}: {}", code.files.len()),
                )
            }
        }
        Status::Fail => {
            let is_known = !ran.would_change.is_empty() && ran.is_complete;
            let changed = ran.would_change.iter().map(String::as_str);
            let issues = ran.issues(tool).into_iter();
            let issues = issues
                .map(|(fix, issue)| {
                    if under.is_empty() {
                        return issue;
                    }
                    let Fix { saw, cause, write } = mains_fix(tool, fix);
                    Issue {
                        words: format!("{}{under}", issue.words),
                        saw,
                        cause,
                        fix: write,
                        ..issue
                    }
                })
                .collect();
            Outcome {
                counts: is_known.then(|| counts(&code.files, changed)),
                log: ran.log,
                issues,
                fix: Some(fix),
                ..Outcome::new(
                    status,
                    format!("{tool} would change or cannot read the code"),
                )
            }
        }
        _ => {
            let (before, write) = match under.is_empty() {
                true => ("", "mend what the log names, then run dod check again"),
                false => (
                    "under main's settings, ",
                    "mend what the log names. Where a setting of main's is at fault, change it first, \
                     and the pin or the code that it does not fit in the next change",
                ),
            };
            let fix = Fix {
                saw: format!("{before}{tool} did not do its work"),
                cause: format!("{stops} stopped before the files were judged{under}"),
                write: write.into(),
            };
            Outcome::refused(status, fix, ran.log)
        }
    }
}

/// For code that only main's settings refuse.
fn mains_fix(tool: &str, fix: Fix) -> Fix {
    Fix {
        saw: format!("under main's settings, {}", fix.saw),
        cause: format!(
            "the change sets {tool} otherwise than main, and the code has to pass under both"
        ),
        write: format!("put main's {tool} settings back, then {}", fix.write),
    }
}

/// File names as a shell takes them. The leading "./" keeps a "-" from reading as an option.
pub fn quoted(files: &[String]) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    let quoted = files.iter().map(|file| {
        if file.chars().all(plain) {
            format!("./{file}")
        } else {
            format!("'./{}'", file.replace('\'', r"'\''"))
        }
    });
    quoted.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(run: ToolRun, file: &str, command: &str) -> Formatted {
        Formatted {
            run,
            would_change: vec![file.into()],
            is_complete: run != ToolRun::Unavailable,
            commands: vec![command.into()],
            changes: Vec::new(),
            log: format!("{file}\n"),
        }
    }

    #[test]
    fn two_runs_of_a_formatter_give_the_worse_of_both_and_each_command_once() {
        let clean = part(ToolRun::Clean, "a", "one");
        let findings = part(ToolRun::Findings, "b", "one");
        let both = clean.and(findings);
        assert_eq!(both.run, ToolRun::Findings);
        assert_eq!(both.commands, ["one"]);
        assert_eq!(both.would_change, ["a", "b"]);
        assert_eq!(both.log, "a\nb\n");
        let unread = both.and(part(ToolRun::Unavailable, "c", "two"));
        assert_eq!(unread.run, ToolRun::Unavailable);
        assert!(!unread.is_complete);
        assert_eq!(unread.commands, ["one", "two"]);
        let clean = part(ToolRun::Clean, "a", "one").and(part(ToolRun::Clean, "b", "two"));
        assert_eq!(clean.run, ToolRun::Clean);
    }
}
