//! One run's data, written as JSON for a machine. `view` writes it as text for a person.

use std::collections::BTreeMap;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use dod_core::{Age, Site, Status, done, rule_status, score, system_code};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::covered_lines::CoveredLines;
use crate::github::Answer;
use crate::issues::{self, Issue, Wait};
use crate::proven_merge::Standing;
use crate::{languages, standard};

const LEAVES_OUT: &str = "https://github.com/rojcarranza/dod/blob/main/docs/pass-leaves-out.md";

/// Why a rule refuses, and what mends it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fix {
    pub saw: String,
    pub cause: String,
    pub write: String,
}

/// Named in the report, and no reason to refuse.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub saw: String,
    pub write: String,
}

/// One check as it was gathered and judged.
pub struct Check {
    pub rule: &'static str,
    /// The test layer that a check of Tests run is about.
    pub layer: Option<&'static str>,
    /// The command it is about, where the layer has more than one.
    pub command: Option<String>,
    /// `None` for a rule that is about no language.
    pub language: Option<&'static str>,
    pub status: Status,
    pub detail: String,
    pub tool: &'static str,
    pub tool_version: Option<String>,
    /// The files the check is about, whether or not the tool was started.
    pub files: Vec<String>,
    /// `None` when the tool was not started, or its output does not say.
    pub counts: Option<(usize, usize)>,
    /// When the tool was started, in Unix milliseconds, and for how long it ran.
    pub ran: Option<(u64, u64)>,
    /// How many answers the host gave to a check that reads those and no files.
    pub answers: Option<usize>,
    pub log: String,
    pub fix: Option<Fix>,
    /// What there is to fix, where the check tells one thing from another.
    pub issues: Vec<Issue>,
    /// Why there is nothing to fix here, though the check refuses.
    pub waits: Option<Wait>,
    pub listed: Vec<Listed>,
    /// How many of those are settings that are looser than the tool's own.
    pub looser: usize,
    /// Findings that main has too, each with its place in the change.
    pub older_findings: Vec<String>,
    /// The changed lines that wait for `dod join`.
    pub lines: Option<CoveredLines>,
}

impl Check {
    /// A check that says nothing yet, and so counts as not run.
    pub fn new(rule: &'static str, language: Option<&'static str>, tool: &'static str) -> Self {
        Self {
            rule,
            layer: None,
            command: None,
            language,
            status: Status::NotRun,
            detail: String::new(),
            tool,
            tool_version: (tool == "dod").then(|| env!("CARGO_PKG_VERSION").into()),
            files: Vec::new(),
            counts: None,
            ran: None,
            answers: None,
            log: String::new(),
            fix: None,
            issues: Vec::new(),
            waits: None,
            listed: Vec::new(),
            looser: 0,
            older_findings: Vec::new(),
            lines: None,
        }
    }

    /// A check that was not started, because something stopped the run before it.
    pub fn stopped(
        rule: &'static str,
        language: Option<&'static str>,
        tool: &'static str,
        why: &Fix,
    ) -> Self {
        Self {
            waits: Some(Wait::Stopped),
            ..Self::refused(rule, language, tool, why)
        }
    }

    /// The one that says what stopped the run.
    pub fn refused(
        rule: &'static str,
        language: Option<&'static str>,
        tool: &'static str,
        why: &Fix,
    ) -> Self {
        let fix = why.clone();
        Self {
            detail: fix.saw.clone(),
            fix: Some(fix),
            ..Self::new(rule, language, tool)
        }
    }
}

/// Does the work, and says when it began, in Unix milliseconds, and for how long it ran.
pub fn timed<T>(work: impl FnOnce() -> T) -> (T, (u64, u64)) {
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    let timer = Instant::now();
    let done = work();
    (done, (started, timer.elapsed().as_millis() as u64))
}

/// The result of each rule that was checked, in the order of its first check.
pub fn results<'c>(checks: impl IntoIterator<Item = &'c Check>) -> Vec<(&'static str, Status)> {
    let mut rules: Vec<(&str, Vec<Status>)> = Vec::new();
    for check in checks {
        match rules.iter_mut().find(|(rule, _)| *rule == check.rule) {
            Some((_, statuses)) => statuses.push(check.status),
            None => rules.push((check.rule, vec![check.status])),
        }
    }
    let rules = rules.into_iter();
    rules
        .map(|(rule, statuses)| (rule, rule_status(&statuses)))
        .collect()
}

/// What the gate counts: one result for each rule, but for the checks that wait for `dod join`.
pub fn code(checks: &[Check]) -> u8 {
    let systems = |check: &Check| match &check.waits {
        Some(Wait::Join(systems)) => Some(systems.len()),
        _ => None,
    };
    let judged = results(checks.iter().filter(|check| systems(check).is_none()));
    let judged: Vec<Status> = judged.iter().map(|(_, status)| *status).collect();
    let left: Vec<usize> = checks.iter().filter_map(systems).collect();
    let named = left.iter().min().copied().unwrap_or_default();
    system_code(&judged, left.len(), named)
}

/// What a run knows beside its checks.
pub struct Run {
    pub commit: Option<String>,
    /// The commit of main that the change is judged beside.
    pub main: Option<String>,
    pub uncommitted: bool,
    pub lines: BTreeMap<String, u64>,
    pub standing: Standing,
    /// What was asked of the host, and what came back.
    pub answers: Vec<Answer>,
    pub github_issues: Vec<GithubIssue>,
    /// Where the project is.
    pub site: Site,
    /// Whether `--static` asked for no more than the first stage.
    pub only_static: bool,
    /// The exit code of a gate that holds what was asked for.
    pub code: u8,
}

#[derive(Serialize, Deserialize)]
pub struct Report {
    pub dod: String,
    pub newest_release: NewestRelease,
    pub system: String,
    pub commit: Option<String>,
    pub main: Option<String>,
    pub uncommitted: bool,
    /// `static` for a run of the first stage alone, which is no gate, and `joined` for what
    /// `dod join` made of the runs on several systems.
    pub stages: String,
    pub checks: Vec<CheckEntry>,
    pub rules: Vec<Rule>,
    pub verdict: String,
    pub left: Vec<String>,
    pub score: ScoreEntry,
    pub does_not_apply: Vec<String>,
    pub languages_judged: Vec<String>,
    pub unjudged: Vec<LanguageShare>,
    /// The languages whose code is judged and whose tests, skips, silenced checks and coverage are
    /// not.
    #[serde(default)]
    pub judged_in_part: Vec<LanguageShare>,
    pub rules_for_agents: Vec<String>,
    pub leaves_out: String,
    /// What the host answered, by the checksum of each answer.
    pub answers: Vec<Answer>,
    /// The issues on GitHub that the change names.
    pub github_issues: Vec<GithubIssue>,
    /// Each thing to fix, once.
    pub issues: Vec<Issue>,
    /// What the rules wait for that are not met and have nothing to fix yet.
    pub waiting: Vec<String>,
    /// The rules that dod cannot read on the project's host, which leave nothing to fix.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_read: Vec<String>,
    /// Whether the project is on another host than GitHub, where Git names main and no rule on
    /// issues or on merges can be met.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_another_host: bool,
    /// The page of the run of GitHub Actions that `dod join` is part of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The tag that `dod release` judged, which judges one rule and gives no verdict on the rest.
    #[serde(skip)]
    pub tag: Option<String>,
    #[serde(skip)]
    pub last_line: String,
}

/// An issue may be edited after a commit named it, so the report says which text was judged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubIssue {
    pub number: u64,
    /// `None` where dod could not read the text.
    pub text_sha256: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct NewestRelease {
    /// `newest`, `older` or `unknown`, for the dod that wrote this report.
    pub this_dod: String,
    /// `None` when no release is known.
    pub tag: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CheckEntry {
    pub rule: String,
    pub layer: Option<String>,
    /// The command it is about, where the layer has more than one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub language: Option<String>,
    pub result: String,
    pub detail: String,
    pub tool: String,
    pub tool_version: Option<String>,
    pub files: Vec<String>,
    pub passed: Option<usize>,
    pub failed: Option<usize>,
    pub started_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub answers: Option<usize>,
    pub log: String,
    pub log_sha256: String,
    pub fix: Option<Fix>,
    pub listed: Vec<Listed>,
    pub older_findings: Vec<String>,
    /// The changed lines that this run left to `dod join`, which judges those of every system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<CoveredLines>,
    /// The systems whose runs gave this, in a report of `dod join` where not all of them did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Rule {
    pub rule: String,
    /// `unchecked` for a rule this dod does not check, which the verdict and score leave out.
    pub result: String,
    pub asks: String,
    pub met_when: String,
}

#[derive(Default, Serialize, Deserialize)]
pub struct ScoreEntry {
    pub met: usize,
    pub of: usize,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LanguageShare {
    pub language: String,
    pub lines: u64,
    /// Of the non-blank lines of all tracked code.
    pub share_percent: u64,
}

/// The status that a report wrote in words.
pub fn status(result: &str) -> Option<Status> {
    let all = [
        Status::Pass,
        Status::Fail,
        Status::DoesNotApply,
        Status::NotRun,
        Status::Stated,
    ];
    all.into_iter().find(|status| word(*status) == result)
}

fn word(status: Status) -> &'static str {
    match status {
        Status::Pass => "pass",
        Status::Fail => "fail",
        Status::DoesNotApply => "does not apply",
        Status::NotRun => "not run",
        Status::Stated => "stated",
    }
}

impl Report {
    pub fn new(run: Run, checks: Vec<Check>, tag: Option<&str>) -> Self {
        let judged = results(&checks);
        let is_left = checks.iter().any(|check| check.lines.is_some());

        let total: u64 = run.lines.values().sum();
        let mut judged_languages: Vec<String> = checks
            .iter()
            .filter(|c| !c.files.is_empty())
            .filter_map(|c| c.language)
            .filter(|language| !languages::is_in_part(language))
            .map(String::from)
            .collect();
        judged_languages.sort_unstable();
        judged_languages.dedup();
        let shares = |is_one: &dyn Fn(&str) -> bool| {
            let of = run.lines.iter().filter(|(language, _)| is_one(language));
            of.map(|(language, lines)| LanguageShare {
                language: language.clone(),
                lines: *lines,
                share_percent: (lines * 100 + total / 2)
                    .checked_div(total)
                    .unwrap_or_default(),
            })
            .collect()
        };
        let is_judged = |language: &str| checks.iter().any(|c| c.language == Some(language));
        let unjudged = shares(&|language| !is_judged(language));
        let judged_in_part =
            shares(&|language| is_judged(language) && languages::is_in_part(language));

        let mut report = Self {
            dod: env!("CARGO_PKG_VERSION").into(),
            newest_release: NewestRelease {
                this_dod: match run.standing.age {
                    Age::Newest => "newest",
                    Age::Older => "older",
                    Age::Unknown => "unknown",
                }
                .into(),
                tag: run.standing.newest,
            },
            system: system(),
            commit: run.commit,
            main: run.main,
            uncommitted: run.uncommitted,
            stages: if run.only_static { "static" } else { "all" }.into(),
            verdict: String::new(),
            left: Vec::new(),
            score: ScoreEntry::default(),
            does_not_apply: Vec::new(),
            languages_judged: judged_languages,
            unjudged,
            judged_in_part,
            rules: Vec::new(),
            issues: issues::all(&checks),
            waiting: issues::waiting(&checks),
            not_read: issues::not_read(&checks),
            on_another_host: run.site == Site::Elsewhere,
            run: None,
            checks: checks.into_iter().map(entry).collect(),
            rules_for_agents: standard::rules_for_agents()
                .into_iter()
                .map(|rule| rule.name)
                .collect(),
            leaves_out: LEAVES_OUT.into(),
            answers: run.answers,
            github_issues: run.github_issues,
            tag: tag.map(String::from),
            last_line: match run.code {
                0 if run.only_static => "the first stage passes. The gate is `dod check`",
                0 if is_left => "this system passes. The gate is `dod join`, over every system",
                0 => "pass",
                _ => "refused",
            }
            .into(),
        };
        report.judge(&judged);
        report
    }

    /// Sets all that follows from the result of each rule.
    pub fn judge(&mut self, judged: &[(&str, Status)]) {
        let results: Vec<Status> = judged.iter().map(|(_, status)| *status).collect();
        let named = |keep: fn(Status) -> bool| {
            let kept = judged.iter().filter(|(_, status)| keep(*status));
            kept.map(|(rule, _)| rule.to_string()).collect()
        };
        let score = score(&results);
        self.verdict = if done(&results) { "done" } else { "not done" }.into();
        self.left = named(|status| !done(&[status]));
        self.score = ScoreEntry {
            met: score.met,
            of: score.of,
        };
        self.does_not_apply = named(|status| status == Status::DoesNotApply);
        let rules = standard::rules().into_iter().map(|rule| Rule {
            result: judged
                .iter()
                .find(|(judged, _)| *judged == rule.name)
                .map_or("unchecked", |(_, status)| word(*status))
                .into(),
            rule: rule.name,
            asks: rule.asks.into(),
            met_when: rule.met_when.into(),
        });
        self.rules = rules.collect();
    }

    pub fn json(&self) -> String {
        let mut json = serde_json::to_string_pretty(self).expect("the report has only text keys");
        json.push('\n');
        json
    }
}

fn system() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// The SHA-256 of some bytes, in hexadecimal.
pub fn checksum(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn entry(check: Check) -> CheckEntry {
    let log_sha256 = checksum(check.log.as_bytes());
    CheckEntry {
        rule: check.rule.into(),
        layer: check.layer.map(String::from),
        command: check.command,
        language: check.language.map(String::from),
        result: word(check.status).into(),
        detail: check.detail,
        tool: check.tool.into(),
        tool_version: check.tool_version,
        files: check.files,
        passed: check.counts.map(|(passed, _)| passed),
        failed: check.counts.map(|(_, failed)| failed),
        started_ms: check.ran.map(|(started, _)| started),
        duration_ms: check.ran.map(|(_, took)| took),
        answers: check.answers,
        log: check.log,
        log_sha256,
        fix: check.fix,
        listed: check.listed,
        older_findings: check.older_findings,
        lines: check.lines,
        systems: Vec::new(),
    }
}
