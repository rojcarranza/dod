//! The comment that a run leaves on a pull request, in Markdown, for a person who reads it on GitHub
//! or in a mail. It says what the last report says, and judges nothing.
//!
//! Its rule: it reads Passed exactly when the gate passes, and each issue is listed, counted as left
//! or named as a system that gave no result.

use dod_core::LEAST_PERCENT;

use crate::coverage_words::percent;
use crate::inert::{code, sentence};
use crate::issues::{Issue, and};
use crate::joined::on;
use crate::languages;
use crate::report::{CheckEntry, LanguageShare, Report};
use crate::run_jobs::{Missing, Why};
use crate::view::{View, share};
use crate::{
    asked_for, coverage, exceptions, fixes, format, honest_tests, limits, lint, marked,
    proven_merge, release, rule_file, secrets, tests_run, types,
};

/// What each comment starts with, by which the workflow finds its own.
pub const MARK: &str = "<!-- dod -->";
/// What it says of a rule that the host keeps from being read.
const UNREAD: &str = "dod cannot read it on this host";
/// How many issues it lists.
const MOST: usize = 10;

/// The seven lines, which hold each rule that a program checks once.
const LINES: [(&str, &[&str]); 7] = [
    ("Tests", &[tests_run::RULE, honest_tests::RULE, fixes::RULE]),
    ("Coverage", &[coverage::RULE]),
    (
        "Code",
        &[format::RULE, lint::RULE, types::RULE.name, limits::RULE.0],
    ),
    ("Safety", &[secrets::RULE.0, exceptions::RULE]),
    ("Request", &[asked_for::RULE]),
    ("Project", &[rule_file::RULE, release::RULE]),
    ("Merge", &[proven_merge::RULE]),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Met,
    /// Something to fix keeps it from being met.
    Open,
    Waits,
    /// dod cannot read it on the project's host.
    Unread,
}

struct Comment<'a> {
    report: &'a Report,
    /// Those that gave a result, as a person calls them.
    systems: Vec<String>,
    missing: Vec<&'a Missing>,
    to_fix: Vec<&'a Issue>,
}

/// The comment, or why this report gives none.
pub fn of(report: &Report) -> Result<String, String> {
    if let Some(tag) = &report.tag {
        return Err(format!(
            "the last report is of the release {tag}, and only a change gets a comment: run dod \
             check first"
        ));
    }
    let comment = Comment {
        systems: systems(report),
        missing: report.issues.iter().flat_map(|i| &i.missing).collect(),
        to_fix: report
            .issues
            .iter()
            .filter(|i| i.missing.is_none())
            .collect(),
        report,
    };
    Ok(comment.written())
}

impl Comment<'_> {
    fn written(&self) -> String {
        let mut parts = vec![
            format!("{MARK}\n### {}", self.heading()),
            self.lead().join(" "),
        ];
        parts.extend(self.list());
        parts.push(format!("**Next step:** {}", self.next()));
        let lines = LINES.iter().map(|(name, rules)| {
            let (mark, says) = self.line(rules);
            format!("- {mark} **{name}:** {says}")
        });
        parts.push(lines.collect::<Vec<_>>().join("\n"));
        parts.push(self.foot());
        parts.join("\n\n") + "\n"
    }

    /// Whether nothing is left but what the host keeps from being read.
    fn has_only_unread(&self) -> bool {
        !self.report.not_read.is_empty() && self.report.waiting.is_empty()
    }

    /// `--static` runs no gate, whatever it finds.
    fn passes(&self) -> bool {
        self.report.verdict == "done" && self.report.stages != "static"
    }

    fn heading(&self) -> String {
        if self.passes() {
            let of = self.report.score.of;
            let apply = match self.report.does_not_apply.len() {
                0 => "",
                _ => " that apply",
            };
            return format!("✅ Passed: all {of} rules{apply} on {}", and(&self.systems));
        }
        match self.to_fix.len() {
            0 => format!("⏳ Not finished: {}", self.lacks()),
            left => format!("❌ {left} to fix: {}", self.what()),
        }
    }

    /// What the run did not come to.
    fn lacks(&self) -> String {
        let checks: Vec<String> = self.missing.iter().map(|gone| check_of(gone)).collect();
        let is_one = checks.len() == 1;
        let same = self.missing.first().map(|gone| gone.why);
        let same = same.filter(|why| {
            let kind = |why: &Option<Why>| why.as_ref().map(std::mem::discriminant);
            let mut all = self.missing.iter();
            all.all(|gone| kind(&gone.why) == kind(why))
        });
        let became = match same.flatten() {
            _ if checks.is_empty() => {
                return match self.report.stages.as_str() {
                    "static" => "only the first stage ran",
                    _ if self.has_only_unread() => "dod cannot read every rule on this host",
                    _ => "not every check ran",
                }
                .into();
            }
            Some(Why::NoComputer { .. }) => "never started",
            Some(Why::Skipped) if is_one => "was skipped",
            Some(Why::Skipped) => "were skipped",
            Some(Why::Ended) => "ended before dod did",
            Some(Why::OwnComputer) => return became(self.missing[0]),
            None => "gave no result",
        };
        format!("{} {became}", and(&checks))
    }

    /// What there is to fix, in a few words.
    fn what(&self) -> String {
        if let [issue] = self.to_fix[..] {
            return kind(issue, &self.report.checks).into();
        }
        if self.to_fix.iter().all(|issue| is_failed_test(issue)) {
            return "tests fail".into();
        }
        let has_one = |rules: &[&str]| {
            let mut issues = self.to_fix.iter();
            issues.any(|issue| issue.rules.first().is_some_and(|r| rules.contains(&&**r)))
        };
        let lines = LINES.iter().filter(|(_, rules)| has_one(rules));
        let lines: Vec<String> = lines.map(|(name, _)| name.to_lowercase()).collect();
        and(&lines)
    }

    fn lead(&self) -> Vec<String> {
        if self.passes() {
            return vec!["Nothing to fix, and nothing left to wait for.".into()];
        }
        let mut said = Vec::new();
        if self.to_fix.is_empty() {
            said.push("Nothing to fix so far.".into());
            let whys: Vec<String> = self.missing.iter().map(|gone| became(gone)).collect();
            if whys.is_empty() {
                said.push(match self.report.stages.as_str() {
                    "static" => "The stages after the first one did not run.".into(),
                    _ if self.has_only_unread() => format!(
                        "dod cannot read {} on this host.",
                        and(&self.report.not_read)
                    ),
                    _ => format!(
                        "dod checked this change on {} alone, and other systems count too.",
                        and(&self.systems)
                    ),
                });
            } else {
                let on = match &self.systems[..] {
                    [] => "so dod checked nothing yet".into(),
                    systems => format!("so dod checked this change on {} only", and(systems)),
                };
                said.push(format!("{}, {on}.", capital(&and(&whys))));
            }
            return said;
        }
        let is_one = self.to_fix.len() == 1;
        let are_tests = self.to_fix.iter().all(|issue| is_failed_test(issue));
        let on = and(&self.found_on());
        said.push(if self.lacks_main_alone() {
            "Main moved on after this branch began.".into()
        } else if on.is_empty() {
            "dod can judge nothing more before that.".into()
        } else if are_tests {
            format!("{} on {on}.", if is_one { "It fails" } else { "They fail" })
        } else {
            format!("dod found {} on {on}.", if is_one { "it" } else { "them" })
        });
        said.extend(self.missing.iter().map(|gone| became_too(gone)));
        let waits = |(_, rules): &(&str, &[&str])| self.state(rules) == State::Waits;
        if self.missing.is_empty() && LINES.iter().any(waits) {
            let until = match (are_tests, is_one) {
                (true, true) => "after it wait until it passes",
                (true, false) => "after them wait until they pass",
                (false, true) => "after it wait until it is fixed",
                (false, false) => "after them wait until they are fixed",
            };
            said.push(format!("The checks that come {until}."));
        }
        said
    }

    /// The systems on which there is something to fix.
    fn found_on(&self) -> Vec<String> {
        let found = |system: &&String| {
            let mut issues = self.to_fix.iter();
            issues.any(|i| i.systems.is_empty() || i.systems.iter().any(|on| known(on) == **system))
        };
        self.systems.iter().filter(found).cloned().collect()
    }

    fn lacks_main_alone(&self) -> bool {
        matches!(self.to_fix[..], [issue] if proven_merge::lacked(&issue.saw).is_some())
    }

    fn list(&self) -> Option<String> {
        if self.to_fix.is_empty() {
            return None;
        }
        let shown = self.to_fix.iter().take(MOST).enumerate();
        let shown = shown.map(|(at, issue)| format!("{}. {}", at + 1, item(issue)));
        let mut list = format!("**To fix**\n{}", shown.collect::<Vec<_>>().join("\n"));
        let left = self.to_fix.len().saturating_sub(MOST);
        if left > 0 {
            let stand = if left == 1 { "stands" } else { "stand" };
            list.push_str(&match &self.report.run {
                Some(run) => format!("\n\n{left} more {stand} in the [full report]({run})."),
                None => format!("\n\n{left} more {stand} in the full report: `dod show all`."),
            });
        }
        Some(list)
    }

    fn next(&self) -> String {
        if self.passes() {
            return "review the change. This check no longer blocks the merge.".into();
        }
        let is_own = |gone: &&&Missing| gone.why == Some(Why::OwnComputer);
        let own = self.missing.iter().find(is_own);
        if !self.to_fix.is_empty() {
            let jobs = self.missing.iter().filter(|gone| !is_own(gone));
            let jobs: Vec<String> = jobs.map(|gone| check_of(gone)).collect();
            let too = match jobs.is_empty() {
                true => String::new(),
                false => format!(", {} too", and(&jobs)),
            };
            let by_hand = own.map_or(String::new(), |gone| {
                format!(
                    " The own {} has to check the new commit too.",
                    computer(gone)
                )
            });
            if self.report.on_another_host {
                let them = if self.to_fix.len() == 1 { "it" } else { "them" };
                return format!(
                    "fix {them}, and run `dod report` again. For a coding agent: `dod show handover`."
                );
            }
            if self.lacks_main_alone() {
                return format!("do that and push. Every check then starts again{too}.{by_hand}");
            }
            let them = if self.to_fix.len() == 1 { "it" } else { "them" };
            return format!(
                "fix {them} and push. The checks then start again by themselves{too}.{by_hand} For a \
                 coding agent: run `dod check`, then `dod show handover`."
            );
        }
        if self.missing.is_empty() {
            return match self.report.stages.as_str() {
                "static" => "run `dod check`, which runs every stage.",
                _ if self.has_only_unread() => {
                    "review the change, and see for yourself what dod could not read."
                }
                _ => "give `dod join` the results of every system. The gate's workflow does that.",
            }
            .into();
        }
        let open = match &self.report.run {
            Some(run) => format!("Open [the run]({run})"),
            None => "Open its run on GitHub".into(),
        };
        if let ([gone], Some(_)) = (&self.missing[..], own) {
            return format!(
                "have the own {} check this commit and send its result. {open} and choose \
                 **Re-run failed jobs**. No code has to change.",
                computer(gone)
            );
        }
        let gone: Vec<String> = self.missing.iter().map(|gone| check_of(gone)).collect();
        let gone = and(&gone);
        let is = |kind: fn(&Why) -> bool| {
            let mut all = self.missing.iter();
            all.all(|gone| gone.why.as_ref().is_some_and(kind))
        };
        if is(|why| matches!(why, Why::NoComputer { .. })) {
            format!(
                "run {gone} again. {open} and choose **Re-run failed jobs**. No code has to change."
            )
        } else if is(|why| *why == Why::Skipped) {
            format!(
                "find out what skipped {gone}. {open}, and mend the job that it needs or the \
                 condition that leaves it out."
            )
        } else {
            format!(
                "see what became of {gone}. {open} and read its log. Mend what ended it, or choose \
                 **Re-run failed jobs** where it was cancelled."
            )
        }
    }

    fn state(&self, rules: &[&str]) -> State {
        let states = rules.iter().map(|rule| self.state_of(rule));
        states.fold(State::Met, |worst, state| match (worst, state) {
            (State::Open, _) | (_, State::Open) => State::Open,
            (State::Waits, _) | (_, State::Waits) => State::Waits,
            (State::Unread, _) | (_, State::Unread) => State::Unread,
            _ => State::Met,
        })
    }

    fn state_of(&self, rule: &str) -> State {
        let result = self.result(rule);
        if ["pass", "does not apply"].contains(&result) {
            State::Met
        } else if self.count(rule) > 0 {
            State::Open
        } else if self.report.not_read.iter().any(|unread| unread == rule) {
            State::Unread
        } else {
            State::Waits
        }
    }

    fn result(&self, rule: &str) -> &str {
        let mut rules = self.report.rules.iter();
        rules
            .find(|known| known.rule == rule)
            .map_or("unchecked", |known| &known.result)
    }

    /// How many things keep this rule from being met.
    fn count(&self, rule: &str) -> usize {
        let of_rule = |issue: &&&Issue| issue.rules.iter().any(|known| known == rule);
        self.to_fix.iter().filter(of_rule).count()
    }

    fn checks(&self, rule: &str) -> impl Iterator<Item = &CheckEntry> {
        let checks = self.report.checks.iter();
        checks.filter(move |check| check.rule == rule)
    }

    /// The mark of the worst of these rules, and what the line says of them.
    fn line(&self, rules: &[&str]) -> (&str, String) {
        let state = self.state(rules);
        let mark = match state {
            State::Met => "✅",
            State::Open => "❌",
            State::Waits => "⏳",
            State::Unread => "➖",
        };
        let says = match (rules[0], state) {
            (proven_merge::RULE, _) => self.merge(),
            (tests_run::RULE, State::Met | State::Open) => self.tests(),
            (coverage::RULE, State::Met | State::Open) => self.coverage(),
            (_, State::Open) => self.open(rules),
            (_, State::Unread) => UNREAD.into(),
            (_, State::Waits) => self.waits(rules),
            (format::RULE, State::Met) => self.code_is_fine(rules),
            (asked_for::RULE, State::Met) => self.request(),
            (rule_file::RULE, State::Met) => {
                let mut checks = self.checks(release::RULE);
                let is_none = checks.all(|c| c.result != "pass" || release::is_none(&c.detail));
                let version = match is_none {
                    true => "no new version",
                    false => "the new version has all its parts",
                };
                format!("agent instructions in order, {version}")
            }
            (_, State::Met) => self.safety(),
        };
        (mark, says)
    }

    /// Such as `2 to fix in lint and 1 in types`.
    fn open(&self, rules: &[&str]) -> String {
        let counts = rules.iter().map(|rule| (rule, self.count(rule)));
        let counts = counts.filter(|(_, count)| *count > 0).enumerate();
        let counts: Vec<String> = counts
            .map(|(at, (rule, count))| match at {
                0 => format!("{count} to fix in {rule}"),
                _ => format!("{count} in {rule}"),
            })
            .collect();
        and(&counts)
    }

    fn waits(&self, rules: &[&str]) -> String {
        let mut checks = rules.iter().flat_map(|rule| self.checks(rule));
        // A run has the lines of its own system, and only all of them together are judged.
        let is_left = checks.any(|check| check.lines.is_some());
        let is_of_tests = [coverage::RULE, asked_for::RULE].contains(&rules[0]);
        if self.to_fix.is_empty() || is_left {
            match &self.missing[..] {
                [] if self.report.stages == "static" => "runs with `dod check`".into(),
                [] => "waits for the other systems".into(),
                missing => waits_for(missing),
            }
        } else if is_of_tests && self.state_of(tests_run::RULE) != State::Met {
            "starts once the tests pass".into()
        } else {
            "starts once what stands above is fixed".into()
        }
    }

    fn tests(&self) -> String {
        let (passed, failed) = self.counts();
        let is_met = |rule| self.state_of(rule) == State::Met;
        let mut said = Vec::new();
        if failed > 0 {
            said.push(format!("{failed} failed"));
        }
        if passed > 0 || failed > 0 {
            let on = match failed == 0 && !self.systems.is_empty() {
                true => format!(" on {}", and(&self.systems)),
                false => String::new(),
            };
            said.push(format!("{passed} passed{on}"));
        }
        let mut honest = self.checks(honest_tests::RULE);
        let skips = honest.find_map(|check| honest_tests::skips(&check.detail));
        if let Some(skips) = skips.filter(|_| is_met(honest_tests::RULE)) {
            said.push(match skips {
                0 => "none skipped".into(),
                skips => format!("{skips} skipped with a reason and an end date"),
            });
        }
        if said.is_empty() {
            said.push("this project has none to run".into());
        }
        let rules: &[&str] = match failed {
            0 => LINES[0].1,
            // They are counted above.
            _ => &[honest_tests::RULE, fixes::RULE],
        };
        let open = self.open(rules);
        if !open.is_empty() {
            said.push(open);
        }
        said.join(", ")
    }

    /// The tests that passed and failed in the layers that run tests. Of a command whose systems
    /// differ, the most of any one counts.
    fn counts(&self) -> (usize, usize) {
        type Of<'c> = (&'c str, Option<&'c str>);
        let mut layers: Vec<(Of, usize, usize)> = Vec::new();
        for check in self.checks(tests_run::RULE) {
            let layer = check.layer.as_deref().unwrap_or_default();
            // The one counts rules, the other settings of a model, and the third no test at all.
            if ["static", "model"].contains(&layer) || check.tool == "cargo-semver-checks" {
                continue;
            }
            let of = (layer, check.command.as_deref());
            let (passed, failed) = (
                check.passed.unwrap_or_default(),
                check.failed.unwrap_or_default(),
            );
            match layers.iter_mut().find(|(known, ..)| *known == of) {
                Some((_, most, worst)) => {
                    *most = passed.max(*most);
                    *worst = failed.max(*worst);
                }
                None => layers.push((of, passed, failed)),
            }
        }
        // Each system may have failed another one.
        let named = self.to_fix.iter().filter(|issue| is_failed_test(issue));
        let failed = layers.iter().map(|(.., failed)| failed).sum::<usize>();
        (
            layers.iter().map(|(_, passed, _)| passed).sum(),
            failed.max(named.count()),
        )
    }

    fn coverage(&self) -> String {
        let is_met = self.state_of(coverage::RULE) == State::Met;
        // One language alone may refuse, and the sum of both would hide it.
        let checks = self.checks(coverage::RULE);
        let checks = checks.filter(|check| is_met || check.result == "fail");
        let counts = checks.filter_map(|check| Some((check.passed?, check.failed?)));
        let (ran, not) = counts.fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
        let of = ran + not;
        if of == 0 {
            return match is_met {
                true => "no changed line needs a test".into(),
                false => self.open(&[coverage::RULE]),
            };
        }
        let least = match is_met {
            true => format!("{LEAST_PERCENT}% is enough"),
            false => format!("it needs {LEAST_PERCENT}%"),
        };
        let percent = percent(ran, of);
        format!("a test ran {ran} of {of} changed lines ({percent}), and {least}")
    }

    fn code_is_fine(&self, rules: &[&str]) -> String {
        let apply = rules.iter().filter(|rule| self.result(rule) == "pass");
        let names: Vec<&str> = apply
            .map(|rule| {
                if *rule == limits::RULE.0 {
                    "file sizes"
                } else {
                    rule
                }
            })
            .collect();
        match names.len() {
            0 => "none to check".into(),
            1 => format!("{} is fine", names[0]),
            _ => format!("{} are fine", and(&names)),
        }
    }

    fn safety(&self) -> String {
        let listed = self
            .checks(exceptions::RULE)
            .flat_map(|check| &check.listed);
        match listed.filter(|one| marked::is_named(&one.saw)).count() {
            0 => "no new secret, no new silenced check".into(),
            1 => "no new secret, and 1 silenced check has an issue and an end date".into(),
            named => {
                format!("no new secret, and {named} silenced checks have an issue and an end date")
            }
        }
    }

    fn request(&self) -> String {
        let mut checks = self.checks(asked_for::RULE);
        let points = checks.find_map(|check| asked_for::points(&check.detail));
        let Some((points, issues)) = points else {
            return "each point has a test that passed".into();
        };
        let issues: Vec<String> = issues.iter().map(|issue| format!("#{issue}")).collect();
        let issues = and(&issues);
        match points {
            1 => format!("the 1 point of {issues} has a test that passed"),
            _ => format!("all {points} points of {issues} have a test that passed"),
        }
    }

    fn merge(&self) -> String {
        let saws: Vec<&str> = self.to_fix.iter().map(|issue| &*issue.saw).collect();
        let lacks = saws.iter().any(|saw| proven_merge::lacked(saw).is_some());
        let is_held = |check: &CheckEntry| proven_merge::is_held(&check.detail);
        let mut said = Vec::new();
        if lacks {
            said.push("lacks the newest main".into());
        } else if self.checks(proven_merge::RULE).any(is_held) {
            said.push("holds all of main".into());
        }
        let others = self.count(proven_merge::RULE) - usize::from(lacks);
        if others > 0 {
            said.push(format!("{others} to fix"));
        }
        if !self.missing.is_empty() {
            said.push(waits_for(&self.missing));
        } else if self.state(&[proven_merge::RULE]) == State::Waits {
            said.push(self.waits(&[proven_merge::RULE]));
        } else if self.state(&[proven_merge::RULE]) == State::Unread {
            said.push(match said.is_empty() {
                true => proven_merge::UNKNOWN.into(),
                false => "dod cannot read the rest on this host".into(),
            });
        } else if !self.systems.is_empty() {
            said.push(format!("ran on {}", and(&self.systems)));
        }
        match said.split_last() {
            Some((last, before)) if !before.is_empty() => {
                format!("{}, and {last}", before.join(", "))
            }
            _ => said.concat(),
        }
    }

    fn foot(&self) -> String {
        let report = self.report;
        let mut met = format!("{} of {} rules met", report.score.met, report.score.of);
        if let Some(not) = report.does_not_apply.first() {
            let all = &report.does_not_apply;
            met.push_str(&match all.len() {
                1 => format!(", and {not} does not apply"),
                _ => format!(", and {} do not apply", and(all)),
            });
        }
        met.push('.');
        let in_part = &report.judged_in_part;
        if !report.unjudged.is_empty() || !in_part.is_empty() {
            let judged: Vec<String> = report
                .languages_judged
                .iter()
                .map(|l| sentence(l))
                .collect();
            if self.passes() && !judged.is_empty() {
                met.push_str(&format!(" Done for {}.", and(&judged)));
            }
            let shares = |languages: &[LanguageShare]| {
                let shares = languages.iter().enumerate().map(|(at, one)| {
                    let of = if at == 0 { " of the code" } else { "" };
                    format!("{} ({}%{of})", sentence(&one.language), share(one))
                });
                and(&shares.collect::<Vec<_>>())
            };
            if !in_part.is_empty() {
                let left = languages::UNTESTED;
                let shares = shares(in_part);
                met.push_str(&format!(" Judged in part, without {left}: {shares}."));
            }
            if !report.unjudged.is_empty() {
                met.push_str(&format!(" Not judged: {}.", shares(&report.unjudged)));
            }
        }
        let whole = match &report.run {
            Some(run) => format!("[Full report]({run})"),
            None => "Full report: `dod show all`".into(),
        };
        let view = View {
            report,
            width: None,
        };
        let took: u64 = report.checks.iter().filter_map(|c| c.duration_ms).sum();
        let took = match (took + 30_000) / 60_000 {
            0 => "under a minute".into(),
            minutes => count(minutes, "minute"),
        };
        format!("{met}\n{whole} · {} · checked in {took}", view.judged())
    }
}

/// The systems whose results the report is made of. What else `dod join` writes with no result is
/// its own system.
fn systems(report: &Report) -> Vec<String> {
    let is_own = |check: &CheckEntry| check.rule == proven_merge::RULE;
    if report.stages == "joined" && report.checks.iter().all(is_own) {
        return Vec::new();
    }
    let systems = report.system.split(", ");
    let mut systems: Vec<String> = systems
        .map(|system| known(system.split('-').next().unwrap_or(system)))
        .collect();
    systems.dedup();
    systems
}

fn known(system: &str) -> String {
    match system.split('-').next() {
        Some("linux") => "Linux".into(),
        Some("macos") => "Mac".into(),
        _ => code(system),
    }
}

fn check_of(gone: &Missing) -> String {
    match gone.system.as_str() {
        "" => "the check".into(),
        system => format!("the {} check", known(system)),
    }
}

fn waits_for(missing: &[&Missing]) -> String {
    let names = missing.iter().map(|gone| match gone.system.as_str() {
        "" => "the check".into(),
        "macos" => "the Mac".into(),
        system => known(system),
    });
    format!("waits for {}", and(&names.collect::<Vec<_>>()))
}

fn computer(gone: &Missing) -> String {
    match gone.system.as_str() {
        "macos" => "Mac".into(),
        system => format!("{} computer", known(system)),
    }
}

fn no_computer(gone: &Missing, minutes: u64) -> String {
    let computer = computer(gone);
    let minutes = match minutes {
        0 => "under a minute".into(),
        minutes => count(minutes, "minute"),
    };
    format!("GitHub had no free {computer} for {minutes}")
}

fn became(gone: &Missing) -> String {
    let check = check_of(gone);
    match gone.why {
        Some(Why::NoComputer { minutes }) => no_computer(gone, minutes),
        Some(Why::Skipped) => format!("GitHub skipped {check}"),
        Some(Why::Ended) => format!("{check} ended before dod did"),
        Some(Why::OwnComputer) => format!("no result came from the own {}", computer(gone)),
        None => format!("{check} gave no result"),
    }
}

fn became_too(gone: &Missing) -> String {
    let check = capital(&check_of(gone));
    match gone.why {
        Some(Why::NoComputer { minutes }) => {
            let why = no_computer(gone, minutes);
            format!("{check} also never started, since {why}.")
        }
        Some(Why::Skipped) => format!("{check} was also skipped."),
        Some(Why::Ended) => format!("{check} also ended before dod did."),
        Some(Why::OwnComputer) => format!("No result came from the own {}.", computer(gone)),
        None => format!("{check} also gave no result."),
    }
}

fn is_failed_test(issue: &Issue) -> bool {
    let name = issue.name.as_ref();
    issue.rules.iter().any(|rule| rule == tests_run::RULE)
        && name.is_some_and(|name| words(issue) == format!("{name} failed"))
}

/// What the list says of it, without the names of the systems, which the comment writes as a person
/// calls them.
fn words(issue: &Issue) -> &str {
    let before = on(&issue.systems, "");
    issue.words.strip_prefix(&before).unwrap_or(&issue.words)
}

/// What one thing to fix is, in a few words of dod's own.
fn kind(issue: &Issue, checks: &[CheckEntry]) -> &'static str {
    let rule = issue.rules.first().map_or("", String::as_str);
    if is_failed_test(issue) {
        return "a test fails";
    }
    if proven_merge::lacked(&issue.saw).is_some() {
        return "the branch lacks the newest main";
    }
    // Where the check could not judge, nothing is known to be wrong with the change itself.
    let mut own = checks.iter().filter(|check| check.rule == rule);
    let is_found = own.any(|check| check.result == "fail");
    match rule {
        tests_run::RULE => "a test layer does not pass",
        honest_tests::RULE if is_found => "a test may hide a failure",
        fixes::RULE if is_found => "the change brings no test",
        coverage::RULE if is_found => "too few changed lines have a test",
        format::RULE if is_found => "a file is not formatted",
        lint::RULE if is_found => "the linter found something",
        _ if rule == secrets::RULE.0 && is_found => "the change holds a secret",
        exceptions::RULE if is_found => "a silenced check lacks its reason",
        release::RULE if is_found => "the new version lacks a part",
        asked_for::RULE => "a point of the request is not shown",
        _ if rule == types::RULE.name && is_found => "the code does not build",
        _ if rule == limits::RULE.0 && is_found => "a file goes over a limit",
        rule_file::RULE => "the agent instructions are not in order",
        proven_merge::RULE => "the merge is not proven",
        _ => "a check could not judge",
    }
}

/// One thing to fix: its place, what was found there and what mends it.
fn item(issue: &Issue) -> String {
    if let Some(main) = proven_merge::lacked(&issue.saw) {
        let main = main.get(..7).unwrap_or(main);
        return format!(
            "Bring the branch up to date with main ({}). Two changes that pass alone can fail \
             together.",
            code(main)
        );
    }
    let mut out = String::new();
    let line = issue
        .line
        .map(|line| format!(":{line}"))
        .unwrap_or_default();
    let place = issue.file.iter().map(|file| code(&format!("{file}{line}")));
    let place: String = place.collect();
    if !place.is_empty() {
        out.push_str(&format!("{place}: "));
    }
    out.push_str(&match &issue.name {
        Some(name) if is_failed_test(issue) => format!("the test {} failed", code(name)),
        _ => code(words(issue)),
    });
    if !issue.systems.is_empty() {
        let systems: Vec<String> = issue.systems.iter().map(|system| known(system)).collect();
        out.push_str(&format!(" on {}", and(&systems)));
    }
    out.push('.');
    let again = [
        ", then run `dod check` again",
        ", then run dod check again",
        ", then run dod again",
    ];
    // The next step says so once for all of them.
    let fix = again.iter().find_map(|end| issue.fix.strip_suffix(end));
    let fix = sentence(fix.unwrap_or(&issue.fix));
    if !fix.is_empty() {
        let end = if fix.ends_with(['.', '…']) { "" } else { "." };
        out.push_str(&format!(" {}{end}", capital(&fix)));
    }
    out
}

fn count(number: u64, name: &str) -> String {
    let more = if number == 1 { "" } else { "s" };
    format!("{number} {name}{more}")
}

fn capital(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

#[cfg(test)]
mod tests;
