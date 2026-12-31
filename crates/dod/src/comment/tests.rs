//! RPT-5 and the build plan's row 74. The four samples are what the project's owner approved, each
//! of a real run of dod's own gate: its report, without the logs, files and answers.

use dod_core::Status;

use super::*;
use crate::issues::tests::{Names, check, every_case, report};
use crate::report::Check;
use crate::standard;

const WHYS: [Option<Why>; 5] = [
    None,
    Some(Why::NoComputer { minutes: 25 }),
    Some(Why::Skipped),
    Some(Why::Ended),
    Some(Why::OwnComputer),
];

const PASSED: &str = include_str!("../../tests/comments/passed.json");
const NEVER_STARTED: &str = include_str!("../../tests/comments/mac-never-started.json");
const TEST_FAILS: &str = include_str!("../../tests/comments/test-fails.json");

fn read(json: &str) -> Report {
    serde_json::from_str(json).expect("a report")
}

fn written(report: &Report) -> String {
    of(report).expect("a comment")
}

/// The part between two blank lines that starts so.
fn part<'a>(comment: &'a str, start: &str) -> &'a str {
    let mut parts = comment.split("\n\n");
    let found = parts.find(|part| part.starts_with(start));
    found.unwrap_or_else(|| panic!("no {start:?} in {comment}"))
}

fn heading(comment: &str) -> &str {
    let line = comment.lines().nth(1).unwrap();
    line.strip_prefix("### ").unwrap()
}

#[test]
fn rpt_5_the_comment_of_a_real_run_is_the_approved_one() {
    for (json, comment) in [
        (PASSED, include_str!("../../tests/comments/passed.md")),
        (
            NEVER_STARTED,
            include_str!("../../tests/comments/mac-never-started.md"),
        ),
        (
            include_str!("../../tests/comments/behind-main.json"),
            include_str!("../../tests/comments/behind-main.md"),
        ),
        (
            TEST_FAILS,
            include_str!("../../tests/comments/test-fails.md"),
        ),
    ] {
        assert_eq!(written(&read(json)), comment);
    }
}

// Issue "A layer runs the tests of one Cargo workspace only": the real run counts 443 tests, five of
// them in the unit layer.
#[test]
fn rpt_5_the_tests_of_each_command_of_a_layer_are_counted() {
    let mut report = read(PASSED);
    let units = report
        .checks
        .iter()
        .filter(|check| check.layer.as_deref() == Some("unit"));
    let mut second: Vec<CheckEntry> = units.cloned().collect();
    for check in &mut second {
        check.command = Some("cargo nextest run --lib --manifest-path voice/Cargo.toml".into());
    }
    report.checks.extend(second);
    let comment = written(&report);
    assert!(
        comment.contains("**Tests:** 448 passed on Linux and Mac"),
        "{comment}"
    );
}

/// Fails where the comment on these checks breaks its rule, whichever run they are of and whatever
/// GitHub said of a missing system.
fn tells_all(checks: Vec<Check>, case: &str) {
    let mut report = report(checks);
    let gate_passes =
        report.issues.is_empty() && report.waiting.is_empty() && report.not_read.is_empty();
    for stages in ["static", "all", "joined"] {
        let is_missing = report.issues.iter().any(|issue| issue.missing.is_some());
        for why in &WHYS[..if is_missing { WHYS.len() } else { 1 }] {
            report.stages = stages.into();
            for issue in &mut report.issues {
                if let Some(missing) = &mut issue.missing {
                    missing.why = *why;
                }
            }
            let comment = written(&report);
            let case = format!("{stages}, {why:?}, {case}: {comment}");
            let passes = heading(&comment).starts_with("✅ Passed");
            assert_eq!(passes, gate_passes && stages != "static", "{case}");

            let (gone, to_fix): (Vec<&Issue>, Vec<&Issue>) = report
                .issues
                .iter()
                .partition(|issue| issue.missing.is_some());
            for issue in gone {
                let system = match &*issue.missing.as_ref().unwrap().system {
                    "linux" => "Linux",
                    "macos" => "Mac",
                    other => panic!("{other}"),
                };
                let before_steps = comment.split("**Next step:**").next().unwrap();
                let source = match why {
                    Some(Why::OwnComputer) => format!("the own {system}"),
                    _ => format!("{system} check"),
                };
                let told = before_steps.contains(&source);
                assert!(told, "{system} is not told, {case}");
            }
            let count = to_fix.len();
            let told = heading(&comment).starts_with(&format!("❌ {count} to fix: "));
            assert_eq!(told, count > 0, "{case}");
            if count == 0 {
                assert!(!comment.contains("**To fix**"), "{case}");
                continue;
            }
            let list: Vec<&str> = part(&comment, "**To fix**").lines().skip(1).collect();
            assert_eq!(list.len(), count.min(10), "{case}");
            for (at, (line, issue)) in list.iter().zip(&to_fix).enumerate() {
                assert!(line.starts_with(&format!("{}. ", at + 1)), "{case}");
                assert!(line.contains(&issue.words), "{case}");
            }
            let more = format!("\n\n{} more stand", count.saturating_sub(10));
            assert_eq!(comment.contains(&more), count > 10, "{case}");
        }
    }
}

#[test]
fn rpt_5_the_comment_reads_passed_exactly_when_the_gate_passes_and_tells_each_issue() {
    every_case(tells_all);
    let gone = [&[][..], &["macos"], &["linux", "macos"]];
    for count in 1..=12 {
        for gone in gone {
            let mut checks = vec![check(0, "format", Status::Fail, Names::Own(count))];
            for (at, system) in gone.iter().enumerate() {
                let names = Names::Missing(system);
                checks.push(check(at + 1, "proven merge", Status::NotRun, names));
            }
            tells_all(checks, &format!("{count} beside {gone:?}"));
        }
    }
}

// Each rule that a program checks stands in one line, whose mark is good only while the rule is met.
#[test]
fn rpt_5_seven_lines_hold_each_rule_once() {
    let mut held: Vec<&str> = LINES
        .iter()
        .flat_map(|(_, rules)| *rules)
        .copied()
        .collect();
    let passed = read(PASSED);
    let checked = passed.rules.iter().filter(|r| r.result != "unchecked");
    let mut checked: Vec<&str> = checked.map(|rule| &*rule.rule).collect();
    held.sort_unstable();
    checked.sort_unstable();
    assert_eq!(held, checked);
    assert_eq!(held.len(), 14);

    for at in 0..passed.rules.len() {
        for result in ["pass", "does not apply", "stated", "fail", "not run"] {
            let mut report = read(PASSED);
            let rule = report.rules[at].rule.clone();
            let Some((name, _)) = LINES.iter().find(|(_, rules)| rules.contains(&&*rule)) else {
                continue;
            };
            report.rules[at].result = result.into();
            let comment = written(&report);
            let line = format!("- ✅ **{name}:** ");
            let is_met = ["pass", "does not apply"].contains(&result);
            assert_eq!(
                comment.contains(&line),
                is_met,
                "{rule} {result}: {comment}"
            );
        }
    }
    assert_eq!(standard::rules().len(), passed.rules.len());
}

// WRK-1: the comment does not say done for a language whose tests nobody judged.
#[test]
fn rpt_5_a_language_judged_in_part_is_not_said_to_be_done() {
    let mut json: serde_json::Value = serde_json::from_str(PASSED).unwrap();
    json["judged_in_part"] = serde_json::json!([
        {"language": "Python", "lines": 300, "share_percent": 25}
    ]);
    json["unjudged"] = serde_json::json!([]);
    let comment = written(&read(&json.to_string()));
    let foot = comment.lines().find(|line| line.contains("rules met"));
    assert_eq!(
        foot,
        Some(
            "14 of 14 rules met. Done for Rust and Shell. Judged in part, without tests, skips, \
             silenced checks and coverage: Python (25% of the code)."
        )
    );
}

#[test]
fn rpt_5_the_comment_says_why_a_system_gave_no_result() {
    let with = |why| {
        let mut report = read(NEVER_STARTED);
        for issue in &mut report.issues {
            issue.missing.as_mut().unwrap().why = why;
        }
        written(&report)
    };
    let run = "[the run](https://github.com/rojcarranza/dod/actions/runs/52597200676)";
    for (why, title, lead, next) in [
        (
            None,
            "the Mac check gave no result",
            "The Mac check gave no result, so dod checked this change on Linux only.",
            format!(
                "see what became of the Mac check. Open {run} and read its log. Mend what ended \
                 it, or choose **Re-run failed jobs** where it was cancelled."
            ),
        ),
        (
            Some(Why::Skipped),
            "the Mac check was skipped",
            "GitHub skipped the Mac check, so dod checked this change on Linux only.",
            format!(
                "find out what skipped the Mac check. Open {run}, and mend the job that it needs \
                 or the condition that leaves it out."
            ),
        ),
        (
            Some(Why::OwnComputer),
            "no result came from the own Mac",
            "No result came from the own Mac, so dod checked this change on Linux only.",
            format!(
                "have the own Mac check this commit and send its result. Open {run} and choose \
                 **Re-run failed jobs**. No code has to change."
            ),
        ),
        (
            Some(Why::Ended),
            "the Mac check ended before dod did",
            "The Mac check ended before dod did, so dod checked this change on Linux only.",
            format!(
                "see what became of the Mac check. Open {run} and read its log. Mend what ended \
                 it, or choose **Re-run failed jobs** where it was cancelled."
            ),
        ),
    ] {
        let comment = with(why);
        assert_eq!(heading(&comment), format!("⏳ Not finished: {title}"));
        assert_eq!(
            part(&comment, "Nothing"),
            format!("Nothing to fix so far. {lead}")
        );
        assert_eq!(part(&comment, "**Next"), format!("**Next step:** {next}"));
    }
}

#[test]
fn rpt_5_a_first_stage_alone_never_reads_passed() {
    let mut report = read(PASSED);
    report.stages = "static".into();
    let comment = written(&report);
    assert_eq!(
        heading(&comment),
        "⏳ Not finished: only the first stage ran"
    );
    assert_eq!(
        part(&comment, "**Next"),
        "**Next step:** run `dod check`, which runs every stage."
    );
}

// Whoever writes a change names its tests, and GitHub mails whom a comment mentions.
#[test]
fn rpt_5_a_test_name_stays_words() {
    let name = "`it` @octocat <img src=x> [a](https://evil.example) fixes #1";
    let mut report = read(TEST_FAILS);
    let issue = &mut report.issues[0];
    issue.name = Some(name.into());
    issue.words = format!("{name} failed");
    let comment = written(&report);
    assert_eq!(
        part(&comment, "**To fix**").lines().nth(1).unwrap(),
        "1. `crates/dod/tests/prop_options.rs:40`: the test `` `it` @octocat <img src=x> \
         [a](https://evil.example) fixes #1 `` failed. Mend the code or the test."
    );
}

#[test]
fn rpt_5_a_release_gets_no_comment() {
    let mut report = read(PASSED);
    report.tag = Some("v1.0.0".into());
    let why = of(&report).expect_err("a release is no change");
    assert!(why.contains("the release v1.0.0"), "{why}");
}
