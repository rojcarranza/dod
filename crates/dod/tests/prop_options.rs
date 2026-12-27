//! RUN-8 for 256 samples of up to three words after `dod check`, where `contract_program.rs` types
//! a few command lines: none lets a change with a broken block past the gate.

mod project;

use project::Project;
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

/// A word that dod takes, one that other gates are skipped by, or any other.
fn word() -> impl Strategy<Value = String> {
    prop_oneof![
        prop::sample::select(vec!["--static", "--json", "../report.json"]).prop_map(String::from),
        prop::sample::select(vec![
            "--force",
            "--no-verify",
            "--skip",
            "--allow-dirty",
            "-n"
        ])
        .prop_map(String::from),
        "-{0,2}[a-z]{1,8}(=[a-z0-9]{0,4})?",
        "\\PC{0,12}",
    ]
}

#[test]
fn run_8_no_words_after_dod_check_pass_a_refused_change() {
    // A broken marker around the standard's block stops a run before any tool starts, so that each
    // case is quick.
    let project = Project::new("options", "AGENTS.md", "<!-- dod:standard end -->\n");
    let ran = TestRunner::default().run(&prop::collection::vec(word(), 0..4), |words| {
        let mut args = vec!["check"];
        args.extend(words.iter().map(String::as_str));
        let out = project.dod(&args);
        // 1 is a refusal, and 2 a command line that dod does not take.
        prop_assert!(matches!(out.status.code(), Some(1 | 2)), "{out:?}");
        Ok(())
    });
    ran.unwrap();
}
