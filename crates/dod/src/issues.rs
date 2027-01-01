//! What there is to fix: one issue for each thing, whichever checks it keeps from passing, and
//! what the rules that have none of their own wait for.

use dod_core::{Status, done};
use serde::{Deserialize, Serialize};

use crate::report::{Check, Fix, results};
use crate::run_jobs::Missing;
use crate::{coverage, tests_run};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    /// Its place in the list, counted from 1.
    pub number: usize,
    /// The rules that it keeps from being met. The list shows it under the first.
    pub rules: Vec<String>,
    /// From the project's root.
    pub file: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    /// What the tool calls it, such as `clippy::ptr_arg`, or the name of a test.
    pub name: Option<String>,
    /// The tool's own words, on one line.
    pub words: String,
    pub saw: String,
    /// What the tool quotes: code, a difference, or what a test printed.
    pub code: String,
    pub cause: String,
    pub fix: String,
    /// The systems that gave it, in a report of `dod join` where not all of them did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<String>,
    /// The system that gave no result, where that is all there is to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<Missing>,
}

impl Issue {
    pub fn of(fix: &Fix) -> Self {
        Self {
            words: fix.saw.clone(),
            saw: fix.saw.clone(),
            cause: fix.cause.clone(),
            fix: fix.write.clone(),
            ..Self::default()
        }
    }

    pub fn at(self, file: impl Into<String>) -> Self {
        Self {
            file: Some(file.into()),
            ..self
        }
    }

    /// The words for its line in the list, where what was seen names the place again.
    pub fn says(self, words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            ..self
        }
    }

    /// Such as `src/parse.rs:4:20`, or nothing for one that stands in no file.
    pub fn place(&self) -> String {
        let mut place = self.file.clone().unwrap_or_default();
        for number in [self.line, self.column].into_iter().flatten() {
            place.push_str(&format!(":{number}"));
        }
        place
    }

    pub fn texts(&mut self) -> impl Iterator<Item = &mut String> {
        let named = self.file.iter_mut().chain(&mut self.name);
        named.chain([
            &mut self.words,
            &mut self.saw,
            &mut self.code,
            &mut self.cause,
            &mut self.fix,
        ])
    }

    /// Whether it is one thing with another, such as a pin that two rules need. Two findings may
    /// say the same of two lines.
    fn is(&self, other: &Self) -> bool {
        let same = |a: &Self, b: &Self| (&a.file, &a.name, &a.saw) == (&b.file, &b.name, &b.saw);
        self.line.is_none() && other.line.is_none() && same(self, other)
    }
}

/// Why a check has nothing of its own to fix, though its rule is not met.
#[derive(Clone, PartialEq, Eq)]
pub enum Wait {
    /// Something stopped the run before it.
    Stopped,
    /// `--static` asks for no more than the first stage.
    Gate,
    /// GitHub refused an answer that every verdict needs.
    Answer,
    /// What has to pass first.
    Stage(Vec<String>),
    /// The runs on these systems, which `dod join` judges together.
    Join(Vec<String>),
    /// Nothing: dod cannot read the rule on the project's host.
    Host,
}

/// Whether a check is one of those that keep its rule from being met.
fn refuses(check: &Check, rule: Status) -> bool {
    !done(&[rule])
        && (check.status == rule || matches!(check.status, Status::Fail | Status::NotRun))
}

/// Every issue, in the order of the list. A check that refuses and names no issue is one itself,
/// so that no rule is refused without a line.
pub fn all(checks: &[Check]) -> Vec<Issue> {
    let mut issues: Vec<Issue> = Vec::new();
    for (rule, status) in results(checks) {
        let of_rule = checks.iter().filter(|check| check.rule == rule);
        for check in of_rule.filter(|check| refuses(check, status) && check.waits.is_none()) {
            let own = match &check.issues[..] {
                [] => vec![itself(check)],
                own => own.to_vec(),
            };
            for mut issue in own {
                if let Some(known) = issues.iter_mut().find(|known| known.is(&issue)) {
                    if !known.rules.iter().any(|known| known == rule) {
                        known.rules.push(rule.into());
                    }
                    // Two tools of one release each say how to install it with themselves.
                    if !known.fix.contains(&issue.fix) {
                        known.fix.push_str(&format!("; {}", issue.fix));
                    }
                } else {
                    issue.rules = vec![rule.into()];
                    issue.number = issues.len() + 1;
                    issues.push(issue);
                }
            }
        }
    }
    issues
}

fn itself(check: &Check) -> Issue {
    let issue = match &check.fix {
        Some(fix) => Issue::of(fix),
        None => Issue {
            words: check.detail.clone(),
            saw: check.detail.clone(),
            ..Issue::default()
        },
    };
    Issue {
        code: check.log.clone(),
        ..issue
    }
}

/// The checks that have nothing to fix though their rule is not met, each with why.
fn waits(checks: &[Check]) -> Vec<(&Check, &Wait)> {
    let rules = results(checks);
    let waits = checks.iter().filter_map(|check| {
        let (_, status) = rules.iter().find(|(rule, _)| *rule == check.rule)?;
        let wait = check.waits.as_ref()?;
        refuses(check, *status).then_some((check, wait))
    });
    waits.collect()
}

/// The rules that dod cannot read on the project's host. No fix of the project's can meet one, so
/// none is an issue, and none is waited for.
pub fn not_read(checks: &[Check]) -> Vec<String> {
    let unread = waits(checks).into_iter();
    let unread = unread.filter(|(_, wait)| **wait == Wait::Host);
    let mut rules: Vec<String> = unread.map(|(check, _)| check.rule.into()).collect();
    rules.dedup();
    rules
}

/// What the rules wait for that are not met, in a sentence for each.
pub fn waiting(checks: &[Check]) -> Vec<String> {
    let mut waits = waits(checks);
    waits.retain(|(_, wait)| **wait != Wait::Host);
    if waits.is_empty() {
        return Vec::new();
    }
    let stopped = waits.iter().filter(|(_, wait)| **wait == Wait::Stopped);
    let mut stopped: Vec<&str> = stopped.map(|(check, _)| check.rule).collect();
    stopped.dedup();
    if !stopped.is_empty() {
        return vec![others(stopped.len())];
    }
    if waits.iter().any(|(_, wait)| **wait == Wait::Gate) {
        return vec!["the stages after the first run with dod check".into()];
    }
    if waits.iter().any(|(_, wait)| **wait == Wait::Answer) {
        return vec!["the stages after the first start once GitHub answers".into()];
    }
    let mut layers = Vec::new();
    let mut tests: Option<&[String]> = None;
    let mut others: Vec<(&str, &[String])> = Vec::new();
    let mut joined = None;
    for (check, wait) in waits {
        let before = match wait {
            Wait::Stage(before) => before,
            Wait::Join(systems) => {
                joined = Some(joins(systems));
                continue;
            }
            Wait::Stopped | Wait::Gate | Wait::Answer | Wait::Host => continue,
        };
        if check.rule == tests_run::RULE {
            tests = Some(before);
            // The static layer says again what the rules before it did.
            layers.extend(check.layer.filter(|layer| *layer != "static"));
        } else {
            others.push((check.rule, before));
        }
    }
    // A library's contract and a program's are one layer to who reads this.
    layers.dedup();
    let mut out = Vec::new();
    if let Some(left) = tests {
        if layers.is_empty() || layers.contains(&"unit") {
            let mut rules = vec![tests_run::RULE];
            let too = others.extract_if(.., |(_, before)| *before == left);
            rules.extend(too.map(|(rule, _)| rule));
            out.push(start(&rules, left));
        } else {
            out.push(format!("{} tests start {}", and(&layers), once(left)));
        }
    }
    while let Some((_, left)) = others.first().copied() {
        let same = others.extract_if(.., |(_, before)| *before == left);
        let rules: Vec<&str> = same.map(|(rule, _)| rule).collect();
        out.push(start(&rules, left));
    }
    out.extend(joined);
    out
}

/// What waits for the one thing that stopped a run, in words.
pub fn others(rules: usize) -> String {
    format!("the other {rules} rules start once that is fixed")
}

/// What waits for the other systems' runs, in words.
pub fn joins(systems: &[String]) -> String {
    format!(
        "{} is judged by dod join, over the runs on {} together",
        coverage::RULE,
        and(systems)
    )
}

fn start(rules: &[&str], left: &[String]) -> String {
    let starts = if rules.len() == 1 { "starts" } else { "start" };
    format!("{} {starts} {}", and(rules), once(left))
}

/// What has to be met first, in words.
fn once(left: &[String]) -> String {
    let of_layer = |name: &String| {
        let layer = name.strip_prefix("the ")?.strip_suffix(" layer")?;
        Some(layer.to_string())
    };
    let layers: Option<Vec<String>> = left.iter().map(of_layer).collect();
    match layers {
        Some(layers) => format!("once the {} tests pass", and(&layers)),
        None => {
            let are = if left.len() == 1 { "is" } else { "are" };
            format!("once {} {are} met", and(left))
        }
    }
}

pub fn and<T: AsRef<str>>(names: &[T]) -> String {
    joined(names, "and")
}

/// The same, for names of which one is enough.
pub fn or<T: AsRef<str>>(names: &[T]) -> String {
    joined(names, "or")
}

fn joined<T: AsRef<str>>(names: &[T], word: &str) -> String {
    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    match names.split_last() {
        Some((last, before)) if !before.is_empty() => {
            format!("{} {word} {last}", before.join(", "))
        }
        _ => names.concat(),
    }
}

#[cfg(test)]
pub mod tests {
    use std::collections::BTreeMap;

    use dod_core::Site;

    use super::*;
    use crate::proven_merge::Standing;
    use crate::report::{Report, Run};
    use crate::terminal::Line;
    use crate::view::View;

    const STATUSES: [Status; 5] = [
        Status::Pass,
        Status::Fail,
        Status::NotRun,
        Status::DoesNotApply,
        Status::Stated,
    ];

    /// What a check names beside its status.
    #[derive(Clone, Copy)]
    pub enum Names {
        Nothing,
        /// This many issues of its own.
        Own(usize),
        /// A pin that other checks may name too.
        Pin,
        Stage,
        Stopped,
        Gate,
        Join,
        /// A rule that dod cannot read on the project's host.
        Host,
        /// A system that gave `dod join` no result.
        Missing(&'static str),
    }

    pub fn check(at: usize, rule: &'static str, status: Status, names: Names) -> Check {
        let fix = |saw: String| Fix {
            saw,
            cause: "main lacks it".into(),
            write: "mend it".into(),
        };
        let mut check = Check {
            status,
            detail: format!("detail {at}"),
            ..Check::new(rule, None, "dod")
        };
        match names {
            Names::Nothing => {}
            Names::Own(count) => {
                let own = (0..count).map(|own| {
                    let issue = Issue::of(&fix(format!("own {at} {own}")));
                    issue.at(format!("src/{at}.rs"))
                });
                check.issues = own.collect();
            }
            Names::Pin => check.issues = vec![Issue::of(&fix("no pin".into()))],
            Names::Stage => check.waits = Some(Wait::Stage(vec!["format".into()])),
            Names::Stopped => check.waits = Some(Wait::Stopped),
            Names::Gate => check.waits = Some(Wait::Gate),
            Names::Host => check.waits = Some(Wait::Host),
            Names::Join => check.waits = Some(Wait::Join(vec!["linux".into(), "macos".into()])),
            Names::Missing(system) => {
                let missing = Missing {
                    system: system.into(),
                    why: None,
                };
                check.issues = vec![Issue {
                    missing: Some(missing),
                    ..Issue::of(&fix(format!("no result of {system}")))
                }];
            }
        }
        check
    }

    fn lines(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|line| line.text(false)).collect()
    }

    pub fn report(checks: Vec<Check>) -> Report {
        let run = Run {
            commit: None,
            main: None,
            uncommitted: false,
            lines: BTreeMap::new(),
            standing: Standing::of(&Ok(None)),
            answers: Vec::new(),
            github_issues: Vec::new(),
            site: Site::GitHub,
            only_static: false,
            code: 0,
        };
        Report::new(run, checks, None)
    }

    /// Fails where the report of these checks breaks the rule.
    fn agree(checks: Vec<Check>, case: &str) {
        let waits: Vec<(&str, bool)> = checks
            .iter()
            .map(|check| (check.rule, check.waits.is_some()))
            .collect();
        let report = report(checks);
        let has_none =
            report.issues.is_empty() && report.waiting.is_empty() && report.not_read.is_empty();
        assert_eq!(report.verdict == "done", has_none, "{case}");
        for rule in &report.left {
            let is_listed = report.issues.iter().any(|issue| issue.rules.contains(rule));
            let waits = waits.iter().any(|(other, waits)| other == rule && *waits);
            assert!(is_listed || waits, "{rule} is left with no reason, {case}");
        }
        let view = View {
            report: &report,
            width: None,
        };
        let list = lines(&view.numbered());
        let numbered = list.iter().filter_map(|line| {
            let (number, words) = line.strip_prefix("   ")?.split_once("  ")?;
            Some((number.parse::<usize>().ok()?, words))
        });
        let numbered: Vec<(usize, &str)> = numbered.collect();
        assert_eq!(numbered.len(), report.issues.len(), "{case}");
        for (at, (number, line)) in numbered.into_iter().enumerate() {
            assert_eq!(number, at + 1, "{case}");
            let opened = view.show(&number.to_string()).ok().expect("it opens");
            let opened = lines(&opened);
            let saw = opened.iter().find_map(|line| line.strip_prefix("  saw: "));
            let saw = saw.expect("it says what was seen");
            assert!(
                line.ends_with(saw),
                "{number} opens {saw:?} and not {line:?}, {case}"
            );
        }
    }

    /// Fails where the hand-over of these checks breaks the rule.
    fn hands_over(checks: Vec<Check>, case: &str) {
        let report = report(checks);
        let view = View {
            report: &report,
            width: None,
        };
        let text = lines(&view.handover());
        let agents = "rules for agents, not checked, and they hold all the same:";
        let at = |heading: &str| {
            let mut places = (0..text.len()).filter(|at| text[*at] == heading);
            let place = places
                .next()
                .unwrap_or_else(|| panic!("no {heading}, {case}"));
            assert_eq!(places.next(), None, "{heading} stands twice, {case}");
            place
        };
        let (agents, never) = (at(agents), at("what an agent never does:"));
        assert!(agents < never, "{case}");
        let nevers = &text[never + 1..];
        assert!(!nevers.is_empty(), "the never list is empty, {case}");
        for line in nevers {
            assert!(
                line.starts_with("  - Never "),
                "{line:?} comes last, {case}"
            );
        }

        let of = format!(" of {}  ", report.issues.len());
        let heads = (0..text.len()).filter(|at| text[*at].contains(&of));
        let heads: Vec<usize> = heads.collect();
        assert_eq!(heads.len(), report.issues.len(), "{case}");
        let ends = heads.iter().skip(1).chain([&agents]);
        for ((issue, start), end) in report.issues.iter().zip(&heads).zip(ends) {
            let gap = &text[*start..*end];
            let number = format!("{}{of}{}", issue.number, issue.rules.join(", "));
            assert!(gap[0].starts_with(&number), "{:?}, {case}", gap[0]);
            assert!(
                gap.contains(&format!("  saw: {}", issue.saw)),
                "{gap:?}, {case}"
            );
            let done = gap.iter().filter(|line| line.starts_with("  done when: "));
            let done: Vec<&String> = done.collect();
            assert_eq!(
                done,
                ["  done when: `dod check --static` no longer lists it"],
                "{case}"
            );
        }
    }

    /// Runs one, two and three checks of two rules, with each status, and each thing that a check
    /// can name.
    pub fn every_case(holds: fn(Vec<Check>, &str)) {
        let all = [
            Names::Nothing,
            Names::Own(1),
            Names::Own(2),
            Names::Pin,
            Names::Stage,
            Names::Stopped,
            Names::Gate,
            Names::Join,
            Names::Host,
            Names::Missing("linux"),
            Names::Missing("macos"),
        ];
        let kinds = |names: &[Names]| -> Vec<(Status, usize)> {
            let of = |status| (0..names.len()).map(move |name| (status, name));
            STATUSES.into_iter().flat_map(of).collect()
        };
        let rules = ["format", "lint"];
        let mut cases = 0;
        for one in kinds(&all) {
            holds(
                vec![check(0, rules[0], one.0, all[one.1])],
                &format!("{one:?}"),
            );
            cases += 1;
            for two in kinds(&all) {
                for rule in rules {
                    let case = format!("{one:?}, {two:?} of {rule}");
                    let checks = vec![
                        check(0, rules[0], one.0, all[one.1]),
                        check(1, rule, two.0, all[two.1]),
                    ];
                    holds(checks, &case);
                    cases += 1;
                }
            }
        }
        let few = [Names::Nothing, Names::Own(1), Names::Pin, Names::Stage];
        for one in kinds(&few) {
            for two in kinds(&few) {
                for three in kinds(&few) {
                    let case = format!("{one:?}, {two:?}, {three:?}");
                    let checks = vec![
                        check(0, rules[0], one.0, few[one.1]),
                        check(1, rules[1], two.0, few[two.1]),
                        check(2, rules[1], three.0, few[three.1]),
                    ];
                    holds(checks, &case);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 55 + 55 * 55 * 2 + 20 * 20 * 20);
    }

    // The build plan's row 38: the verdict reads not done exactly when the list has a line or a
    // rule waits, and each number opens the line that carries it.
    #[test]
    fn the_verdict_the_list_and_each_number_agree() {
        every_case(agree);
    }

    // RPT-2 and the build plan's row 19: each gap stands in the hand-over once, in the list's order
    // and under its number, with a command that shows it is done, and the never list ends it.
    #[test]
    fn rpt_2_each_gap_is_handed_over_once_and_the_never_list_ends_it() {
        every_case(hands_over);
    }
}
