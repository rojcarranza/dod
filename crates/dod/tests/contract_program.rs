//! What a project and its workflow rely on in the program (SET-7): the words it takes, its exit codes
//! and the JSON it writes, as `docs/usage.md` tells them.

mod asks;
mod common;
mod json;
mod models;
mod scripts;
mod shell_tools;

use common::*;
use json::{check_of, with_json};
use scripts::{IN_PROPERTY, PROGRAM, scripts_beside};
use serde_json::{Value, json};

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
        &["--version", "--force"],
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
             dod join [--own <system>] [--json <file>] <folder or file>..., dod release <tag>, \
             dod show [<number, rule, file, noted, rules, handover, comment or all>], \
             dod prop [--bytes] <file or folder>..., dod block, or dod --version",
        );
    }
}

const FAULT: &str = "shfmt would change trim.sh";
/// Each command line, with the exit code and the reason that it gives for one failing change.
/// `<json>` is a file for the report, and `<result>` is the one that the gate wrote.
const ANSWERS: &[(&[&str], i32, &str)] = &[
    (&["check", "--json", "<result>"], 1, FAULT),
    (&["check"], 1, FAULT),
    (&["check", "--static"], 1, FAULT),
    (&["check", "--static", "--json", "<json>"], 1, FAULT),
    // `report` and `show` are no gate: they end with 0, and say that the gate refuses.
    (&["report"], 0, FAULT),
    (&["report", "--json", "<json>"], 0, FAULT),
    (&["show"], 0, "not done  1 to fix"),
    (&["show", "1"], 0, FAULT),
    (&["show", "format"], 0, FAULT),
    (&["show", "trim.sh"], 0, FAULT),
    (&["show", "noted"], 0, "AGENTS.md names no gate"),
    (&["show", "rules"], 0, "✗ format"),
    (&["show", "handover"], 0, FAULT),
    (
        &["show", "comment"],
        0,
        "### ❌ 1 to fix: a file is not formatted",
    ),
    (&["show", "all"], 0, FAULT),
    (&["join", "<result>"], 1, FAULT),
    (&["join", "--json", "<json>", "<result>"], 1, FAULT),
    (&["join", "--own", "macos", "<result>"], 1, FAULT),
    (&["release", "v1.0.0"], 1, "no CHANGELOG.md is tracked"),
    (&["prop", "tests/property"], 1, "held for: 0 of 256"),
    (
        &["prop", "--bytes", "tests/property"],
        1,
        "held for: 0 of 256",
    ),
    (&["block"], 0, "Never lower a setting"),
    // `dod release` refuses the tag of a program that does not print its package's version.
    (
        &["--version"],
        0,
        concat!("dod ", env!("CARGO_PKG_VERSION"), "\n"),
    ),
];

#[test]
fn run_8_every_command_and_option_refuses_a_failing_change() {
    let sample = scripts_beside(
        &[("VERSION", "1.0.0\n")],
        &[
            ("trim.sh", &PROGRAM.replace("trim \"", "trim   \"")),
            (IN_PROPERTY, "#!/usr/bin/env bash\nexit 1\n"),
        ],
    );
    let commit = sample.git(&["rev-parse", "HEAD"]);
    let beside = github(&sample.root);
    let (json, result) = (beside.join("out.json"), beside.join("result.json"));
    for (words, code, reason) in ANSWERS {
        let args = words.iter().map(|word| match *word {
            "<json>" => json.to_str().unwrap(),
            "<result>" => result.to_str().unwrap(),
            word => word,
        });
        let run = run(&sample.root, &args.collect::<Vec<_>>(), &[]);
        assert_eq!(run.code, *code, "{words:?}: {}", run.out);
        assert!(run.out.contains(reason), "{words:?}: {}", run.out);
        let is_pass = |line: &str| {
            line == "pass" || line.starts_with("done  ") || line.starts_with("done for the ")
        };
        assert!(!run.out.lines().any(is_pass), "{words:?}: {}", run.out);
        if words.contains(&"--json") {
            let file = if words.contains(&"<json>") {
                &json
            } else {
                &result
            };
            let report = std::fs::read_to_string(file).unwrap();
            let report: Value = serde_json::from_str(&report).unwrap();
            assert_eq!(report["verdict"], "not done", "{words:?}");
            std::fs::remove_file(&json).ok();
        }
    }
    // None of them mended, silenced or committed anything.
    assert_eq!(sample.git(&["rev-parse", "HEAD"]), commit);
    assert_eq!(sample.git(&["status", "--porcelain"]), "");
}

// The program's own help text says which commands and options there are, so a new one needs its row
// in `ANSWERS`.
#[test]
fn run_8_the_failing_change_meets_every_command_and_option_of_the_help_text() {
    let sample = Sample::new(&[]);
    let help = run(&sample.root, &["--help"], &[]).out;
    let help = help.replace(", or dod ", ", dod ");
    let forms = help.trim().strip_prefix("usage: dod ").unwrap();
    let forms: Vec<Vec<&str>> = forms
        .split(", dod ")
        .map(|form| form.split_whitespace().collect())
        .collect();
    assert!(forms.iter().any(|form| form[0] == "check"), "{help}");
    for form in forms {
        let options = form.iter().filter_map(|word| word.strip_prefix('['));
        let options = options.filter(|word| word.starts_with("--"));
        let options = options.map(|word| word.trim_end_matches(']'));
        for word in options.chain([form[0]]) {
            let is_met =
                |(words, _, _): &(&[&str], _, _)| words[0] == form[0] && words.contains(&word);
            assert!(ANSWERS.iter().any(is_met), "no `dod {} {word}`", form[0]);
        }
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
