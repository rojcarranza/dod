//! What a project and its workflow rely on in the program (SET-7): the words it takes, its exit codes
//! and the JSON it writes, as `docs/usage.md` tells them.

mod common;
mod json;

use common::*;
use json::{check_of, with_json};
use serde_json::json;

#[test]
fn run_8_no_option_gets_past_the_gate() {
    let sample = Sample::new(&[("src/lib.rs", UNFORMATTED)]);
    sample.check().ended(1);
    for args in [
        &[][..],
        &["check", "--force"],
        &["check", "--static", "--force"],
        &["check", "--static", "--static"],
        &["report", "--static"],
        &["--help"],
        &["block", "--force"],
        &["release"],
        &["release", "--force"],
        &["release", "v1.0.0", "--force"],
        &["join"],
        &["join", "--json"],
        &["join", "--json", "out.json"],
        &["join", "--static", "results"],
        &["join", "results", "--force"],
    ] {
        run(&sample.root, args, &[]).expect(
            2,
            "usage: dod check [--static] [--json <file>], dod report [--json <file>], \
             dod join [--json <file>] <folder or file>..., dod release <tag>, \
             dod show [<number, rule, file, noted, rules, handover or all>], \
             dod prop [--bytes] <file or folder>..., or dod block",
        );
    }
}

#[test]
fn the_json_holds_the_data_the_text_shows() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED), ("src/two.rs", FORMATTED)]);
    let commit = sample.git(&["rev-parse", "HEAD"]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    assert_eq!(run.code, 1, "{}", run.out);
    let check = check_of(&report, "format", "rustfmt");
    let shown = |part: &str| run.out.contains(check["fix"][part].as_str().unwrap());
    assert!(
        shown("saw") && shown("cause") && shown("write"),
        "{}",
        run.out
    );
    assert_eq!(report["commit"], commit.trim());
    assert_eq!(report["uncommitted"], false);
    assert_eq!(
        report["github_issues"],
        json!([{"number": 1, "text_sha256": sha256sum(ASKED)}])
    );
    assert_eq!(report["verdict"], "not done");
    assert_eq!(report["score"], json!({"met": 10, "of": 14}));
    assert_eq!(
        report["left"],
        json!(["format", "tests run", "coverage", "what was asked for"])
    );
    assert_eq!(check["rule"], "format");
    assert_eq!(check["result"], "fail");
    assert_eq!(check["tool"], "rustfmt");
    assert_eq!(check["tool_version"], installed());
    assert_eq!(check["files"], json!(["src/lib.rs", "src/two.rs"]));
    assert_eq!((&check["passed"], &check["failed"]), (&json!(1), &json!(1)));
    assert!(check["started_ms"].as_u64().is_some_and(|at| at > 0));
    assert!(check["duration_ms"].is_u64());
    // The SHA-256 of the log as the JSON holds it.
    let log = check["log"].as_str().unwrap();
    assert!(log.starts_with("Diff in src/lib.rs:1:"), "{log}");
    assert_eq!(check["log_sha256"], sha256sum(log));
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 18);
    for rule in rules {
        let result = match rule["rule"].as_str().unwrap() {
            "format" | "tests run" => "fail",
            "coverage" | "what was asked for" => "not run",
            "rule file" | "lint" | "types" | "files" | "secrets" | "proven merge" | "release"
            | "honest tests" | "fixes bring tests" | "exceptions" => "pass",
            _ => "unchecked",
        };
        assert_eq!(rule["result"], result, "{rule}");
    }
}

fn sha256sum(text: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    // macOS has `shasum`, and both systems' runners have it.
    let mut child = Command::new("shasum")
        .args(["-a", "256"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let printed = String::from_utf8(out.stdout).unwrap();
    printed.split_whitespace().next().unwrap().to_string()
}
