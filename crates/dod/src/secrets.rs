//! The secrets rule: betterleaks on every content that the change's commits wrote, beside main and
//! under the settings of both. What a later commit takes out was still handed over.

use std::collections::{BTreeSet, HashSet};

use dod_core::{File, Pin, Status, Version, new_findings, secret_status};

use crate::betterleaks::{self, Scanner};
use crate::check::{Outcome, counts};
use crate::contents::{self, Content, Contents, History, Main, Reader};
use crate::env_files;
use crate::files::{At, Project};
use crate::hidden::Hidden;
use crate::issues::Issue;
use crate::pins;
use crate::report::{Check, Fix, Listed, timed};
use crate::scan::{Run, Secret, Versions};
use crate::scan_folders::ScanFolders;
use crate::scanner_settings::{Config, Settings};
use crate::sides::Folder;
use crate::toolchain::find;

/// What the report calls the rule, and what judges it.
pub const RULE: (&str, &str) = ("secrets", "betterleaks");

/// The check, and what to keep out of every other one.
pub fn check(
    project: &Project,
    contents: &Contents,
    tracked: &[File],
) -> Result<(Check, Hidden), String> {
    let (rule, tool) = RULE;
    let root = &project.root;
    let program = find(root, tool);
    let version = program
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|program| betterleaks::version(program, root));
    let pinned = pins::BETTERLEAKS.judge(root, tracked, version, rule, tool);
    let mut hidden = Hidden::default();
    let mut ran = None;
    let mut outcome = match (pinned.fix, &contents.main) {
        (Some(fix), _) => Outcome {
            issues: pinned.issues,
            ..Outcome::refused(not_run(pinned.pin), fix, pinned.log)
        },
        (None, Err(why)) => Outcome::no_main(not_run(pinned.pin), why),
        (None, Ok(main)) => {
            let version = pinned.version.clone().unwrap_or_default();
            let sides = Sides {
                project,
                contents,
                main,
                scanner: Scanner {
                    program: program?,
                    version,
                },
            };
            let (outcome, took) = timed(|| sides.judge(pinned.pin, &mut hidden));
            ran = Some(took);
            let files = contents.change.iter().chain(&main.files);
            hidden.spare(files.map(|file| file.name.as_str()));
            outcome?
        }
    };
    outcome.listed.extend(env_files::listed(project, tracked)?);
    let tool = (tool, pinned.version);
    let check = outcome.check(rule, tool, contents.names(), ran);
    Ok((check, hidden))
}

/// What the rule reads as when the scanner did not run to its end.
fn not_run(pin: Pin) -> Status {
    let none = None::<&[Version<Secret>]>;
    secret_status(pin, none, none)
}

struct Sides<'a> {
    project: &'a Project,
    contents: &'a Contents,
    main: &'a Main,
    scanner: Scanner,
}

impl Sides<'_> {
    fn judge(&self, pin: Pin, hidden: &mut Hidden) -> Result<Outcome, String> {
        let folder = Folder::new().map_err(|why| format!("no temporary folder: {why}"))?;
        let mut reader = Reader::open(self.project)?;
        let settings = Settings::read(
            &folder.0,
            &self.scanner,
            &mut reader,
            self.contents,
            self.main,
        );
        let settings = match settings {
            Ok(settings) => settings,
            Err((fix, log)) => return Ok(Outcome::refused(not_run(pin), fix, log)),
        };
        let history = History::read(self.project, self.main)?;
        let mut folders = ScanFolders::new(folder.0.join("contents"));
        let shown = self.lay_out(&mut folders, &mut reader, &history)?;

        let mut unread = BTreeSet::new();
        let mut run = |config: &Config| -> Result<Result<Versions, String>, String> {
            match Run::of(&self.scanner, &folders, config, hidden) {
                Ok(run) => {
                    let holds = |file: &&contents::File| !run.found(file).is_empty();
                    self.hide_files(shown.iter().filter(holds), hidden);
                    unread.extend(run.unread.iter().cloned());
                    run.versions(self.project, self.contents, self.main, &history)
                        .map(Ok)
                }
                Err(log) => Ok(Err(log)),
            }
        };
        let own = run(&settings.own)?;
        let mains = settings.mains.as_ref().map(&mut run).transpose()?;
        let mains = mains.as_ref().unwrap_or(&own);

        let status = secret_status(
            pin,
            own.as_ref().ok().map(|own| &own.all[..]),
            mains.as_ref().ok().map(|mains| &mains.all[..]),
        );
        let commits = history.commits.len();
        let mut outcome = self.outcome(status, &own, mains, commits);
        if let (Status::Pass, Some(cut)) = (status, &history.cut) {
            outcome = Outcome {
                older: outcome.older,
                listed: outcome.listed,
                ..Outcome::refused(not_run(pin), incomplete(cut), String::new())
            };
        }
        outcome.looser = settings.listed.len();
        outcome.listed.extend(settings.listed);
        if !unread.is_empty() {
            let unread: Vec<String> = unread.into_iter().collect();
            outcome.listed.push(Listed {
                saw: format!("betterleaks could not read all: {}", unread.join(", ")),
                write: "look for a secret there yourself, or take the file out".into(),
            });
        }
        Ok(outcome)
    }

    /// Writes every content to scan, and gives those that the other tools read. They read the
    /// working copy, and may quote what only that holds.
    fn lay_out(
        &self,
        folders: &mut ScanFolders,
        reader: &mut Reader,
        history: &History,
    ) -> Result<Vec<contents::File>, String> {
        let mut shown = self.contents.change.clone();
        for file in &self.contents.change {
            let content = reader.read(file)?;
            folders.add(file, &content)?;
            if let Some(content) = reader.unseen(file, &content) {
                let unseen = contents::File {
                    name: file.name.clone(),
                    content: Content::Edited,
                };
                folders.add(&unseen, &content)?;
                shown.push(unseen);
            }
        }
        let in_commits = history.commits.iter().flat_map(|commit| &commit.files);
        let on_main = history.bases.values().flatten();
        for file in on_main.chain(in_commits).chain(&self.contents.staged) {
            if !folders.holds(file) {
                folders.add(file, &reader.read(file)?)?;
            }
        }
        Ok(shown)
    }

    /// Has the report name these files and quote none of them. A tool names a script that moved by
    /// its place on main, and a link by the link.
    fn hide_files<'b>(&self, files: impl Iterator<Item = &'b contents::File>, hidden: &mut Hidden) {
        let path = |file: &contents::File| self.project.root.join(&file.name);
        let mut real = HashSet::new();
        for file in files {
            hidden.add_file(&file.name, &file.name);
            if let Some(old) = self.main.moved.get(&file.name) {
                hidden.add_file(old, &file.name);
            }
            real.extend(path(file).canonicalize().ok());
        }
        let links = self.contents.change.iter();
        let links = links.filter(|file| !real.is_empty() && path(file).is_symlink());
        for link in links {
            if path(link).canonicalize().is_ok_and(|to| real.contains(&to)) {
                hidden.add_file(&link.name, &link.name);
            }
        }
    }

    fn outcome(
        &self,
        status: Status,
        own: &Result<Versions, String>,
        mains: &Result<Versions, String>,
        commits: usize,
    ) -> Outcome {
        let new = own.as_ref().map(new_secrets).unwrap_or_default();
        let mut only_mains = mains.as_ref().map(new_secrets).unwrap_or_default();
        only_mains.retain(|secret| !new.contains(secret));
        let files = self.contents.names();
        let mut outcome = match status {
            Status::Pass => Outcome::new(
                status,
                format!(
                    "tracked files given to betterleaks: {}, and commits: {commits}",
                    files.len()
                ),
            ),
            Status::Fail => fail(status, &new, &only_mains),
            _ => {
                let log = own.as_ref().err().or(mains.as_ref().err());
                let fix = Fix {
                    saw: "betterleaks could not read all of the change".into(),
                    cause: "its settings or a file stopped it, so a secret may be there".into(),
                    write: "mend what the log names, then run dod check again".into(),
                };
                return Outcome::refused(status, fix, log.cloned().unwrap_or_default());
            }
        };
        let faulty = new.iter().chain(&only_mains);
        let faulty = faulty.map(|new| new.secret.finding.file.as_str());
        outcome.counts = Some(counts(&files, faulty));
        outcome.older = own.as_ref().map(older).unwrap_or_default();
        if !outcome.older.is_empty() {
            outcome.listed.push(Listed {
                saw: format!("secrets that main has too: {}", outcome.older.join(", ")),
                write: format!("{REPLACE}, and take it out of the file"),
            });
        }
        outcome
    }
}

/// For a clone whose history ends within the change.
fn incomplete(cut: &str) -> Fix {
    Fix {
        saw: format!(
            "this clone's history is cut off at {}, a commit of the change",
            short(cut)
        ),
        cause: "a commit before it may be missing here, and may hold a secret".into(),
        write: "fetch the whole history, such as by `git fetch --unshallow`, then run dod check \
                again"
            .into(),
    }
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(12)]
}

const REPLACE: &str = "replace the secret where it was issued, since whoever has the code has it";

/// A secret that main lacks, and which version of the change holds it.
struct New<'a> {
    secret: &'a Secret,
    at: &'a At,
}

impl PartialEq for New<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.secret.finding == other.secret.finding && self.place() == other.place()
    }
}

impl New<'_> {
    fn place(&self) -> String {
        format!("{}{}", self.secret.place(), self.version())
    }

    fn version(&self) -> String {
        match self.at {
            At::WorkingCopy => String::new(),
            At::Index => " as staged".into(),
            At::Commit(commit) => format!(" in commit {}", short(commit)),
        }
    }

    fn issue(&self, under: &str, fix: &Fix) -> Issue {
        let (file, line) = self.secret.at();
        let words = format!("{}{}{under}", self.secret.says, self.version());
        Issue {
            line,
            name: Some(self.secret.finding.check.clone()),
            saw: words.clone(),
            ..Issue::of(fix).at(file).says(words)
        }
    }
}

/// One that stands in several versions is named once, where it is now or where it came first.
fn new_secrets(versions: &Versions) -> Vec<New<'_>> {
    let mut all = Vec::new();
    let mut seen = HashSet::new();
    for (version, at) in std::iter::zip(&versions.all, &versions.at) {
        let new = new_findings(&version.found, &version.main);
        let key = |secret: &Secret| (secret.finding.check.clone(), secret.finding.line.clone());
        let unseen = new
            .into_iter()
            .filter(|secret| matches!(at, At::WorkingCopy) || !seen.contains(&key(secret)));
        let unseen: Vec<&Secret> = unseen.collect();
        seen.extend(unseen.iter().map(|secret| key(secret)));
        all.extend(unseen.into_iter().map(|secret| New { secret, at }));
    }
    all
}

/// The secrets of the change as it is that main has too.
fn older(versions: &Versions) -> Vec<String> {
    let change = &versions.all[0];
    let new = new_findings(&change.found, &change.main);
    let is_new = |secret: &Secret| new.iter().any(|new| std::ptr::eq(*new, secret));
    let older = change.found.iter().filter(|secret| !is_new(secret));
    older.map(Secret::place).collect()
}

fn fail(status: Status, new: &[New], only_mains: &[New]) -> Outcome {
    let mains = |new: &New| format!("{} (under main's settings)", new.place());
    let places: Vec<String> = (new.iter().map(New::place))
        .chain(only_mains.iter().map(mains))
        .collect();
    let mut write = format!(
        "{REPLACE}. Then keep it outside the project, and take it out of every commit of the \
         change that holds it, such as by `git rebase -i`"
    );
    if !only_mains.is_empty() {
        write.push_str(". A setting that the change loosens does not count for the change itself");
    }
    let log = new.iter().chain(only_mains);
    let fix = Fix {
        saw: places.join(", "),
        cause: "the change brings what betterleaks takes for a secret".into(),
        write,
    };
    let own = new.iter().map(|new| new.issue("", &fix));
    let mains = only_mains.iter();
    let mains = mains.map(|new| new.issue(" (under main's settings)", &fix));
    Outcome {
        issues: own.chain(mains).collect(),
        log: log
            .map(|new| format!("{}: {}\n", new.place(), new.secret.says))
            .collect(),
        fix: Some(fix),
        ..Outcome::new(status, format!("secrets that main lacks: {}", places.len()))
    }
}
