//! What the checks have in common: what one gives, and for those of code when they are set aside,
//! the pins and the two sides.

use dod_core::{File, Language, Pin, Status, ToolRun, tool_status};

use crate::issues::Issue;
use crate::report::{Check, Fix, Listed, timed};
use crate::sides::Sides;
use crate::{languages, pins, progress};

/// The code in one language, gathered once for all of its checks.
pub struct Code<'a, T> {
    pub language: Language,
    /// Every tracked file, for the checks to judge whether they apply.
    pub tracked: &'a [File],
    pub files: Vec<String>,
    pub sides: &'a Sides,
    pub tools: T,
}

impl<'a, T> Code<'a, T> {
    /// `None` when no tracked file is in the language, so that no tool is needed.
    pub fn gather(
        language: Language,
        tracked: &'a [File],
        sides: &'a Sides,
        tools: impl FnOnce(&[String]) -> Result<T, String>,
    ) -> Result<Option<Self>, String> {
        let files = languages::only(language, tracked);
        if files.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            language,
            tracked,
            tools: tools(&files)?,
            files,
            sides,
        }))
    }

    pub fn status(&self, pin: Pin, run: Option<ToolRun>) -> Status {
        tool_status(self.language, self.tracked, pin, run)
    }

    /// Why a rule is not run when another tool that it takes is not the pinned one.
    pub fn unpinned(
        &self,
        pinned: &pins::Pinned,
        version: Result<String, String>,
        rule: &str,
        tool: &str,
    ) -> Option<Outcome> {
        let root = &self.sides.change.tree.root;
        let state = pinned.judge(root, self.tracked, version, rule, tool);
        let fix = state.fix?;
        Some(Outcome {
            issues: state.issues,
            ..Outcome::refused(self.status(state.pin, None), fix, state.log)
        })
    }

    /// For a check that compares with main, when main could not be found.
    pub fn no_main(&self, pin: Pin, why: &str) -> Outcome {
        Outcome::no_main(self.status(pin, None), why)
    }
}

/// One check of a rule: a tool on the code in one language.
pub struct Rule<T> {
    pub name: &'static str,
    pub language: Language,
    pub tool: &'static str,
    pub pinned: &'static pins::Pinned<'static>,
    /// The version of the tool that would run, or what it said in place of one.
    pub version: fn(&Code<T>) -> Result<String, String>,
    pub looser: fn(&Code<T>) -> Vec<Listed>,
    /// Runs the tool, which happens only when it is the pinned one.
    pub judge: fn(&Code<T>, Pin) -> Outcome,
}

/// Why a rule that compares with main cannot be judged, when main could not be found.
pub fn no_main(why: &str) -> Fix {
    Fix {
        saw: format!("main was not found: {why}"),
        cause: "the settings and the findings of the change are judged beside main's".into(),
        write: "fetch the branch main with its history, such as by `git fetch --unshallow` \
                in a shallow clone, then run dod check again"
            .into(),
    }
}

/// What a tool that ran gave.
pub struct Outcome {
    pub status: Status,
    pub detail: String,
    /// The files it read, where that is known.
    pub files: Option<Vec<String>>,
    pub counts: Option<(usize, usize)>,
    pub log: String,
    pub fix: Option<Fix>,
    /// What there is to fix. A refusal with none here is one by itself.
    pub issues: Vec<Issue>,
    pub listed: Vec<Listed>,
    /// How many of those are settings that are looser than the tool's own.
    pub looser: usize,
    pub older: Vec<String>,
    /// The version of a tool that the pinned one starts.
    pub version: Option<String>,
}

impl Outcome {
    pub fn new(status: Status, detail: String) -> Self {
        Self {
            status,
            detail,
            files: None,
            counts: None,
            log: String::new(),
            fix: None,
            issues: Vec::new(),
            listed: Vec::new(),
            looser: 0,
            older: Vec::new(),
            version: None,
        }
    }

    /// One that says no more in its first line than what its fix saw.
    pub fn refused(status: Status, fix: Fix, log: String) -> Self {
        Self {
            log,
            fix: Some(fix.clone()),
            ..Self::new(status, fix.saw)
        }
    }

    /// Gives a stop another cause. A stop for a pin holds its issue already, and that is what a reader
    /// sees, so the issue takes it too.
    pub fn because(mut self, cause: &str) -> Self {
        if let Some(fix) = &mut self.fix {
            fix.cause = cause.into();
        }
        for issue in &mut self.issues {
            issue.cause = cause.into();
        }
        self
    }

    /// For a rule that compares with main, when main could not be found.
    pub fn no_main(status: Status, why: &str) -> Self {
        Self::refused(status, no_main(why), String::new())
    }

    /// The entry of a rule that is about no language. `files` are those it was given.
    pub fn check(
        self,
        rule: &'static str,
        (tool, version): (&'static str, Option<String>),
        files: Vec<String>,
        ran: Option<(u64, u64)>,
    ) -> Check {
        Check {
            status: self.status,
            detail: self.detail,
            tool_version: version,
            files: self.files.unwrap_or(files),
            counts: self.counts,
            ran,
            log: self.log,
            fix: self.fix,
            issues: self.issues,
            listed: self.listed,
            looser: self.looser,
            older_findings: self.older,
            ..Check::new(rule, None, tool)
        }
    }
}

impl<T> Rule<T> {
    /// `code` is `None` when no tracked file is in the check's language. Nothing is judged when
    /// something has to `stop` the run.
    pub fn check(&self, tracked: &[File], code: Option<&Code<T>>, stop: Option<&Fix>) -> Check {
        let language = languages::name(self.language);
        if let Some(why) = stop {
            return Check::stopped(self.name, Some(language), self.tool, why);
        }
        let mut check = Check {
            status: tool_status(self.language, tracked, Pin::Absent, None),
            detail: format!("no {language} file is tracked"),
            ..Check::new(self.name, Some(language), self.tool)
        };
        let Some(code) = code else {
            return check;
        };
        check.files = code.files.clone();
        check.listed = (self.looser)(code);
        check.looser = check.listed.len();

        let root = &code.sides.change.tree.root;
        progress::on(self.name, self.tool);
        let state = self
            .pinned
            .judge(root, tracked, (self.version)(code), self.name, self.tool);
        let log = if let Some(fix) = state.fix {
            check.status = code.status(state.pin, None);
            check.detail = fix.saw.clone();
            check.fix = Some(fix);
            check.issues.extend(state.issues);
            check.tool_version = state.version;
            state.log
        } else {
            check.tool_version = state.version;
            let (outcome, ran) = timed(|| (self.judge)(code, state.pin));
            check.status = outcome.status;
            check.detail = outcome.detail;
            check.files = outcome.files.unwrap_or(check.files);
            check.counts = outcome.counts;
            check.ran = Some(ran);
            check.fix = outcome.fix;
            check.issues = outcome.issues;
            check.listed.extend(outcome.listed);
            check.older_findings = outcome.older;
            check.tool_version = outcome.version.or(check.tool_version);
            outcome.log
        };
        check.log = code.sides.plain(&log);
        code.sides.plain_issues(&mut check.issues);
        check
    }
}

/// How many of the files hold none of the faults, and how many hold one.
pub fn counts<'a>(files: &[String], faulty: impl Iterator<Item = &'a str>) -> (usize, usize) {
    let faulty: std::collections::HashSet<&str> = faulty
        .filter(|file| files.iter().any(|name| name == file))
        .collect();
    (files.len() - faulty.len(), faulty.len())
}
