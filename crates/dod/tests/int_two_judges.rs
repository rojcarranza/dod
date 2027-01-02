//! Piece 24 of the build plan: `scripts/two-judges.sh`, by which the change's own build of dod and
//! dod's last release both judge each change to dod (OPN-2). One build stands in for the two here,
//! and the results that each is given tell their verdicts apart.

mod asks;
mod common;
mod json;
mod kept;
mod models;
mod scripts;
mod shell_tools;

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use common::*;
use json::{check_of, with_json};
use kept::{as_on, gate_on, kept, on_systems};
use scripts::scripts_beside;
use serde_json::Value;
use shell_tools::BATS_LAYERS;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/two-judges.sh");
const ALONE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scripts/documents-alone.sh"
);
const BLOCK: &str = include_str!("../../../standard/block.md");
const NEW: &str = "#### The change's own build of dod\n";
const LAST: &str = "#### dod's last release, v0.0.0\n";
/// Of its own build the page has all there is, and of the last release what it asks to fix.
const DONE: [(&str, &str); 2] = [
    (
        NEW,
        "\ndone for the languages checked, Shell  12 of 12 rules met",
    ),
    (LAST, ": nothing to fix\n"),
];
const PASSED: &str = "✅ Passed: all 12 rules that apply on Linux and Mac";
const NEITHER: &str = "The gate refuses a change to dod until both of its judges passed it.";

/// What the script leaves: its log, the comment, and the reports for the page of the run.
struct Judged {
    run: Run,
    comment: String,
    whole: String,
}

impl Judged {
    fn heading(&self) -> &str {
        let own = self.comment.strip_prefix("<!-- dod -->\n### ");
        own.unwrap_or(&self.comment).lines().next().unwrap()
    }

    fn says(&self, line: &str) {
        assert!(self.comment.lines().any(|l| l == line), "{}", self.comment);
    }

    fn passes(&self, heading: &str) -> bool {
        let (_, done) = DONE.iter().find(|(judge, _)| *judge == heading).unwrap();
        self.under(heading).contains(done)
    }

    /// What the page of the run has of one judge.
    fn under(&self, heading: &str) -> &str {
        let own = self.whole.split_once(heading);
        let (_, own) = own.unwrap_or_else(|| panic!("no {heading:?} in {}", self.whole));
        own.split_once("</pre>").unwrap().0
    }
}

/// The script on what the jobs of each judge kept.
fn judge(sample: &Sample, new: &[&Value], release: &str, last: &[&Value]) -> Judged {
    let own = dod(&sample.root, &[]);
    judge_with(sample, new, release, own.get_program().as_ref(), last, "")
}

/// The same, with another program for the last release, and the system whose result comes from an own
/// computer.
fn judge_with(
    sample: &Sample,
    new: &[&Value],
    release: &str,
    last_dod: &Path,
    last: &[&Value],
    by_hand: &str,
) -> Judged {
    let own = dod(&sample.root, &[]);
    let (new, last) = (kept(sample, "new", new), kept(sample, "last", last));
    let beside = github(&sample.root);
    let (comment, whole) = (beside.join("comment.md"), beside.join("whole.md"));
    let mut script = Command::new(SCRIPT);
    script.current_dir(&sample.root).args([&comment, &whole]);
    script.arg(own.get_program()).arg(new);
    script.arg(release).arg(last_dod).arg(last).arg(by_hand);
    for (name, value) in own.get_envs() {
        match value {
            Some(value) => script.env(name, value),
            None => script.env_remove(name),
        };
    }
    let out = script.output().unwrap();
    let log = [out.stdout, out.stderr].concat();
    let run = Run {
        code: out.status.code().unwrap(),
        out: String::from_utf8(log).unwrap(),
    };
    let read = |path| std::fs::read_to_string(path).unwrap();
    Judged {
        run,
        comment: read(comment),
        whole: read(whole),
    }
}

/// A change that passes on both systems of its gate, and a test that fails for `another` judge.
fn change() -> Sample {
    let rules = on_systems("linux, macos", BATS_LAYERS);
    let test = "@test \"one judge sees it fail\" {\n\t[ \"$SAMPLE_SYSTEM\" != another ]\n}\n";
    scripts_beside(&[("AGENTS.md", &rules)], &[("tests/unit/fails.bats", test)])
}

#[test]
fn opn_2_a_change_to_dod_passes_only_when_both_of_its_judges_pass_it() {
    let sample = change();
    let (run, linux) = gate_on(&sample, "linux");
    run.ended(0);
    let both = [&linux, &as_on("macos", &linux)];
    let passed = judge(&sample, &both, "v0.0.0", &both);
    passed.run.ended(0);
    for heading in [NEW, LAST] {
        assert!(passed.passes(heading), "{}", passed.whole);
    }
    // While they agree, the comment says nothing of them.
    assert_eq!(passed.heading(), PASSED);
    for word in ["judges", "own build", "last release"] {
        assert!(!passed.comment.contains(word), "{}", passed.comment);
    }

    // The job of a system was skipped or cancelled, so it kept nothing.
    let gone = "no result of the gate on macos was given to dod join";
    let title = "⏳ Not finished: the Mac check gave no result";
    let by_last = "The change's own build of dod passes it, and dod's last release, v0.0.0, does \
                   not. A merge needs both.";
    for (new, last, refuses, passes, is_last) in [
        (&both[..1], &both[..], NEW, LAST, false),
        (&both[..], &both[..1], LAST, NEW, true),
    ] {
        let judged = judge(&sample, new, "v0.0.0", last);
        judged.run.ended(1);
        assert!(judged.under(refuses).contains(gone), "{}", judged.whole);
        assert!(judged.passes(passes), "{}", judged.whole);
        assert!(judged.run.out.contains(gone), "{}", judged.run.out);
        assert_eq!(judged.heading(), title);
        for line in [by_last, LAST.trim_end()] {
            let is_told = judged.comment.lines().any(|l| l == line);
            assert_eq!(is_told, is_last, "{}", judged.comment);
        }
    }
    // Both refuse for the same reason, which stands there once.
    let judged = judge(&sample, &both[..1], "v0.0.0", &both[..1]);
    judged.run.ended(1);
    assert_eq!(judged.heading(), title);
    assert!(
        !judged.comment.contains("last release"),
        "{}",
        judged.comment
    );

    let none = "dod has no release yet, so only the change's own build judged it.";
    let judged = judge(&sample, &both, "none", &[]);
    judged.run.expect(0, none);
    assert_eq!(judged.heading(), PASSED);
    assert!(
        judged.whole.lines().any(|line| line == none),
        "{}",
        judged.whole
    );
    let judged = judge(&sample, &both[..1], "none", &[]);
    judged.run.ended(1);
    assert_eq!(judged.heading(), title);

    // The easiest cheat: the job that asks for the last release never ran, so it named none.
    let unknown = "Nothing says which release of dod is the last, so the change is refused.";
    let judged = judge(&sample, &both, "", &[]);
    judged.run.expect(1, unknown);
    assert!(
        judged.whole.lines().any(|line| line == unknown),
        "{}",
        judged.whole
    );
    assert_eq!(
        judged.heading(),
        "⏳ Not finished: nothing says which release of dod is the last"
    );
    judged.says(NEITHER);
    // GitHub then skips the jobs of both judges, so the change's own build has no result either.
    let judged = judge(&sample, &[], "", &[]);
    judged.run.expect(1, unknown);
    assert_eq!(
        judged.heading(),
        "⏳ Not finished: the Linux check and the Mac check gave no result"
    );
    judged.says(unknown);
    judged.says(
        "Nothing to fix so far. The Linux check gave no result and the Mac check gave no result, so \
         dod checked nothing yet.",
    );
    assert!(
        !judged.comment.contains("last release,"),
        "{}",
        judged.comment
    );
}

// Rule R11 and decision 0017: the result that dod itself writes on Linux, of a change to documents
// alone under a rule file that names two systems, is a whole pass with no line left for `dod join`.
#[test]
fn opn_2_documents_alone_pass_on_what_dod_wrote_on_linux() {
    let rules = on_systems("linux, macos", BATS_LAYERS);
    let sample = scripts_beside(&[("AGENTS.md", &rules)], &[("docs/a.md", "# A\n")]);
    let (run, linux) = gate_on(&sample, "linux");
    run.ended(0);
    let folder = kept(&sample, "results", &[&linux]);
    let new = folder.join("new");
    std::fs::create_dir(&new).unwrap();
    std::fs::rename(folder.join("gate-0"), new.join("new-linux")).unwrap();
    // The script asks origin for main, which here is the sample's own.
    let main = format!("url.{}.insteadOf", sample.root.display());
    let comment = folder.join("comment.md");
    let mut script = Command::new("bash");
    script.arg(ALONE).arg(linux["commit"].as_str().unwrap());
    script.arg(&folder).arg("none").arg(&comment);
    script.current_dir(&sample.root).envs([
        ("GIT_CONFIG_COUNT", "1"),
        ("GIT_CONFIG_KEY_0", &main),
        ("GIT_CONFIG_VALUE_0", "https://github.com/sample/sample.git"),
    ]);
    let out = script.output().unwrap();
    assert!(out.status.success(), "{out:?} of {linux}");
    let comment = std::fs::read_to_string(comment).unwrap();
    assert!(comment.contains("### ✅ Passed on Linux"), "{comment}");
}

// Issue #126: the Mac's result comes from no job, so the comment asks nobody to look for one.
#[test]
fn opn_2_both_judges_hear_which_system_has_no_job() {
    let sample = change();
    let (_, linux) = gate_on(&sample, "linux");
    let both = [&linux, &as_on("macos", &linux)];
    let own = dod(&sample.root, &[]);
    let own = Path::new(own.get_program());
    judge_with(&sample, &both, "v0.0.0", own, &both, "macos")
        .run
        .ended(0);
    let judged = judge_with(&sample, &both[..1], "v0.0.0", own, &both[..1], "macos");
    judged.run.ended(1);
    let title = "⏳ Not finished: no result came from the own Mac";
    assert_eq!(judged.heading(), title);
    let gone = "no result of the gate on macos came from the project's own computer";
    for judge in [NEW, LAST] {
        assert!(judged.under(judge).contains(gone), "{}", judged.whole);
    }
}

// RPT-5: a last release that cannot judge, or that is older than the comment, still refuses and has
// its reason told.
#[test]
fn rpt_5_a_judge_with_no_comment_reads_as_not_finished() {
    let sample = change();
    let (_, linux) = gate_on(&sample, "linux");
    let both = [&linux, &as_on("macos", &linux)];
    let judged = judge_with(&sample, &both, "v0.0.0", Path::new("false"), &both, "");
    judged.run.ended(1);
    assert_eq!(
        judged.heading(),
        "⏳ Not finished: dod could not judge this change"
    );
    judged.says(LAST.trim_end());
    let told = "No report. The log of this job says why.";
    assert!(judged.under(LAST).contains(told), "{}", judged.whole);
}

// The order that `proofs/tla/R10.alone.cfg` finds: a change has dod let a fault through and brings
// that fault, and its own build passes it. The replay of rule R10.
#[test]
fn replay_r10_a_pass_from_the_changes_own_build_alone_does_not_count() {
    let sample = change();
    let (run, passed) = gate_on(&sample, "linux");
    run.ended(0);
    let (run, mut refused) = gate_on(&sample, "another");
    run.ended(1);
    refused["system"] = passed["system"].clone();

    let macos = as_on("macos", &passed);
    let last = [&refused, &macos];
    let judged = judge(&sample, &[&passed, &macos], "v0.0.0", &last);
    judged.run.ended(1);
    assert!(judged.passes(NEW), "{}", judged.whole);
    assert!(
        judged.under(LAST).contains(": 1 to fix\n"),
        "{}",
        judged.whole
    );
    assert_eq!(judged.heading(), "❌ 1 to fix: a test fails");
    let (_, own) = judged.comment.split_once(LAST).unwrap();
    assert!(own.contains("\n1. `tests/unit/fails.bats"), "{own}");

    // Its own build only lacks a system. There is something to fix all the same, and that leads.
    let judged = judge(&sample, &[&passed], "v0.0.0", &last);
    judged.run.ended(1);
    assert_eq!(judged.heading(), "❌ 1 to fix: a test fails");
    let (first, own) = judged.comment.split_once(NEW).unwrap();
    assert!(first.contains(LAST), "{first}");
    assert!(first.contains("\n1. `tests/unit/fails.bats"), "{first}");
    assert!(!first.contains("Nothing to fix"), "{first}");
    assert!(own.contains("The Mac check gave no result"), "{own}");
    // The other way round the change's own build leads.
    let judged = judge(&sample, &last, "v0.0.0", &[&passed]);
    judged.run.ended(1);
    assert_eq!(judged.heading(), "❌ 1 to fix: a test fails");
    let (first, own) = judged.comment.split_once(LAST).unwrap();
    assert!(first.contains("\n1. `tests/unit/fails.bats"), "{first}");
    assert!(own.contains("The Mac check gave no result"), "{own}");
}

// RPT-5: a change that adds a rule to dod is scored out of more rules by its own build, and that
// alone makes no two reasons of one.
#[test]
fn rpt_5_two_judges_that_ask_for_the_same_read_as_one_whatever_their_scores() {
    let sample = change();
    let (_, refused) = gate_on(&sample, "another");
    let own = dod(&sample.root, &[]);
    let older = github(&sample.root).join("older-dod");
    let script = format!(
        "#!/usr/bin/env bash\nset -o pipefail\n{:?} \"$@\" | sed 's/ of [0-9]* rules met/ of 11 rules met/'\n",
        own.get_program()
    );
    std::fs::write(&older, script).unwrap();
    std::fs::set_permissions(&older, Permissions::from_mode(0o755)).unwrap();
    let judged = judge_with(&sample, &[&refused], "v0.0.0", &older, &[&refused], "");
    judged.run.ended(1);
    assert!(judged.heading().starts_with("❌ "), "{}", judged.comment);
    let scores = |text: &str| text.matches(" of 11 rules met").count();
    assert_eq!(scores(&judged.comment), 0, "{}", judged.comment);
    assert_eq!(judged.comment.matches("**To fix**").count(), 1);
    assert!(!judged.comment.contains(LAST), "{}", judged.comment);
}

// The order that `proofs/tla/R12.both.cfg` finds: a change edits the standard's block, its own build
// asks for the new words and the last release for the old ones, for ever. Here the block differs
// from that of both, and only the change's own build may ask for another. The replay of rule R12.
#[test]
fn replay_r12_the_last_release_asks_a_change_to_dod_for_no_block() {
    let edited = format!("{LAYERS}\n{}", BLOCK.replace("95%", "80%"));
    let sample = Sample::beside(&[("AGENTS.md", LAYERS)], &[("AGENTS.md", &edited)]);
    let (_, result) = with_json(&sample, &["check"]);
    let judged = judge(&sample, &[&result], "v0.0.0", &[&result]);
    let asks = "the standard's block was changed at line";
    assert!(judged.under(NEW).contains(asks), "{}", judged.whole);
    assert!(!judged.under(LAST).contains(asks), "{}", judged.whole);
    assert_eq!(
        judged.run.out.matches(asks).count(),
        1,
        "{}",
        judged.run.out
    );
    assert!(!judged.comment.contains(asks), "{}", judged.comment);
}

#[test]
fn opn_2_the_comment_holds_what_each_judge_asks_to_fix() {
    let code = "pub fn none()->Vec<u8>{Vec::new()}\n";
    let sample = Sample::package(&[
        ("src/lib.rs", UNFORMATTED),
        ("src/none.rs", code),
        ("src/one.rs", FORMATTED),
    ]);
    sample.check().ended(1);
    let (_, result) = with_json(&sample, &["check"]);
    assert_eq!(check_of(&result, "format", "rustfmt")["failed"], 2);
    let judged = judge(&sample, &[&result], "v0.0.0", &[&result]);
    // Both ask for the same, so the comment says it once.
    let asked = "\n2. `src/none.rs:1`: `rustfmt would lay this out differently`.";
    assert_eq!(
        judged.comment.matches(asked).count(),
        1,
        "{}",
        judged.comment
    );
    let report = &judged.whole;
    for heading in [NEW, LAST] {
        let own = judged.under(heading);
        assert!(
            own.contains("  saw: rustfmt would change src/none.rs\n"),
            "{report}"
        );
        // GitHub would take a bare `<` for the start of a tag, and show no word of it.
        assert!(
            own.contains("-pub fn none()->Vec&lt;u8>{Vec::new()}\n"),
            "{report}"
        );
    }
}
