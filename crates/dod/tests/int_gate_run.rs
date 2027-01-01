//! MRG-1 and rule R11: which jobs of dod's own gate end when a newer push cancels their run, and what
//! the required check then says. `Job::runs` stands in for GitHub, as its jobs ended in a run that a
//! newer push cancelled. The script of the check is run as it stands in the workflow.

mod workflow;

use workflow::{Folder, start, step};

const GATE: &str = include_str!("../../../.github/workflows/gate.yml");

/// Each way in which GitHub says that a job ended.
const ENDS: [&str; 4] = ["success", "failure", "cancelled", "skipped"];

struct Job {
    id: &'static str,
    lines: Vec<&'static str>,
}

/// The jobs of the workflow, in the order of the file.
fn jobs() -> Vec<Job> {
    let (_, text) = GATE.split_once("\njobs:\n").unwrap();
    let mut jobs: Vec<Job> = Vec::new();
    for line in text.lines() {
        match line.strip_prefix("  ") {
            Some(name) if !name.starts_with([' ', '#']) => jobs.push(Job {
                id: name.trim_end_matches(':'),
                lines: Vec::new(),
            }),
            _ => jobs.last_mut().unwrap().lines.push(line),
        }
    }
    jobs
}

impl Job {
    fn key(&self, name: &str) -> Option<&'static str> {
        let value = |line: &&'static str| line.strip_prefix("    ")?.strip_prefix(name);
        self.lines.iter().find_map(value)
    }

    fn needs(&self) -> Vec<&'static str> {
        let needs = self.key("needs: ").unwrap_or("").trim_matches(['[', ']']);
        needs.split(", ").filter(|id| !id.is_empty()).collect()
    }

    /// Whether GitHub starts it once the jobs that it needs have ended, and in a cancelled run also
    /// whether it lets it run on.
    fn runs(&self, cancelled: bool, all_passed: bool) -> bool {
        let condition = self.key("if: ").unwrap_or("success()");
        let condition = condition.trim_start_matches("${{").trim_end_matches("}}");
        condition.split("&&").all(|part| match part.trim() {
            "always()" => true,
            "!cancelled()" => !cancelled,
            "success()" => all_passed && !cancelled,
            // What is left asks whose change it is: one of dod's own.
            whose => whose.starts_with("github."),
        })
    }
}

// The older run of pull request 152 held up the newer one, since its job `gate` waited for the Mac and
// had `always()`.
#[test]
fn a_newer_push_ends_the_job_that_waits_for_the_own_mac() {
    let jobs = jobs();
    let asks = |line: &&str| line.contains("scripts/own-mac-result.sh");
    let mut waiting = jobs.iter().filter(|job| job.lines.iter().any(asks));
    let waits = waiting.next().unwrap();
    assert!(waiting.next().is_none());
    for passed in [true, false] {
        // Also where Linux refused, since the comment has to say why.
        assert!(waits.runs(false, passed), "{}", waits.id);
        assert!(!waits.runs(true, passed), "{}", waits.id);
    }
    // The newer run waits for what runs on.
    let on = jobs.iter().filter(|job| job.runs(true, true));
    let on: Vec<&str> = on.map(|job| job.id).collect();
    assert_eq!(on, ["gate"]);
}

// The orders that proofs/tla/R11.skipped.cfg and R11.cancelled.cfg find: someone cancels the run of the
// newest commit, and the check is skipped, which GitHub counts as a success, or passes because no job
// before it failed.
#[test]
fn replay_r11_the_required_check_passes_only_when_every_job_before_it_passed() {
    let jobs = jobs();
    let gate = jobs.iter().find(|job| job.id == "gate").unwrap();
    let after = |job: &Job| job.id == gate.id || job.needs().contains(&gate.id);
    let before = jobs.iter().filter(|job| !after(job)).map(|job| job.id);
    let before: Vec<&str> = before.collect();
    assert_eq!(gate.needs(), before);

    // It is this one step, which gets how each of them ended.
    let steps = gate
        .lines
        .iter()
        .filter(|line| line.starts_with("      - "));
    assert_eq!(steps.count(), 1);
    let ended = "          ENDED: ${{ join(needs.*.result, ' ') }}";
    assert!(gate.lines.contains(&ended), "{:?}", gate.lines);
    let script = step(GATE, "- name: Pass only when every job before");
    let folder = Folder::new("gate-run", "unused", "");
    let passes = |ended: &str| {
        let out = start(&script, &folder.0, &[("ENDED", ended)]);
        out.status.success()
    };

    let mut ways = vec![Vec::new()];
    for _ in &before {
        let longer = |way: &Vec<&'static str>| ENDS.map(|end| [&way[..], &[end]].concat());
        ways = ways.iter().flat_map(longer).collect();
    }
    assert_eq!(ways.len(), 64);
    for way in ways {
        let all_passed = way == ["success"; 3];
        let passes = passes(&way.join(" "));
        for cancelled in [false, true] {
            // GitHub counts a skipped check as a success.
            let counts = !gate.runs(cancelled, all_passed) || passes;
            assert_eq!(counts, all_passed, "{way:?}, cancelled: {cancelled}");
        }
    }
    assert!(!passes(""));
}
