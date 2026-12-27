//! Joins what the gate gave for one commit on several systems.
//! `proofs/Rules/Join.lean` holds a copy of every function: change both together.

use std::collections::BTreeMap;

use crate::{Changed, Covered, Status, exit_code, rule_status};

/// The systems that the gate has to pass on: main's and the change's together, each once.
pub fn named_systems(mains: &[&str], change: &[&str]) -> Vec<String> {
    let mut named: Vec<String> = Vec::new();
    for system in mains.iter().chain(change) {
        if !named.iter().any(|known| known == system) {
            named.push((*system).into());
        }
    }
    named
}

/// The exit code of the gate on one system. `left` is how many checks wait for the other systems'
/// runs, which none may do where the project names no second system.
pub fn system_code(results: &[Status], left: usize, named: usize) -> u8 {
    if left > 0 && named < 2 {
        1
    } else {
        exit_code(results)
    }
}

/// What the result of one system's run says that it judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemRun<'a> {
    pub system: &'a str,
    pub commit: Option<&'a str>,
    /// The commit of main that the change was judged beside.
    pub main: Option<&'a str>,
    /// Whether this same dod judged every stage of the commit, with no change beside it.
    pub is_whole: bool,
}

impl SystemRun<'_> {
    /// Whether the run was about this commit beside this main, neither of which may be unknown.
    pub fn counts(&self, commit: Option<&str>, main: Option<&str>) -> bool {
        let is_same = |own: Option<&str>, other| own.is_some() && own == other;
        self.is_whole && is_same(self.commit, commit) && is_same(self.main, main)
    }
}

/// Whether every named system ran the gate on this commit. A run that does not count refuses even
/// beside one that does, since nothing says which of the two came last.
pub fn systems_status(
    named: &[&str],
    commit: Option<&str>,
    main: Option<&str>,
    runs: &[SystemRun],
) -> Status {
    let has_run = |system: &&str| runs.iter().any(|run| run.system == *system);
    let all_count = runs.iter().all(|run| run.counts(commit, main));
    if !runs.is_empty() && all_count && named.iter().all(has_run) {
        Status::Pass
    } else {
        Status::NotRun
    }
}

/// The result of one rule over every system. `runs` holds the results of each run's checks of it,
/// with `None` for one that was left to be judged here, and `own` those that were judged here. The
/// rule has to be met in each run by itself, so one that a system only states is not met by another's.
pub fn joined_status(runs: &[Vec<Option<Status>>], own: &[Status]) -> Status {
    let is_left = runs.iter().flatten().any(Option::is_none);
    let mut each = Vec::new();
    for run in runs {
        let judged: Vec<Status> = run.iter().flatten().copied().collect();
        if run.is_empty() || !judged.is_empty() {
            each.push(rule_status(&judged));
        }
    }
    if is_left || !own.is_empty() {
        each.push(rule_status(own));
    }
    let refuses = [Status::Fail, Status::NotRun, Status::Stated];
    let worst = refuses.into_iter().find(|status| each.contains(status));
    worst.unwrap_or_else(|| rule_status(&each))
}

/// The changed lines of one file as every system's run together left them: each line that any of
/// them has, with the most hits that one gave it.
pub fn joined_lines(runs: &[Covered]) -> Covered {
    let mut changed: BTreeMap<usize, Changed> = BTreeMap::new();
    for line in runs.iter().flat_map(|run| &run.changed) {
        let known = changed.entry(line.line).or_insert(*line);
        known.statement = known.statement.or(line.statement);
        known.in_macro_test |= line.in_macro_test;
    }
    let mut joined = Covered {
        changed: changed.into_values().collect(),
        ..Covered::default()
    };
    for (line, times) in runs.iter().flat_map(|run| &run.hits) {
        let most = joined.hits.entry(*line).or_default();
        *most = (*most).max(*times);
    }
    joined
}
