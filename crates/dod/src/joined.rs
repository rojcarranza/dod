//! What the reports of several systems say together: each thing once, and what only some of them
//! say beside the names of those.

use serde::Serialize;

use crate::issues::{self, Issue, and};
use crate::report::{CheckEntry, Listed, Report};
use crate::standard;

/// The reports that count.
pub struct Runs {
    runs: Vec<Report>,
    /// What each is called: its system, in full where another run is of the same one.
    names: Vec<String>,
}

/// Which check it is, whatever it gave: its rule, its layer with the command, and its tool.
type Place = (String, Option<String>, Option<String>, String);

fn place(check: &CheckEntry) -> Place {
    (
        check.rule.clone(),
        check.layer.clone(),
        check.command.clone(),
        check.tool.clone(),
    )
}

impl Runs {
    pub fn new(runs: Vec<Report>) -> Self {
        let names = runs.iter().map(|report| {
            let is_same = |other: &&Report| other.os() == report.os();
            let is_only = runs.iter().filter(is_same).count() == 1;
            if is_only { report.os() } else { &report.system }
        });
        Self {
            names: names.map(String::from).collect(),
            runs,
        }
    }

    pub fn reports(&self) -> impl Iterator<Item = &Report> {
        self.runs.iter()
    }

    /// Each thing that the runs gave, once, with the names of those that gave it, or none where all
    /// did. Two things are one when they have the same `key`.
    fn once<T, K: Serialize>(
        &self,
        of: impl Fn(&Report) -> Vec<T>,
        key: impl Fn(&T) -> K,
    ) -> Vec<(T, Vec<String>)> {
        let mut all: Vec<(T, String, Vec<usize>)> = Vec::new();
        for (run, report) in self.runs.iter().enumerate() {
            for thing in of(report) {
                let key = written(&key(&thing));
                let mut known = all.iter_mut();
                // One run may say the same of two things.
                match known.find(|(_, known, by)| *known == key && !by.contains(&run)) {
                    Some((_, _, by)) => by.push(run),
                    None => all.push((thing, key, vec![run])),
                }
            }
        }
        let all = all.into_iter().map(|(thing, _, by)| {
            let some = by.iter().filter(|_| by.len() < self.runs.len());
            let mut names: Vec<String> = some.map(|run| self.names[*run].clone()).collect();
            names.dedup();
            (thing, names)
        });
        all.collect()
    }

    /// Puts what the runs gave beside what the report holds, which was judged over all of them.
    /// `done` is what they waited for and no longer do.
    pub fn add_to(&self, report: &mut Report, done: Option<&str>) {
        let Some(first) = self.runs.first() else {
            report.waiting = vec![issues::others(standard::checked().len() - 1)];
            return;
        };
        let rules: Vec<String> = first
            .checks
            .iter()
            .map(|check| check.rule.clone())
            .collect();
        let at = |name: &str| rules.iter().position(|rule| rule == name);
        report.checks = self.checks(std::mem::take(&mut report.checks));
        report.checks.sort_by_key(|check| at(&check.rule));
        report.issues = self.issues(std::mem::take(&mut report.issues), &report.left);
        report.issues.sort_by_key(|issue| at(&issue.rules[0]));
        for (at, issue) in report.issues.iter_mut().enumerate() {
            issue.number = at + 1;
        }
        let waiting = |run: &Report| {
            let waiting = run.waiting.iter();
            waiting
                .filter(|wait| Some(wait.as_str()) != done)
                .cloned()
                .collect()
        };
        let waiting = self.once(waiting, String::clone).into_iter();
        report.waiting = waiting.map(|(wait, names)| on(&names, &wait)).collect();

        report.not_read.extend(self.all(|run| &run.not_read));
        report.not_read.sort_unstable();
        report.not_read.dedup();
        report.not_read.retain(|rule| report.left.contains(rule));

        report.system = self.all(|run| std::slice::from_ref(&run.system)).join(", ");
        report.languages_judged = self.all(|run| &run.languages_judged);
        report.unjudged.clone_from(&first.unjudged);
        report.judged_in_part.clone_from(&first.judged_in_part);
        for issue in self.runs.iter().flat_map(|run| &run.github_issues) {
            if !report.github_issues.contains(issue) {
                report.github_issues.push(issue.clone());
            }
        }
    }

    /// The names that any run gives, each once and in order.
    fn all<'a>(&'a self, of: impl Fn(&'a Report) -> &'a [String]) -> Vec<String> {
        let mut all: Vec<String> = self.runs.iter().flat_map(of).cloned().collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    fn checks(&self, own: Vec<CheckEntry>) -> Vec<CheckEntry> {
        // What a run left is no news once it was judged here.
        let judged: Vec<Place> = own.iter().map(place).collect();
        let is_judged =
            |check: &CheckEntry| check.lines.is_some() && judged.contains(&place(check));
        let of = |run: &Report| -> Vec<CheckEntry> {
            let checks = run.checks.iter();
            checks.filter(|check| !is_judged(check)).cloned().collect()
        };
        // Not by its times, nor by what it lists, which may be of one system alone.
        let key = |check: &CheckEntry| CheckEntry {
            started_ms: None,
            duration_ms: None,
            listed: Vec::new(),
            ..check.clone()
        };
        let known: Vec<String> = own.iter().map(|own| written(&key(own))).collect();
        let listed = |run: &Report| -> Vec<(Place, Listed)> {
            let of_check = |check: CheckEntry| {
                let place = place(&check);
                let listed = check.listed.into_iter();
                listed.map(move |listed| (place.clone(), listed))
            };
            of(run).into_iter().flat_map(of_check).collect()
        };
        let listed = self.once(listed, Clone::clone);
        let given = self.once(of, key);
        let mut all = own;
        for (check, systems) in given {
            if !known.contains(&written(&key(&check))) {
                all.push(CheckEntry {
                    listed: Vec::new(),
                    systems,
                    ..check
                });
            }
        }
        for ((at, mut listed), names) in listed {
            if let Some(check) = all.iter_mut().find(|check| place(check) == at) {
                listed.saw = on(&names, &listed.saw);
                if !check.listed.contains(&listed) {
                    check.listed.push(listed);
                }
            }
        }
        // One system may not have come to a layer, so its check of it names no tool.
        let layer = |check: &CheckEntry| (check.rule.clone(), check.layer.clone());
        let layers: Vec<_> = all.iter().map(layer).collect();
        all.sort_by_key(|check| layers.iter().position(|known| *known == layer(check)));
        all
    }

    /// Those that keep one of the rules in `left` from being met.
    fn issues(&self, own: Vec<Issue>, left: &[String]) -> Vec<Issue> {
        let of = |run: &Report| {
            let issues = run.issues.iter().map(|issue| {
                let rules = issue.rules.iter().filter(|rule| left.contains(rule));
                Issue {
                    number: 0,
                    rules: rules.cloned().collect(),
                    // Only this run knows which system it lacks, and a job that ran the change's
                    // code wrote the other reports.
                    missing: None,
                    ..issue.clone()
                }
            });
            issues.filter(|issue| !issue.rules.is_empty()).collect()
        };
        let mut all = own;
        for (issue, names) in self.once(of, Issue::clone) {
            let is_same = |own: &Issue| {
                Issue {
                    number: 0,
                    ..own.clone()
                } == issue
            };
            if !all.iter().any(is_same) {
                all.push(Issue {
                    words: on(&names, &issue.words),
                    saw: on(&names, &issue.saw),
                    systems: names,
                    ..issue
                });
            }
        }
        all
    }
}

fn written(key: &impl Serialize) -> String {
    serde_json::to_string(key).expect("a report has only text keys")
}

/// Such as `on macos: no test ran`, or the words alone where no system is named.
pub fn on(names: &[String], words: &str) -> String {
    match names {
        [] => words.into(),
        names => format!("on {}: {words}", and(names)),
    }
}
