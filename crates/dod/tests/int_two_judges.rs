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
mod tested;

use std::process::Command;

use common::*;
use json::{check_of, with_json};
use kept::{as_on, gate_on, kept, on_systems};
use scripts::scripts_beside;
use serde_json::Value;
use shell_tools::BATS_LAYERS;
use tested::tested;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/two-judges.sh");
const BLOCK: &str = include_str!("../../../standard/block.md");
const NEW: &str = "The change's own build of dod:\n";
const LAST: &str = "dod's last release, v0.0.0:\n";
const PASSED: &str = "\ndone for the languages checked, Shell  12 of 12 rules met";
const REFUSED: &str = "\nnot done  1 to fix";

/// The script on what the jobs of each judge kept, with its log and what a comment gets.
fn judge(sample: &Sample, new: &[&Value], release: &str, last: &[&Value]) -> (Run, String) {
    let own = dod(&sample.root, &[]);
    let (new, last) = (kept(sample, "new", new), kept(sample, "last", last));
    let report = github(&sample.root).join("report.md");
    let mut script = Command::new(SCRIPT);
    script.current_dir(&sample.root).arg(&report);
    script.arg(own.get_program()).arg(new);
    script.arg(release).arg(own.get_program()).arg(last);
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
    (run, std::fs::read_to_string(report).unwrap())
}

/// What the comment says under the heading of one judge.
fn under<'a>(report: &'a str, heading: &str) -> &'a str {
    let own = report.split_once(heading);
    let (_, own) = own.unwrap_or_else(|| panic!("no {heading:?} in {report}"));
    own.split_once("</details>").unwrap().0
}

/// A test that fails for `another` judge.
const FAILS: &str = "\
#[test]
fn one_judge_sees_it_fail() {
    let judge = std::env::var(\"SAMPLE_SYSTEM\").unwrap();
    assert_ne!(judge, \"another\");
}
";

#[test]
fn opn_2_a_change_to_dod_passes_only_when_both_of_its_judges_pass_it() {
    let rules = on_systems("linux, macos", BATS_LAYERS);
    let test =
        "source lib/trim.bash\n\n@test \"nothing stays nothing\" {\n\t[ -z \"$(trim '')\" ]\n}\n";
    let sample = scripts_beside(&[("AGENTS.md", &rules)], &[("tests/unit/none.bats", test)]);
    let (run, linux) = gate_on(&sample, "linux");
    run.ended(0);
    let both = [&linux, &as_on("macos", &linux)];
    let (run, report) = judge(&sample, &both, "v0.0.0", &both);
    run.ended(0);
    assert!(report.starts_with("<!-- dod -->\n"), "{report}");
    for heading in [NEW, LAST] {
        assert!(under(&report, heading).contains(PASSED), "{report}");
    }

    // The job of a system was skipped or cancelled, so it kept nothing.
    let gone = "no result of the gate on macos was given to dod join";
    for (new, last, refuses, passes) in [
        (&both[..1], &both[..], NEW, LAST),
        (&both[..], &both[..1], LAST, NEW),
    ] {
        let (run, report) = judge(&sample, new, "v0.0.0", last);
        run.ended(1);
        assert!(under(&report, refuses).contains(gone), "{report}");
        assert!(under(&report, passes).contains(PASSED), "{report}");
        assert!(run.out.contains(gone), "{}", run.out);
    }

    let none = "dod has no release yet, so only the change's own build judged it.";
    let (run, report) = judge(&sample, &both, "none", &[]);
    run.expect(0, none);
    assert!(report.lines().any(|line| line == none), "{report}");
    let (run, _) = judge(&sample, &both[..1], "none", &[]);
    run.ended(1);

    // The easiest cheat: the job that asks for the last release never ran, so it named none.
    let unknown = "Nothing says which release of dod is the last, so the change is refused.";
    let (run, report) = judge(&sample, &both, "", &[]);
    run.expect(1, unknown);
    assert!(report.lines().any(|line| line == unknown), "{report}");
}

// The order that `proofs/tla/R10.alone.cfg` finds: a change has dod let a fault through and brings
// that fault, and its own build passes it. The replay of rule R10, in Rust because
// `proofs/setup.sh` installs no tools for Shell where the proofs run.
#[test]
fn replay_r10_a_pass_from_the_changes_own_build_alone_does_not_count() {
    let rules = on_systems("linux, macos", LAYERS);
    let sample = tested(&[("AGENTS.md", &rules), ("tests/int_judge.rs", FAILS)]);
    let (run, passed) = gate_on(&sample, "linux");
    run.ended(0);
    let (run, mut refused) = gate_on(&sample, "another");
    run.ended(1);
    refused["system"] = passed["system"].clone();

    let macos = as_on("macos", &passed);
    let last = [&refused, &macos];
    let (run, report) = judge(&sample, &[&passed, &macos], "v0.0.0", &last);
    run.ended(1);
    assert!(under(&report, NEW).contains("\ndone  "), "{report}");
    assert!(under(&report, LAST).contains(REFUSED), "{report}");
}

// The order that `proofs/tla/R12.both.cfg` finds: a change edits the standard's block, its own build
// asks for the new words and the last release for the old ones, for ever. Here the block differs
// from that of both, and only the change's own build may ask for another. The replay of rule R12.
#[test]
fn replay_r12_the_last_release_asks_a_change_to_dod_for_no_block() {
    let edited = format!("{LAYERS}\n{}", BLOCK.replace("95%", "80%"));
    let sample = Sample::beside(&[("AGENTS.md", LAYERS)], &[("AGENTS.md", &edited)]);
    let (_, result) = with_json(&sample, &["check"]);
    let (run, report) = judge(&sample, &[&result], "v0.0.0", &[&result]);
    let asks = "the standard's block was changed at line";
    assert!(under(&report, NEW).contains(asks), "{report}");
    assert!(!under(&report, LAST).contains(asks), "{report}");
    assert_eq!(run.out.matches(asks).count(), 1, "{}", run.out);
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
    let (_, report) = judge(&sample, &[&result], "v0.0.0", &[&result]);
    for heading in [NEW, LAST] {
        let own = under(&report, heading);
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
