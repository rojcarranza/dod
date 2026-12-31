//! Reads a layer that runs after the merge from GitHub: the run of its workflow on main's newest
//! commit, and the JUnit reports that this run kept as artifacts.

use std::cmp::Reverse;
use std::io::Read;

use dod_core::{Site, Test};
use rawzip::{CompressionMethod, ZipArchive};
use serde::{Deserialize, Serialize};

use crate::files::Project;
use crate::github::{Answer, Gap, Host, body, encoded, get, unreadable};
use crate::nextest;

/// The most that dod asks for and unpacks of one artifact, which holds text that a test runner
/// wrote.
const MOST_BYTES: u64 = 64 << 20;
/// The most artifacts that GitHub names in one answer.
const MOST_ARTIFACTS: usize = 100;

/// What main's run of a layer's workflow gave.
pub enum Newest {
    /// GitHub did not say.
    Unknown(Gap),
    /// There is no run that counts, and why.
    Missing(String),
    Finished(Finished),
}

pub struct Finished {
    pub commit: String,
    pub passed: bool,
    /// The layer's tests, where the run passed.
    pub tests: Vec<Test>,
    /// Why the run did not pass, or why its reports cannot be read.
    fault: Option<String>,
}

impl Newest {
    pub fn facts(&self) -> dod_core::Newest<'_> {
        match self {
            Self::Unknown(_) => dod_core::Newest::Unknown,
            Self::Missing(_) => dod_core::Newest::Missing,
            Self::Finished(run) => dod_core::Newest::Finished {
                passed: run.passed,
                tests: &run.tests,
            },
        }
    }

    /// What it was, in the words of a report.
    pub fn says(&self, workflow: &str) -> String {
        let run = match self {
            Self::Unknown(gap) => {
                return format!("dod could not read main's run of {workflow}: {}", gap.why);
            }
            Self::Missing(why) => return why.clone(),
            Self::Finished(run) => run,
        };
        let commit = run.commit.get(..12).unwrap_or(&run.commit);
        let of = format!("main's run of {workflow} on commit {commit}");
        let failed = run.tests.iter().filter(|test| !test.passed).count();
        match (&run.fault, run.tests.len()) {
            (Some(fault), _) => format!("{of} {fault}"),
            (_, 0) => format!("{of} kept no artifact with a test of this layer that ran"),
            (_, all) if failed == 0 => format!("{of} passed. Tests that passed: {all}"),
            (_, all) => format!("{of} kept a report of {all} tests, of which {failed} failed"),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Runs {
    workflow_runs: Vec<Run>,
}

#[derive(Serialize, Deserialize)]
struct Run {
    id: u64,
    run_number: u64,
    /// 1, and one more each time that someone starts the same run again.
    run_attempt: u64,
    event: String,
    /// `completed` once it finished.
    status: String,
    conclusion: Option<String>,
    head_sha: String,
    head_branch: Option<String>,
    repository: Repository,
    head_repository: Option<Repository>,
}

/// By its number, since a project keeps that when it gets another name.
#[derive(PartialEq, Serialize, Deserialize)]
struct Repository {
    id: u64,
}

impl Run {
    /// Whether it ran on main itself. A fork may name its own branch main, and a pull request from
    /// it runs under that name.
    fn is_on(&self, branch: &str) -> bool {
        self.head_branch.as_deref() == Some(branch)
            && self.head_repository.as_ref() == Some(&self.repository)
            && !self.event.starts_with("pull_request")
    }

    /// Whether nothing says yet how it ends. A run that someone started again ended before, so it is
    /// not open: while GitHub gives no result of its new try, the old one may be a failure.
    fn is_open(&self) -> bool {
        self.status != "completed" && self.run_attempt == 1
    }

    /// Why it counts as no pass. One that someone started again may have failed before, and a pass
    /// that needs a second try is none, as for a test.
    fn fault(&self) -> Option<String> {
        match self.conclusion.as_deref().unwrap_or_default() {
            "success" if self.run_attempt == 1 => None,
            "success" | "" => Some("was started again, and dod takes a first try alone".into()),
            other => Some(format!("ended as {other}")),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Artifacts {
    total_count: usize,
    artifacts: Vec<Artifact>,
}

#[derive(Serialize, Deserialize)]
struct Artifact {
    id: u64,
    name: String,
    size_in_bytes: u64,
    expired: bool,
}

/// Asks for main's run of a workflow, by its file's name, and for the tests of the layer.
pub fn newest(
    project: &Project,
    host: &Host,
    answers: &mut Vec<Answer>,
    workflow: &str,
    layer: &str,
) -> Newest {
    if host.site == Site::Elsewhere {
        return Newest::Unknown(Gap::new(
            "dod reads such a run on GitHub alone, and this project is on another host",
            &format!("write `gate` for the {layer} layer in the column Runs"),
        ));
    }
    let (repository, branch, main) = match (&host.repository, &host.branch, &host.main) {
        (Some(repository), Some(branch), Ok(main)) => (repository, branch, main.newest()),
        (.., Err(gap)) => return Newest::Unknown(gap.clone()),
        _ => return Newest::Unknown(unreadable()),
    };
    let runs = format!(
        "repos/{repository}/actions/workflows/{workflow}/runs?branch={}&per_page=30",
        encoded(branch)
    );
    let missing = |why| Newest::Missing(format!("{workflow} has no finished run on main{why}"));
    let runs: Runs = match get(answers, &runs) {
        Ok(runs) => runs,
        // GitHub showed main of this project just before, so it is the workflow that is not there.
        Err(gap) if gap.is_missing => return missing(", and GitHub knows no such workflow"),
        Err(gap) => return Newest::Unknown(gap),
    };
    let mut runs = runs.workflow_runs;
    runs.retain(|run| run.is_on(branch));
    runs.sort_by_key(|run| Reverse(run.run_number));
    // Else a workflow that someone took out would pass for ever by its last run.
    if !runs.iter().any(|run| run.head_sha == main) {
        let commit = main.get(..12).unwrap_or(main);
        return Newest::Missing(format!(
            "{workflow} did not run on main's newest commit {commit}"
        ));
    }
    // While that commit is still being tested, the one before it stands. A tag may be named main
    // too, so GitHub's word for the branch is not enough for an older commit.
    runs.retain(|run| !run.is_open());
    let mut commits = runs.iter().map(|run| &run.head_sha);
    let commit = if commits.clone().any(|commit| commit == main) {
        Some(main.to_string())
    } else {
        let line = project.line(main);
        commits.find(|commit| line.contains(commit)).cloned()
    };
    let Some(commit) = commit else {
        return missing(" yet");
    };
    runs.retain(|run| run.head_sha == commit);
    // A workflow may run more than once on one commit, and a later pass is a second try too.
    let counts = runs.iter().position(|run| run.fault().is_some());
    let run = runs.swap_remove(counts.unwrap_or(0));
    let mut finished = Finished {
        fault: run.fault(),
        passed: run.fault().is_none(),
        commit: run.head_sha,
        tests: Vec::new(),
    };
    if finished.passed {
        match tests(repository, run.id, answers, layer) {
            Ok(Ok(tests)) => finished.tests = tests,
            // The gate runs the layer then, so that a change that mends the workflow can pass.
            Ok(Err(fault)) => finished.fault = Some(fault),
            Err(gap) => return Newest::Unknown(gap),
        }
    }
    Newest::Finished(finished)
}

/// The tests in the layer's artifacts of one run. An artifact is the layer's by its name, which is
/// the layer's own or starts with it, as in `end-to-end-macos`. `Err` inside is why they cannot be
/// read.
fn tests(
    repository: &str,
    run: u64,
    answers: &mut Vec<Answer>,
    layer: &str,
) -> Result<Result<Vec<Test>, String>, Gap> {
    let path = format!("repos/{repository}/actions/runs/{run}/artifacts?per_page={MOST_ARTIFACTS}");
    let Artifacts {
        total_count,
        mut artifacts,
    } = get(answers, &path)?;
    if total_count > MOST_ARTIFACTS {
        let fault = format!("kept {total_count} artifacts, and dod reads {MOST_ARTIFACTS} at most");
        return Ok(Err(fault));
    }
    artifacts.retain(|artifact| {
        let rest = artifact.name.strip_prefix(layer);
        !artifact.expired && rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    });
    let mut tests = Vec::new();
    for Artifact {
        id,
        name,
        size_in_bytes,
        ..
    } in artifacts
    {
        if size_in_bytes > MOST_BYTES {
            let most = MOST_BYTES >> 20;
            return Ok(Err(format!(
                "kept an artifact {name} of more than {most} MiB"
            )));
        }
        let path = format!("repos/{repository}/actions/artifacts/{id}/zip");
        let Some(read) = reports(&body(answers, &path)?) else {
            return Ok(Err(format!(
                "kept an artifact {name} with no JUnit report that dod can read"
            )));
        };
        tests.extend(read);
    }
    Ok(Ok(tests))
}

/// The tests of every report in an artifact, or `None` when one of its reports cannot be read.
fn reports(zip: &[u8]) -> Option<Vec<Test>> {
    let archive = ZipArchive::from_slice(zip).ok()?;
    let mut entries = archive.entries();
    let mut left = MOST_BYTES;
    let mut tests = Vec::new();
    while let Some(entry) = entries.next_entry().ok()? {
        if !entry.file_path().as_ref().ends_with(b".xml") {
            continue;
        }
        let packed = archive.get_entry(entry.wayfinder()).ok()?;
        let plain: Box<dyn Read> = match entry.compression_method() {
            CompressionMethod::STORE => Box::new(packed.data()),
            CompressionMethod::DEFLATE => {
                Box::new(flate2::bufread::DeflateDecoder::new(packed.data()))
            }
            _ => return None,
        };
        let mut text = Vec::new();
        // One byte more than what is left shows that there is more.
        let mut plain = packed.verifying_reader(plain).take(left + 1);
        plain.read_to_end(&mut text).ok()?;
        left = left.checked_sub(text.len() as u64)?;
        tests.extend(cases(&String::from_utf8_lossy(&text))?);
    }
    Some(tests)
}

/// The tests that one JUnit report says ran. One that passed only when it ran again failed first.
fn cases(report: &str) -> Option<Vec<Test>> {
    const FAULTS: [&str; 4] = ["failure", "error", "flakyFailure", "flakyError"];
    let report = roxmltree::Document::parse(report).ok()?;
    let cases = report.descendants().filter(|n| n.has_tag_name("testcase"));
    let tests = cases.filter_map(|case| {
        let has = |name| case.children().any(|n| n.has_tag_name(name));
        let suite = case.parent().and_then(|suite| suite.attribute("name"));
        let ran = !has("skipped") && !suite.is_some_and(nextest::is_setup);
        ran.then(|| Test::new(!FAULTS.into_iter().any(has), 0))
    });
    Some(tests.collect())
}
