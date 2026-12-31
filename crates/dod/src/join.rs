//! `dod join`: one answer for every system that the gate runs on, from the result file that
//! `dod check` wrote on each. It passes only when each named system judged this commit beside this
//! main and met every rule, and it judges the changed lines once, over all of their runs.

use dod_core::{Pin, Status, SystemRun, exit_code, joined_status, systems_status};

use crate::covered_lines::CoveredLines;
use crate::issues::{self, Issue, and};
use crate::joined::Runs;
use crate::report::{self, Check, CheckEntry, Fix, Report, Run, timed};
use crate::results::ResultFile;
use crate::rule_file::FILE;
use crate::run_jobs::{Missing, Why};
use crate::tested::{TESTED, Tested};
use crate::{coverage, languages, progress, proven_merge, standard};

/// What the results are held against.
pub struct Beside<'a> {
    /// The systems that the gate runs on, or none where the rule file names no system.
    pub named: &'a [String],
    pub commit: Option<&'a str>,
    pub main: &'a Result<String, String>,
    /// The system whose result comes from a computer of the project's own, and from no job.
    pub own: Option<&'a str>,
}

/// The report over every system, and the exit code of the gate. `proven` holds what this run
/// saw of main by itself.
pub fn report(
    beside: &Beside,
    files: Vec<ResultFile>,
    mut run: Run,
    proven: Check,
) -> (Report, u8) {
    progress::on(proven_merge::RULE, "dod");
    let results = results(beside, &files);
    let is_whole = results.status == Status::Pass;
    let main = beside.main.as_deref().ok();
    // One that does not count is an issue of its own, and what it says is no part of the report.
    let reports = files.into_iter().filter_map(|file| file.report.ok());
    let counted = reports.filter(|report| report.run().counts(beside.commit, main));
    let runs = Runs::new(counted.collect());
    // Where this run cannot see main, what the systems ran is no pass of the rule.
    let is_beside_the_point = proven.status == Status::NotRun && is_whole;
    let mut own = vec![proven];
    if !is_beside_the_point {
        own.push(results);
    }
    let mut own_lines = Vec::new();
    for tested in TESTED {
        let left = Left::of(&runs, tested.words.tool);
        if left.lines.is_empty() {
            continue;
        }
        if is_whole && left.is_whole {
            progress::on(coverage::RULE, "dod");
            let check = left.judge(tested);
            own_lines.push(check.status);
            own.push(check);
        } else {
            own_lines.push(Status::NotRun);
        }
    }
    let judged = judged(&runs, &own, &own_lines);
    let statuses: Vec<Status> = judged.iter().map(|(_, status)| *status).collect();
    let code = exit_code(&statuses);
    run.code = code;
    let mut report = Report::new(run, own, None);
    let judged: Vec<(&str, Status)> = judged.iter().map(|(r, status)| (&**r, *status)).collect();
    report.stages = "joined".into();
    report.judge(&judged);
    // Where every system's lines are here, the runs could only say that this one was to come.
    let done = is_whole.then(|| issues::joins(beside.named));
    runs.add_to(&mut report, done.as_deref());
    (report, code)
}

/// The rule of each check in the order of the first result, with what all of them make of it.
fn judged(runs: &Runs, own: &[Check], own_lines: &[Status]) -> Vec<(String, Status)> {
    let mut rules: Vec<String> = Vec::new();
    let checks = runs.reports().flat_map(|report| &report.checks);
    let every = checks.map(|check| check.rule.clone());
    // With no result at all, each rule still reads as not run.
    for rule in every.chain(standard::checked().into_iter().map(|rule| rule.name)) {
        if !rules.contains(&rule) {
            rules.push(rule);
        }
    }
    let of_rule = |rule: String| {
        let runs = runs.reports().map(|report| {
            let checks = report.checks.iter();
            let checks = checks.filter(|check| check.rule == rule);
            checks.map(result).collect()
        });
        let runs: Vec<Vec<Option<Status>>> = runs.collect();
        let own: Vec<Status> = if rule == coverage::RULE {
            own_lines.to_vec()
        } else {
            let own = own.iter().filter(|check| check.rule == rule);
            own.map(|check| check.status).collect()
        };
        let status = joined_status(&runs, &own);
        (rule, status)
    };
    rules.into_iter().map(of_rule).collect()
}

/// `None` for a check that was left to `dod join`. The verdict of a file counts for nothing: only
/// its checks do, and one in words that dod does not write did not run.
fn result(check: &CheckEntry) -> Option<Status> {
    let status = || report::status(&check.result).unwrap_or(Status::NotRun);
    check.lines.is_none().then(status)
}

/// Whether every named system gave a result that counts, in a check that names each that did not.
fn results(beside: &Beside, files: &[ResultFile]) -> Check {
    let main = beside.main.as_deref().ok();
    let named: Vec<&str> = beside.named.iter().map(String::as_str).collect();
    let runs = files.iter().map(|file| match &file.report {
        Ok(report) => report.run(),
        Err(_) => SystemRun {
            system: "",
            commit: None,
            main: None,
            is_whole: false,
        },
    });
    let runs: Vec<SystemRun> = runs.collect();
    let status = systems_status(&named, beside.commit, main, &runs);
    let rule = Check {
        status,
        ..Check::new(proven_merge::RULE, None, "dod")
    };
    if status == Status::Pass {
        let systems = files.iter().filter_map(|file| file.report.as_ref().ok());
        let mut systems: Vec<&str> = systems.map(|report| report.system.as_str()).collect();
        systems.sort_unstable();
        systems.dedup();
        return Check {
            detail: format!("the gate ran on this commit on {}", and(&systems)),
            ..rule
        };
    }
    let mut gone = Vec::new();
    for name in &named {
        if !runs.iter().any(|run| run.system == *name) {
            let fix = match beside.own == Some(*name) {
                true => missing_own(name),
                false => missing(name),
            };
            gone.push((*name, fix));
        }
    }
    if files.is_empty() && named.is_empty() {
        gone.push(("", none()));
    }
    let of_gone = |(system, fix): &(&str, Fix)| Issue {
        missing: Some(Missing {
            system: (*system).into(),
            why: (beside.own == Some(*system)).then_some(Why::OwnComputer),
        }),
        ..Issue::of(fix)
    };
    let mut issues: Vec<Issue> = gone.iter().map(of_gone).collect();
    let mut fixes: Vec<Fix> = gone.into_iter().map(|(_, fix)| fix).collect();
    let faulty = files.iter().zip(&runs);
    let faulty = faulty.filter(|(_, run)| !run.counts(beside.commit, main));
    let faulty: Vec<Fix> = faulty.map(|(file, _)| uncounted(beside, file)).collect();
    issues.extend(faulty.iter().map(Issue::of));
    fixes.extend(faulty);
    let saw: Vec<&str> = fixes.iter().map(|fix| fix.saw.as_str()).collect();
    Check {
        detail: saw.join("; "),
        issues,
        ..rule
    }
}

fn missing(system: &str) -> Fix {
    Fix {
        saw: format!("no result of the gate on {system} was given to dod join"),
        cause: format!(
            "the gate has to pass on each system that `Systems:` names in {FILE}, on main or in \
             the change. A job that was skipped or cancelled, or that ended before dod did, \
             leaves no result"
        ),
        write: format!(
            "open the job for {system}. Run it again where it was cancelled, mend what ended it, \
             and take out any condition that skips it"
        ),
    }
}

fn missing_own(system: &str) -> Fix {
    Fix {
        saw: format!("no result of the gate on {system} came from the project's own computer"),
        cause: format!(
            "the gate has to pass on each system that `Systems:` names in {FILE}, on main or in \
             the change, and no job of this run gives the result for {system}"
        ),
        write: format!(
            "run `dod check --json <file>` for this commit on the project's own computer with \
             {system}, send the file to where the gate takes it from, and run the gate again"
        ),
    }
}

fn none() -> Fix {
    Fix {
        saw: "no result of the gate was given to dod join".into(),
        cause: "a job that was skipped or cancelled, or that ended before dod did, leaves no \
                result"
            .into(),
        write: "open the gate's job. Run it again where it was cancelled, mend what ended it, and \
                give dod join the folder that holds the file that `dod check --json` wrote"
            .into(),
    }
}

/// Why a file does not count.
fn uncounted(beside: &Beside, file: &ResultFile) -> Fix {
    let short = |commit: &str| commit.get(..7).unwrap_or(commit).to_string();
    let differs = |report: &Report| {
        if let Some(lacks) = report.lacks() {
            return lacks;
        }
        match (&report.commit, beside.commit) {
            (Some(judged), Some(commit)) if judged != commit => {
                return format!(
                    "it judged {}, and {} is checked out here",
                    short(judged),
                    short(commit)
                );
            }
            (None, _) | (_, None) => return "it judged no commit".into(),
            _ => {}
        }
        match (&report.main, beside.main) {
            (_, Err(why)) => format!("main was not found here: {why}"),
            (None, _) => "it found no main".into(),
            (Some(judged), Ok(main)) => format!(
                "it judged the change beside main {}, and main is {} here",
                short(judged),
                short(main)
            ),
        }
    };
    let (of, why) = match &file.report {
        Ok(report) => (format!(" of {}", report.system), differs(report)),
        Err(why) => (String::new(), why.clone()),
    };
    Fix {
        saw: format!("the result{of} in {} does not count: {why}", file.name),
        cause: "only a whole run of this same dod, on this commit beside main's newest one, shows \
                that the change passes on that system"
            .into(),
        write: "run the gate again on this commit, and give dod join the results of that run and \
                no other file"
            .into(),
    }
}

/// What the runs left to be judged here, in one language.
struct Left<'a> {
    tool: &'static str,
    checks: Vec<&'a CheckEntry>,
    lines: Vec<&'a CoveredLines>,
    /// Whether every run that has a check of the language noted its lines. Another one says itself
    /// what kept it from that.
    is_whole: bool,
}

impl<'a> Left<'a> {
    fn of(runs: &'a Runs, tool: &'static str) -> Self {
        let checks = runs.reports().flat_map(|report| &report.checks);
        let checks = checks.filter(|check| check.rule == coverage::RULE && check.tool == tool);
        let checks: Vec<&CheckEntry> = checks.collect();
        let lines: Vec<_> = checks.iter().filter_map(|c| c.lines.as_ref()).collect();
        Self {
            tool,
            is_whole: lines.len() == checks.len(),
            checks,
            lines,
        }
    }

    fn judge(&self, tested: &Tested) -> Check {
        let lines = CoveredLines::joined(&self.lines);
        // Nothing has looked for a secret here, so no line is quoted.
        let (outcome, ran) = timed(|| lines.judge(tested, Pin::Matches, "", |_| None));
        let first = self.checks[0];
        let is_aside = outcome.status == Status::DoesNotApply;
        let version = first.tool_version.clone();
        let files = first.files.clone();
        let mut check = outcome.check(coverage::RULE, (self.tool, version), files, Some(ran));
        check.language = (!is_aside).then_some(languages::name(tested.language));
        check
    }
}
