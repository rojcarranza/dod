//! Why a system gave no result: what GitHub's own record says of the jobs of this run. It is asked
//! only where `dod join` lacks a system, and it changes no verdict.

use dod_core::date;
use serde::{Deserialize, Serialize};

use crate::github::{self, Answer};
use crate::report::Report;

/// A system that the gate has to pass on and that gave `dod join` nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Missing {
    /// As the rule file names it, or nothing where it names no system.
    pub system: String,
    /// `None` where GitHub did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// No computer took the job in this many minutes.
    NoComputer { minutes: u64 },
    /// A condition left the job out, or one that it needs did not pass.
    Skipped,
    /// The job started, and ended before dod wrote its result.
    Ended,
    /// No job was to give it: whoever ran `dod join` said that a computer of the project's own does.
    OwnComputer,
}

#[derive(Serialize, Deserialize)]
struct Jobs {
    jobs: Vec<Job>,
}

#[derive(Serialize, Deserialize)]
struct Job {
    name: String,
    conclusion: Option<String>,
    created_at: Option<String>,
    completed_at: Option<String>,
    /// 0 or `null` for a job that no computer took.
    runner_id: Option<u64>,
}

/// The run of GitHub Actions that this dod is part of.
struct RunOfActions {
    server: String,
    repository: String,
    id: String,
}

impl RunOfActions {
    fn here() -> Option<Self> {
        let var = |name: &str| std::env::var(name).ok();
        let run = Self {
            server: var("GITHUB_SERVER_URL")?,
            repository: var("GITHUB_REPOSITORY")?,
            id: var("GITHUB_RUN_ID")?,
        };
        // They become an address in a comment.
        let is_plain = |text: &str, more: &[u8]| {
            let letter = |b: u8| b.is_ascii_alphanumeric() || more.contains(&b);
            !text.is_empty() && text.bytes().all(letter)
        };
        let server = run.server.strip_prefix("https://")?;
        let is_address = is_plain(server, b".-:")
            && is_plain(&run.repository, b"._-/")
            && is_plain(&run.id, b"");
        is_address.then_some(run)
    }

    fn page(&self) -> String {
        let Self {
            server,
            repository,
            id,
        } = self;
        format!("{server}/{repository}/actions/runs/{id}")
    }

    fn jobs(&self, answers: &mut Vec<Answer>) -> Vec<Job> {
        let Self { repository, id, .. } = self;
        let path = format!("repos/{repository}/actions/runs/{id}/jobs?filter=latest&per_page=100");
        let jobs = github::get(answers, &path);
        jobs.map_or(Vec::new(), |jobs: Jobs| jobs.jobs)
    }
}

/// Puts the page of the run in the report, and beside each missing system why it is.
pub fn explain(report: &mut Report) {
    let Some(run) = RunOfActions::here() else {
        return;
    };
    report.run = Some(run.page());
    let missing = report.issues.iter_mut();
    let mut missing: Vec<&mut Missing> = missing
        .filter_map(|issue| issue.missing.as_mut())
        .filter(|missing| !missing.system.is_empty() && missing.why.is_none())
        .collect();
    if missing.is_empty() {
        return;
    }
    let jobs = run.jobs(&mut report.answers);
    for missing in &mut missing {
        missing.why = why(&jobs, &missing.system);
    }
}

/// What kept every job of this system that did not succeed from a result, or `None` where they
/// differ, since the record does not say which of them was to give it.
fn why(jobs: &[Job], system: &str) -> Option<Why> {
    let names = |job: &&Job| {
        let mut words = job.name.split(|c: char| !c.is_ascii_alphanumeric());
        words.any(|word| word.eq_ignore_ascii_case(system))
    };
    let mut own: Vec<&Job> = jobs.iter().filter(names).collect();
    if own.is_empty() {
        // GitHub fills in the name of a job of a matrix only once it starts it.
        own = jobs.iter().filter(|job| job.name.contains("${{")).collect();
    }
    let own = own.into_iter();
    let own = own.filter(|job| job.conclusion.as_deref() != Some("success"));
    let whys: Vec<Why> = own.map(Job::why).collect::<Option<_>>()?;
    let kind = |why: &Why| std::mem::discriminant(why);
    let first = whys.first().map(kind)?;
    // Each waited on its own, and the longest says how long there was no computer.
    let longest = whys.iter().max_by_key(|why| match why {
        Why::NoComputer { minutes } => *minutes,
        _ => 0,
    });
    longest
        .filter(|_| whys.iter().all(|why| kind(why) == first))
        .copied()
}

impl Job {
    fn why(&self) -> Option<Why> {
        let conclusion = self.conclusion.as_deref()?;
        if conclusion == "skipped" {
            return Some(Why::Skipped);
        }
        if self.runner_id.unwrap_or_default() != 0 {
            return Some(Why::Ended);
        }
        // One that GitHub refused to start fails at once, and waited for no computer.
        if conclusion != "cancelled" {
            return None;
        }
        let took = seconds(self.completed_at.as_deref()?)?
            .checked_sub(seconds(self.created_at.as_deref()?)?)?;
        Some(Why::NoComputer { minutes: took / 60 })
    }
}

/// The seconds of a time as GitHub writes it, such as `2026-12-29T19:35:12Z`.
fn seconds(time: &str) -> Option<u64> {
    let (day, clock) = time.strip_suffix('Z')?.split_once('T')?;
    let parts = clock.split(':').map(|part| part.parse::<u64>().ok());
    let parts: Vec<u64> = parts.collect::<Option<_>>()?;
    let [hours, minutes, seconds] = parts[..] else {
        return None;
    };
    Some(date(day)? * 86_400 + hours * 3_600 + minutes * 60 + seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What GitHub answered on Dec 29, 2026 of a run that got no Mac, with the parts that dod reads.
    const JOBS: &str = include_str!("../tests/github/run-jobs.json");

    fn jobs(edit: impl Fn(&mut Job)) -> Vec<Job> {
        let Jobs { mut jobs } = serde_json::from_str(JOBS).unwrap();
        jobs.iter_mut().for_each(edit);
        jobs
    }

    fn mac(edit: impl Fn(&mut Job)) -> Option<Why> {
        let is_mac = |job: &mut Job| job.name == "new dod on macos";
        why(
            &jobs(|job| {
                if is_mac(job) {
                    edit(job);
                }
            }),
            "macos",
        )
    }

    // RPT-5: the comment says why from GitHub's own record, and nothing where that says nothing.
    #[test]
    fn rpt_5_the_record_of_the_jobs_says_why_a_system_gave_nothing() {
        let waited = Some(Why::NoComputer { minutes: 25 });
        assert_eq!(mac(|_| {}), waited);
        // GitHub fills in the name of a job of a matrix only once it starts it.
        assert_eq!(
            mac(|job| job.name = "new dod on ${{ matrix.system }}".into()),
            waited
        );
        assert_eq!(
            mac(|job| job.conclusion = Some("skipped".into())),
            Some(Why::Skipped)
        );
        for conclusion in ["failure", "cancelled", "timed_out"] {
            let ended = mac(|job| {
                job.conclusion = Some(conclusion.into());
                job.runner_id = Some(1_000_007_636);
            });
            assert_eq!(ended, Some(Why::Ended), "{conclusion}");
        }
        // It was refused a start, still runs, says no time, or passed and lost its result.
        assert_eq!(mac(|job| job.conclusion = Some("failure".into())), None);
        assert_eq!(mac(|job| job.conclusion = None), None);
        assert_eq!(mac(|job| job.completed_at = Some("today".into())), None);
        assert_eq!(mac(|job| job.conclusion = Some("success".into())), None);
        assert_eq!(why(&jobs(|_| {}), "windows"), None);
        assert_eq!(why(&[], "macos"), None);
    }

    #[test]
    fn rpt_5_two_jobs_of_a_system_count_only_where_they_tell_the_same() {
        let two = |edit: fn(&mut Job)| {
            let mut all = jobs(|_| {});
            let more = jobs(|_| {}).into_iter();
            let mut more: Vec<Job> = more.filter(|job| job.name.ends_with("macos")).collect();
            more.iter_mut().for_each(edit);
            all.extend(more);
            why(&all, "macos")
        };
        let longer = two(|job| job.completed_at = Some("2026-12-30T00:05:12Z".into()));
        assert_eq!(longer, Some(Why::NoComputer { minutes: 270 }));
        assert_eq!(two(|job| job.conclusion = Some("skipped".into())), None);
    }
}
