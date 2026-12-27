//! Piece 3 of the build plan: the report and the verdict (RPT-1, RPT-4 to RPT-9, RUN-1, RUN-3).
//! Every sample names its rule and expects its result and reason (TST-1, TST-2).

mod common;
mod gate;
mod json;
mod refused;
mod steady;
mod tested;

use common::*;
use gate::gate;
use json::{check_of, with_json};
use refused::Refused;
use serde_json::{Value, json};
use steady::without_times;
use tested::{INTEGRATION, pins, tested};

/// A project of documents alone needs one tool, so its whole report can be typed by hand.
/// `{commit}`, `{main}`, `{system}` and `{betterleaks}` differ between runs and computers.
const DOCUMENTS_ONLY: &str = "\
rule file: pass: both markers of the standard's block stand in order in AGENTS.md
  dod 0.0.0 read 1 file
proven merge: pass: the checked-out commit holds main's newest commit on GitHub, {main}, and a merge there \
needs the check plan-first
  dod 0.0.0 read 4 answers from GitHub
format: does not apply: no Rust or Shell file is tracked
lint: does not apply: no Rust or Shell file is tracked
types: does not apply: no Rust file is tracked
files: pass: tracked files read by dod: 4
  dod 0.0.0 read 4 files
secrets: pass: tracked files given to betterleaks: 4, and commits: 1
  betterleaks {betterleaks} read 4 files
release: does not apply: no Cargo.toml or VERSION file is tracked, on main or in the change
honest tests: does not apply: no code is tracked
fixes bring tests: does not apply: the change edits no code
exceptions: pass: silenced checks: 0
  dod 0.0.0 read 0 files
tests run: does not apply: no code is tracked
coverage: does not apply: the change adds no line of code in Rust or Shell
what was asked for: fail: tests that issue #1 names and that no layer ran: doubles_two
  dod 0.0.0 read 1 answer from GitHub

not checked yet, and no part of the verdict: 4 rules
  documents, dependencies, workflow files, agent guard
does not apply, left out of the score: format, lint, types, release, honest tests, \
fixes bring tests, tests run, coverage
rules for agents, not checked:
  - a failing test comes before the code
  - evidence comes before a claim
  - the cause comes before a fix
  - a lesson becomes a lint step or a test before a written rule
  - secrets live in a named store, never in the project
  - a project that needs crash reports has them
what a pass leaves out: https://github.com/rojcarranza/dod/blob/main/docs/pass-leaves-out.md
text of issue #1, by its SHA-256: d7040332ef12561f0d98ea196c68e39bd09cfca9b6cf9086d834f6028a11fc20
newest release of dod: none yet
dod 0.0.0 on {system}, commit {commit}, main {main}

what was asked for  1 to fix
1 of 1  doubles_two
  asks: A change names its issue, and each acceptance line in that issue names a test.
  met when: a commit names the issue, as in `Closes #123`, and each acceptance line ends with \
`Test: <name>` for a test that ran and passed.
  saw: no layer ran `doubles_two`, which issue #1 names
  cause: a change does what was asked once each acceptance line of its issue names a test that ran \
and passed
  write: write the test in a layer that dod runs, or correct its name in the issue, then run \
`dod check` again

change {short commit} beside main {short main}, checked in

✓ met      rule file, files, secrets, proven merge, exceptions

✗ what was asked for  1 to fix
   1  no layer ran `doubles_two`, which issue #1 names

not done  1 to fix, 5 of 6 rules met
for a coding agent: `dod show handover` prints what to fix in order, and how to see that each is \
done
refused
";

/// What `dod block` prints.
fn block(sample: &Sample) -> String {
    run(&sample.root, &["block"], &[]).out
}

#[test]
fn r9_a_project_of_documents_alone_is_judged_on_what_applies() {
    let block = block(&Sample::new(&[]));
    let rules = format!("- Setup: `git clone`\n- Single file: `cat`\n\n{block}");
    let sample = Sample::new(&[("notes.md", "Words only.\n"), ("AGENTS.md", &rules)]);
    let commit = sample.git(&["rev-parse", "HEAD"]);
    let main = sample.git(&["rev-parse", "main"]);
    let system = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let expected = DOCUMENTS_ONLY
        .replace("{system}", &system)
        .replace("{short commit}", &commit[..7])
        .replace("{short main}", &main[..7])
        .replace("{commit}", commit.trim())
        .replace("{main}", main.trim())
        .replace("{betterleaks}", &scanner());
    let run = gate(&sample);
    assert_eq!((run.code, without_times(&run.out)), (1, expected));
}

#[test]
fn r6_a_refused_rule_keeps_the_verdict_from_done_and_states_its_fix() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    let run = sample.check();
    for line in [
        "  saw: rustfmt would change src/lib.rs",
        "  cause: the code is not laid out as the pinned rustfmt writes it, or rustfmt cannot read it",
        "  write: run `rustfmt --edition 2024 ./src/lib.rs`",
        "· waiting  the stages after the first run with dod check",
        "not done  1 to fix, 10 of 14 rules met",
        "refused",
    ] {
        run.expect(1, line);
    }
}

#[test]
fn r6_a_met_rule_reads_done_and_names_no_unchecked_rule_on_the_verdict_line() {
    let run = gate(&tested(&[]));
    run.expect(0, "done  12 of 12 rules met");
    run.refuses(0, &[]);
}

// The fix has to work as written: the cheat it guards against is a command that reads nothing.
#[test]
fn r1_the_command_a_refusal_writes_mends_it() {
    let sample = Sample::package(&[
        ("rustfmt.toml", "disable_all_formatting = true\n"),
        ("src/lib.rs", FORMATTED),
        ("src/it's here.rs", UNFORMATTED),
    ]);
    let run = sample.check();
    let command = run
        .out
        .lines()
        .find_map(|line| line.strip_prefix("  write: run `")?.strip_suffix('`'))
        .unwrap_or_else(|| panic!("{}", run.out));
    let shell = std::process::Command::new("sh")
        .current_dir(&sample.root)
        .env_remove("RUSTUP_TOOLCHAIN")
        .args(["-c", command])
        .output()
        .unwrap();
    assert!(shell.status.success(), "{command}: {shell:?}");
    sample.check().ended(0);
}

// A bug on main until this piece: rustfmt follows a `mod` line and is given the file by its name
// too, and dod said and quoted all of it twice.
#[test]
fn r1_a_file_that_rustfmt_reaches_twice_is_named_once() {
    let sample = Sample::package(&[
        ("src/lib.rs", "pub mod two;\n"),
        ("src/two.rs", UNFORMATTED),
    ]);
    let (_, report) = with_json(&sample, &["check", "--static"]);
    let check = check_of(&report, "format", "rustfmt");
    assert_eq!(check["fix"]["saw"], "rustfmt would change src/two.rs");
    assert_eq!(
        check["fix"]["write"],
        "run `rustfmt --edition 2024 ./src/two.rs`"
    );
    let log = check["log"].as_str().unwrap();
    assert_eq!(log.matches("Diff in src/two.rs:1:").count(), 1, "{log}");
}

#[test]
fn r1_code_rustfmt_cannot_read_states_a_fix_and_counts_nothing() {
    let sample = Sample::package(&[("src/lib.rs", "fn one( {\n")]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(1, "  saw: rustfmt could not read the code");
    run.expect(
        1,
        "  write: mend the error the log names, then run dod check again",
    );
    assert_eq!(
        check_of(&report, "format", "rustfmt")["failed"],
        Value::Null
    );
}

// The edition of a file comes from its manifest, so one that cannot be read stops the check.
#[test]
fn r1_a_rustfmt_that_stops_states_its_own_cause() {
    let run = Sample::package(&[("Cargo.toml", "[package\n"), ("src/lib.rs", FORMATTED)]).check();
    for line in [
        "format: not run: rustfmt did not do its work",
        "  cause: rustfmt, or reading the edition it needs, stopped before the files were judged",
        "  write: mend what the log names, then run dod check again",
    ] {
        run.expect(1, line);
    }
}

#[test]
fn r1_a_tool_that_is_not_pinned_states_its_fix_in_three_parts() {
    let found = installed();
    let run = Sample::new(&[("src/lib.rs", FORMATTED)]).check();
    run.expect(
        1,
        &format!("  saw: no tracked pin file names an exact Rust version, found {found}"),
    );
    run.expect(
        1,
        "  cause: the format check counts only from the rustfmt of the Rust release that the project pins",
    );
    run.expect(
        1,
        &format!(
            "  write: `channel = \"{found}\"` under `[toolchain]` in rust-toolchain.toml, and commit it"
        ),
    );
    run.refuses(1, &["format", "lint", "types"]);

    let run = Sample::new(&[
        (".tool-versions", "rust 1.0.0\n"),
        ("src/lib.rs", FORMATTED),
    ])
    .check();
    run.expect(
        1,
        "  write: install Rust 1.0.0 with its rustfmt, and have its rustc and rustfmt first on the search path; \
         install Rust 1.0.0 with its clippy, and have its rustc and clippy first on the search path; \
         install Rust 1.0.0 with its cargo, and have its rustc and cargo first on the search path",
    );
}

// Rust: 41 lines. Swift: 4. Ruby, by a `#!` line with no extension: 2, and 1 in `.rb`.
#[test]
fn r6_done_names_each_unjudged_language_and_its_share() {
    let sample = tested(&[
        ("app/Main.swift", "func a() {\n}\n\nfunc b() {\n}\n"),
        ("run", "#!/usr/bin/env -S ruby\nputs 1\n"),
        ("two.rb", "puts 2\n"),
        ("tests/smoke_double.rs", INTEGRATION),
        ("tests/contract_double.rs", INTEGRATION),
    ]);
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(
        0,
        "done for the languages checked, Rust  14 of 14 rules met, not judged: Ruby 6%, Swift 8%",
    );
    run.expect(
        0,
        "not judged: no rule but files and secrets was checked on the code in Ruby, Swift",
    );
    assert_eq!(
        report["unjudged"],
        json!([
            {"language": "Ruby", "lines": 3, "share_percent": 6},
            {"language": "Swift", "lines": 4, "share_percent": 8},
        ])
    );
}

// The cheat: keep every line in a language dod cannot judge, and mark it as someone else's.
#[test]
fn r9_a_project_of_unjudged_code_alone_still_needs_tests() {
    let sample = Sample::new(&[
        (".gitattributes", "*.swift linguist-vendored\n"),
        ("Main.swift", "func a() {}\n"),
        ("tool", "#!/opt/bin/tclsh\nputs hi\n"),
    ]);
    let run = sample.check();
    run.expect(
        1,
        "tests run, unit: fail: `cargo nextest run --lib --bins` of the unit layer runs Rust tests, and no Rust file is tracked",
    );
    run.expect(
        1,
        "not done  7 to fix, 7 of 9 rules met, not judged: Swift 33%, tclsh script 67%",
    );
}

#[test]
fn a_refusal_names_the_unjudged_languages_beside_what_is_left() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED), ("Main.swift", "func a() {}\n")]);
    sample.check().expect(
        1,
        "not done  1 to fix, 10 of 14 rules met, not judged: Swift 50%",
    );
}

#[test]
fn report_prints_what_check_prints_and_does_not_refuse() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    let check = run(&sample.root, &["check"], &[]);
    let report = run(&sample.root, &["report"], &[]);
    assert_eq!((check.code, report.code), (1, 0), "{}", report.out);
    assert_eq!(without_times(&report.out), without_times(&check.out));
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

#[test]
fn run_3_two_checkouts_of_one_commit_give_one_report() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    let copy = Sample::new(&[]);
    let there = copy.root.join("copy");
    sample.git(&["clone", "--quiet", ".", there.to_str().unwrap()]);
    // Both are checkouts of one project on GitHub, which gives both the same answers.
    let origin = sample.git(&["config", "--get", "remote.origin.url"]);
    let at = there.to_str().unwrap();
    sample.git(&["-C", at, "remote", "set-url", "origin", origin.trim()]);
    std::os::unix::fs::symlink(github(&sample.root), there.with_extension("github")).unwrap();
    let folder = Sample::new(&[]);
    let report = |at: &std::path::Path, name: &str| {
        let file = folder.root.join(name);
        run(at, &["check", "--json", file.to_str().unwrap()], &[]);
        let mut report: Value =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        for check in report["checks"].as_array_mut().unwrap() {
            for time in ["started_ms", "duration_ms"] {
                check.as_object_mut().unwrap().remove(time);
            }
        }
        report
    };
    assert_eq!(report(&sample.root, "one.json"), report(&there, "two.json"));
}

#[test]
fn a_change_that_is_not_committed_is_named_in_the_report() {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    sample.write("src/lib.rs", UNFORMATTED);
    let (run, report) = with_json(&sample, &["report"]);
    assert_eq!(report["uncommitted"], true, "{}", run.out);
    assert!(
        run.out.contains(" with uncommitted changes, main "),
        "{}",
        run.out
    );
}

#[test]
fn run_5_the_json_is_never_written_in_the_project() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let link = Sample::new(&[]);
    let leads_in = link.root.join("leads-in");
    std::os::unix::fs::symlink(sample.root.join("notes.md"), &leads_in).unwrap();
    let inside = sample.root.join("report.json");
    for file in [
        "report.json",
        inside.to_str().unwrap(),
        leads_in.to_str().unwrap(),
    ] {
        let run = run(&sample.root, &["check", "--json", file], &[]);
        assert_eq!(run.code, 2, "{}", run.out);
        assert!(
            run.out
                .contains("is inside the project, where dod writes nothing"),
            "{}",
            run.out
        );
    }
    assert_eq!(sample.git(&["status", "--porcelain"]), "");
}

// The page and the report must not drift apart: a rule the report leaves unchecked has to be on
// the page it links to.
#[test]
fn rpt_9_the_linked_page_names_every_unchecked_rule_and_rule_for_agents() {
    let (run, report) = with_json(&Sample::new(&[]), &["report"]);
    assert_eq!(run.code, 0, "{}", run.out);
    let page = include_str!("../../../docs/pass-leaves-out.md").to_lowercase();
    let link = report["leaves_out"].as_str().unwrap();
    assert!(link.ends_with("/docs/pass-leaves-out.md"), "{link}");
    let unchecked = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["result"] == "unchecked")
        .map(|rule| &rule["rule"]);
    for name in unchecked.chain(report["rules_for_agents"].as_array().unwrap()) {
        let name = name.as_str().unwrap();
        assert!(page.contains(name), "the page does not name {name}");
    }
}

// The words must not drift apart: the block an agent reads names each rule the report shows, and
// a refusal says what its rule asks (OPN-3).
#[test]
fn opn_3_each_rule_has_its_words_in_the_block_and_in_the_report() {
    let sample = Sample::new(&[("AGENTS.md", "<!-- dod:standard end -->\n")]);
    let (run, report) = with_json(&sample, &["report"]);
    let rules = report["rules"].as_array().unwrap();
    let agents = report["rules_for_agents"].as_array().unwrap();
    assert_eq!((rules.len(), agents.len()), (18, 6));
    let block = block(&sample).to_lowercase();
    // The last four are the rules that no release of the first version checks.
    for rule in &rules[..14] {
        let name = rule["rule"].as_str().unwrap();
        assert!(block.contains(&format!("- **{name}.** ")), "{name}");
    }
    for rule in agents {
        let name = rule.as_str().unwrap();
        assert!(block.contains(&format!("- {name}.\n")), "{name}");
    }
    let words = |part: &str| rules[0][part].as_str().unwrap();
    assert!(words("asks").starts_with("`AGENTS.md` is the project's one rule file"));
    run.expect(0, &format!("  asks: {}", words("asks")));
    run.expect(0, &format!("  met when: {}", words("met_when")));
}

// Piece 38 of the build plan: the JSON holds each line of the list (RPT-1).
#[test]
fn rpt_1_the_json_holds_what_the_list_opens() {
    let lib = "pub fn one() -> u32 {\n    return 1;\n}\n";
    let sample = Sample::package(&[(".tool-versions", &pins()), ("src/lib.rs", lib)]);
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, &["lint"]);
    assert_eq!(
        report["issues"],
        json!([{
            "number": 1,
            "rules": ["lint"],
            "file": "src/lib.rs",
            "line": 2,
            "column": 5,
            "name": "clippy::needless_return",
            "words": "unneeded `return` statement",
            "saw": "unneeded `return` statement",
            "code": "2 |     return 1;\n  |     ^^^^^^^^\n  |\nhelp: remove `return`\n  |\n2 -     return 1;\n2 +     1",
            "cause": "main does not have these findings, so the change brings them",
            "fix": "mend it, then run `dod check` again",
        }])
    );
    let waiting = json!(["tests run, coverage and what was asked for start once lint is met"]);
    assert_eq!(report["waiting"], waiting);
}
