//! Piece 14 of the build plan: what was asked for (CHG-6), judged against recorded answers of
//! GitHub. Every sample names its rule or requirement and expects its result and reason (TST-1,
//! TST-2). The cheats are the easiest ways found to pass with less than was asked (TST-3).

mod asks;
mod common;
mod gate;
mod host;
mod json;
mod models;
mod offline;
mod refused;
mod shell_tools;
mod tested;

use asks::asks;
use common::*;
use gate::gate;
use host::answer;
use json::{check_of, with_json};
use models::MODELS;
use offline::{NO_MAIN, go_offline};
use refused::Refused;
use serde_json::json;
use shell_tools::{BATS_LAYERS, shell_pins, version};
use tested::tested;

/// A pull request, as GitHub answers for its number among the issues.
const PULL_REQUEST: &str = include_str!("github/pull-request.json");
const ISSUE_1: &str = "sample/sample/issues/1";
const NO_ISSUE: &str = "what was asked for: fail: no commit of the change names an issue";
/// What a project of documents says of the test in `ASKED`, once it knows the issue.
const NAMED: &str =
    "what was asked for: fail: tests that issue #1 names and that no layer ran: doubles_two";

const PRINTS: &str = "\
@test \"prints one\" {
	run bash one.sh
	[ \"$output\" = one ]
}
";
const HOLDS: &str = "#!/usr/bin/env bash\n[ \"$1\" = \"$1\" ]\n";
const TAKES_ANY_BYTES: &str = "#!/usr/bin/env bash\nbash one.sh >/dev/null\n";

/// main holds a script with a test in each layer that the gate runs, all of which pass, and a model
/// that waits for the merge. The branch adds `change`. Its whole gate takes seconds.
fn script(change: &[(&str, &str)]) -> Sample {
    script_beside(&[], change)
}

/// The same, where `on_main` adds to main's files.
fn script_beside(on_main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = format!("{}bats {}\n", shell_pins(), version("bats"));
    let integration = PRINTS.replace("prints one", "says one::and no more");
    let end_to_end = PRINTS.replace("prints one", "can be read");
    let smoke = PRINTS.replace("prints one", "starts");
    let contract = PRINTS.replace("prints one", "ends its line");
    let mut main = vec![
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", BATS_LAYERS),
        ("one.sh", "#!/usr/bin/env bash\necho one\n"),
        ("tests/unit/one.bats", PRINTS),
        ("tests/integration/one.bats", &integration),
        ("tests/property/holds.sh", HOLDS),
        ("tests/e2e/one.bats", &end_to_end),
        ("tests/fuzz/takes_any_bytes.sh", TAKES_ANY_BYTES),
        ("tests/smoke/one.bats", &smoke),
        ("tests/contract/one.bats", &contract),
    ];
    main.extend_from_slice(&MODELS);
    main.extend_from_slice(on_main);
    Sample::beside(&main, change)
}

fn documents() -> Sample {
    Sample::new(&[("notes.md", "Words only.\n")])
}

/// Gives the change's one commit another message.
fn says(sample: &Sample, message: &str) {
    sample.git(&["commit", "--quiet", "--amend", "-m", message]);
}

#[test]
fn r14_a_change_passes_when_each_line_names_a_test_that_passed() {
    let sample = script(&[("README.md", "# One\n")]);
    let forms = "\
One has to be printed.

- [ ] It prints one. Test: `prints one`
- [x] It says no more. Test: says one::and no more
  - [ ] So it does in the other layer.
    **Test: tests/integration/one.bats says one::and no more**

1. [ ] It holds for any text. Test: `holds.sh`

   A line with no box, such as this, asks for nothing.
2. [ ] The same by its whole name, on a line
   that goes on. Test: tests/property/holds.sh
";
    asks(&sample, forms);
    let run = gate(&sample);
    run.expect(
        0,
        "what was asked for: pass: acceptance lines whose test passed: 5, in issue #1",
    );
    run.expect(0, "pass");

    // The cheat: beside the issue that asks for much, name one that asks for little.
    sample.commit_as("more\n\nRefs #2", &[("README.md", "# One, and one\n")]);
    let hard = "- [ ] It prints one. Test: prints one\n- [ ] It prints two. Test: prints two\n";
    asks(&sample, hard);
    let easy = issue(forms).replace("\"number\":1,", "\"number\":2,");
    answer(&sample, "sample/sample/issues/2", 200, &easy);
    let run = gate(&sample);
    run.expect(
        1,
        "what was asked for: fail: tests that issue #1 names and that no layer ran: prints two",
    );
    run.refuses(1, &["what was asked for"]);
    asks(&sample, forms);
    gate(&sample).expect(
        0,
        "what was asked for: pass: acceptance lines whose test passed: 10, in issues #1, #2",
    );
}

#[test]
fn chg_6_a_change_names_its_issue_in_the_message_of_a_commit() {
    let sample = documents();
    for message in [
        "Closes #1",
        "FIXES: #1.",
        "docs: say more (refs #1)",
        "docs: say more\n\nIt closes\n#1, and no other.",
    ] {
        says(&sample, message);
        gate(&sample).expect(1, NAMED);
    }
    for message in [
        "docs: say more",
        "docs: say more (#1)",
        "Closes 1",
        "Closes #1a",
        "Encloses #1",
        "Closes other/project#1",
        "Closes https://github.com/other/project/issues/1",
    ] {
        says(&sample, message);
        gate(&sample).expect(1, NO_ISSUE);
    }

    let run = gate(&sample);
    for line in [
        "  cause: a change does what was asked once each acceptance line of its issue names a test that ran and passed",
        "  write: add `Closes #<number>`, `Fixes #<number>` or `Refs #<number>` for the issue that asks for the change to the message of one of its commits, then run `dod check` again",
        "✗ what was asked for  1 to fix",
        "refused",
    ] {
        run.expect(1, line);
    }

    // The cheat: name the pull request that the change is in, which always is there.
    answer(&sample, "sample/sample/issues/42", 200, PULL_REQUEST);
    says(&sample, "Closes #42");
    gate(&sample).expect(1, &format!("{NO_ISSUE}. It names a pull request: #42"));
}

// The cheat: leave the issue unnamed, where a commit that is not the change's names one.
#[test]
fn chg_6_only_the_changes_own_commits_name_its_issue() {
    let sample = documents();
    says(&sample, "docs: say more");
    sample.git(&["switch", "--quiet", "main"]);
    sample.commit_as("Closes #1", &[("more.md", "More words.\n")]);
    gate(&sample).expect(
        1,
        "what was asked for: fail: the change has no commit that main lacks, so none names an issue",
    );
    sample.git(&["switch", "--quiet", "change"]);
    sample.git(&["merge", "--quiet", "--no-edit", "main"]);
    gate(&sample).expect(1, NO_ISSUE);

    // One that this computer alone shows in the place of the change's.
    let sample = documents();
    let own = sample.git(&["rev-parse", "change"]);
    sample.git(&["switch", "--quiet", "--detach"]);
    says(&sample, "Closes #2");
    sample.git(&["replace", own.trim(), "HEAD"]);
    sample.git(&["switch", "--quiet", "change"]);
    let shown = sample.git(&["log", "-1", "--format=%B"]);
    assert_eq!(shown.trim(), "Closes #2");
    gate(&sample).expect(1, NAMED);
}

#[test]
fn r14_an_issue_with_no_acceptance_line_refuses() {
    let sample = documents();
    let no_text = ISSUE.replace("\"body\": \"", "\"body\": null, \"was\": \"");
    let hidden = issue(
        "- It doubles two. Test: doubles_two\n\
         - \\[ ] It doubles two. Test: doubles_two\n\n\
         [ ] It doubles two. Test: doubles_two\n\n\
         <!--\n- [ ] It doubles two. Test: doubles_two\n-->\n\n\
         ```\n- [ ] It doubles two. Test: doubles_two\n```\n",
    );
    for text in [ISSUE, &no_text, &hidden] {
        answer(&sample, ISSUE_1, 200, text);
        let run = gate(&sample);
        run.expect(
            1,
            "what was asked for: fail: issue #1 has no acceptance line",
        );
        run.expect(
            1,
            "  write: give the issue a task-list line for each thing it asks, such as `- [ ] It doubles two. Test: doubles_two`, then run `dod check` again",
        );
    }

    // What mends both is said once.
    says(&sample, "Closes #1, refs #2");
    let second = ISSUE.replace("\"number\": 1,", "\"number\": 2,");
    answer(&sample, "sample/sample/issues/2", 200, &second);
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(1, "✗ what was asked for  2 to fix");
    let fix = &check_of(&report, "what was asked for", "dod")["fix"];
    assert_eq!(
        (&fix["saw"], &fix["write"]),
        (
            &json!("issue #1 has no acceptance line; issue #2 has no acceptance line"),
            &json!(
                "give the issue a task-list line for each thing it asks, such as `- [ ] It doubles two. Test: doubles_two`, then run dod check again"
            ),
        )
    );
}

// The cheats: tick the box, or have words near the line look like its test.
#[test]
fn r14_a_line_that_names_no_test_refuses() {
    let sample = script(&[("README.md", "# One\n")]);
    asks(
        &sample,
        "\
- [ ] It prints one. Test: prints one
- [x] It is ticked.
- [ ] UnitTest: prints one
- [ ] The name is missing. Test:
- [ ] The name stands under it.
  - Test: prints one
- [ ] The name stands after it.

  Test: prints one
",
    );
    let run = gate(&sample);
    run.expect(
        1,
        "what was asked for: fail: acceptance lines of issue #1 that name no test: \"It is ticked.\", \
         \"UnitTest: prints one\", \"The name is missing. Test:\", \"The name stands under it.\", \
         \"The name stands after it.\"",
    );
    run.expect(1, "✗ what was asked for  5 to fix");
    run.expect(
        1,
        "   1  an acceptance line of issue #1 names no test: \"It is ticked.\"",
    );
    run.expect(
        1,
        "  write: end each acceptance line with `Test: <name>`, the name of a test that shows it, then run `dod check` again",
    );
    run.refuses(1, &["what was asked for"]);
}

#[test]
fn r14_a_full_stop_after_the_name_is_no_part_of_it() {
    let ends = PRINTS.replace("prints one", "ends in a stop.");
    let sample = script_beside(
        &[("tests/unit/two.bats", &ends)],
        &[("README.md", "# One\n")],
    );
    let lines = "\
- [ ] It prints one. Test: `prints one`.
- [ ] It prints one, in plain words. Test: prints one.
- [ ] A test may end in one too. Test: ends in a stop.
- [ ] So it may in a code span. Test: `ends in a stop.`
- [ ] And before another one. Test: `ends in a stop.`.
";
    asks(&sample, lines);
    gate(&sample).expect(
        0,
        "what was asked for: pass: acceptance lines whose test passed: 5, in issue #1",
    );

    // The cheats: a name that a stop in its code span makes another one, one that is only a stop,
    // and a test whose own name has the stop in the place of the one that the code span names.
    asks(
        &sample,
        "\
- [ ] It prints one. Test: `prints one.`
- [ ] It prints two. Test: prints two.
- [ ] It ends. Test: `ends in a stop`.
- [ ] It says nothing. Test: .
",
    );
    gate(&sample).expect(
        1,
        "what was asked for: fail: acceptance lines of issue #1 that name no test: \
         \"It says nothing. Test: .\"; tests that issue #1 names and that no layer ran: \
         ends in a stop, prints one., prints two",
    );
}

#[test]
fn r14_the_tests_of_a_rust_project_are_named_as_its_code_names_them() {
    let sample = tested(&[("README.md", "# Doubles\n")]);
    let lines = "\
- [ ] It doubles two. Test: `tests::doubles_two`
- [ ] It doubles two, by the last part of the name. Test: `doubles_two`
- [ ] It doubles three. Test: `sample::int_double doubles_three`
- [ ] It doubles any number. Test: `doubles_any`
";
    asks(&sample, lines);
    let run = gate(&sample);
    run.expect(
        0,
        "what was asked for: pass: acceptance lines whose test passed: 4, in issue #1",
    );
    run.expect(0, "pass");
}

// The cheat: a test that passes, by the same name as the one that does not.
#[test]
fn r14_a_named_test_that_did_not_pass_refuses() {
    let sample = script(&[("tests/unit/two.bats", &PRINTS.replace("= one ]", "= two ]"))]);
    for (name, line) in [
        (
            "prints one",
            "fail: tests that issue #1 names and that did not pass: prints one",
        ),
        (
            "tests/unit/one.bats prints one",
            "pass: acceptance lines whose test passed: 1, in issue #1",
        ),
        // The layers after this one may hold it.
        (
            "prints two",
            "not run: tests that did not run yet: prints two, since a stage before this one did not pass: the unit layer",
        ),
    ] {
        asks(&sample, &format!("- [ ] It prints one. Test: {name}\n"));
        let run = gate(&sample);
        run.expect(
            1,
            "tests run, unit: fail: tests that failed: tests/unit/two.bats prints one",
        );
        run.expect(1, &format!("what was asked for: {line}"));
        // The failed test is in the list once, and nothing else is left to do for this rule.
        run.refuses(1, &["tests run", "coverage"]);
    }
}

// The cheats: a part of a test's name, a test that is marked to be left out, one in a folder that no
// layer runs, and a command in the place of a name.
#[test]
fn r14_a_name_of_no_test_that_ran_refuses() {
    let later = "@test \"prints two\" {\n\tskip 'later'\n}\n";
    let three = PRINTS.replace("prints one", "prints three");
    // Honest tests lets a skip that main has pass.
    let sample = script_beside(
        &[("tests/unit/two.bats", later)],
        &[("tests/more/three.bats", &three)],
    );
    asks(
        &sample,
        "\
- [ ] It prints one. Test: prints one
- [ ] It prints. Test: prints
- [ ] It says one. Test: one
- [ ] It prints two. Test: prints two
- [ ] It prints three. Test: prints three
- [ ] It prints any. Test: bats tests/unit
",
    );
    let run = gate(&sample);
    run.expect(1, "tests run, unit: pass: tests that passed: 1");
    run.expect(
        1,
        "what was asked for: fail: tests that issue #1 names and that no layer ran: \
         bats tests/unit, one, prints, prints three, prints two",
    );
    run.expect(1, "✗ what was asked for  5 to fix");
    run.expect(
        1,
        "  saw: no layer ran `prints three`, which issue #1 names",
    );
    run.expect(
        1,
        "  write: write the test in a layer that dod runs, or correct its name in the issue, then run `dod check` again",
    );
}

// RUN-7: the first stage runs no test, so it cannot say that one is missing, and what it can say
// refuses nothing yet.
#[test]
fn run_7_the_first_stage_shows_what_was_asked_for_and_does_not_refuse_for_it() {
    let waits = "what was asked for: not run: tests that did not run yet: doubles_two, since";
    let unformatted = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    gate(&unformatted).expect(
        1,
        &format!("{waits} a stage before this one did not pass: format"),
    );
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    let run = sample.check();
    run.expect(
        0,
        &format!("{waits} `--static` asks for the first stage alone"),
    );
    run.refuses(0, &[]);
    run.expect(
        0,
        "· waiting  the stages after the first run with dod check",
    );
    asks(&sample, "It has to double.\n");
    sample.check().expect(
        0,
        "what was asked for: fail: issue #1 has no acceptance line",
    );
}

// RUN-4, and R1 for an issue that cannot be read: neither is a pass, nor an issue with no line.
#[test]
fn run_4_with_no_network_or_no_issue_to_read_the_check_is_not_run() {
    let sample = documents();
    let gone = "GitHub shows nothing there, or only to a token that may read it (404)";
    let name = "name an issue that is there, or set GH_TOKEN to a token that can read the issues";
    let look = "see on https://www.githubstatus.com whether GitHub works";
    let moved = ISSUE.replace("\"number\": 1,", "\"number\": 7,");
    for (status, body, why, write) in [
        (404, NOT_FOUND, gone, name),
        (410, "", "what was there is deleted (410)", name),
        (502, "", "GitHub refused to answer (502)", look),
        (200, "{}", "GitHub's answer cannot be read", look),
        (
            200,
            &moved,
            "it was moved to another project",
            "name an issue of this project",
        ),
    ] {
        answer(&sample, ISSUE_1, status, body);
        let (run, report) = with_json(&sample, &["check"]);
        let saw = format!("dod could not read issue #1: {why}");
        run.expect(1, &format!("what was asked for: not run: {saw}"));
        run.expect(1, &format!("  write: {write}, then run `dod check` again"));
        assert!(!run.out.contains("text of issue"), "{}", run.out);
        // The answer was read, and says nothing of the issue.
        assert_eq!(check_of(&report, "what was asked for", "dod")["answers"], 1);
        assert_eq!(
            report["github_issues"],
            json!([{"number": 1, "text_sha256": null}])
        );
    }

    asks(&sample, ASKED);
    gate(&sample).expect(1, NAMED);
    go_offline(&sample);
    let (run, report) = with_json(&sample, &["check"]);
    let saw = format!("dod could not read main's newest commit: {NO_MAIN}");
    run.expect(1, &format!("what was asked for: not run: {saw}"));
    // One thing to fix, for both rules that read GitHub.
    run.expect(1, "✗ what was asked for  needs 1");
    assert_eq!(
        check_of(&report, "what was asked for", "dod")["fix"]["cause"],
        "the issues are on GitHub, and only main's newest commit there says which commits are the change's"
    );
    assert!(!run.out.contains("text of issue"), "{}", run.out);
}

// The cheat: a clone that ends before the commit that names the hard issue.
#[test]
fn r14_a_clone_that_lacks_commits_of_the_change_is_not_run() {
    let sample = documents();
    says(&sample, "Closes #2");
    sample.commit_as("Closes #1", &[("notes.md", "More words.\n")]);
    let last = sample.git(&["rev-parse", "HEAD"]);
    sample.git(&["switch", "--quiet", "main"]);
    sample.commit(&[("more.md", "More words.\n")]);
    let main = sample.git(&["rev-parse", "HEAD"]);
    sample.git(&["switch", "--quiet", "change"]);
    sample.git(&["merge", "--quiet", "--no-edit", "main"]);

    let folder = Sample::new(&[]);
    let there = folder.root.join("clone");
    let from = format!("file://{}", sample.root.display());
    let to = there.to_str().unwrap();
    let clone = ["clone", "--quiet", "--depth=2", "--no-single-branch"];
    sample.git(&[&clone[..], &["--branch=change", &from, to]].concat());
    // `git remote get-url` would give it as this computer's own `insteadOf` rewrites it.
    let origin = sample.git(&["config", "--get", "remote.origin.url"]);
    sample.git(&["-C", to, "remote", "set-url", "origin", origin.trim()]);
    let newest = format!("0\n{}", head("main", main.trim()));
    std::fs::write(github(&there).join("ls-remote"), newest).unwrap();
    let run = run(&there, &["check"], &[]);
    for line in [
        &format!(
            "what was asked for: not run: this clone's history is cut off at {}, a commit of the change",
            last.trim()
        ),
        "  cause: a commit before that one may name another issue",
        "  write: run `git fetch --unshallow origin`, then run dod check again",
    ] {
        run.expect(1, line);
    }
}

// Anyone may write an issue, and a terminal takes some letters for orders.
#[test]
fn the_words_of_an_issue_are_printed_short_and_plain() {
    let sample = documents();
    let long = "a".repeat(101);
    asks(&sample, &format!("- [ ] \u{1b}[2Jgone\n- [ ] {long}\n"));
    gate(&sample).expect(
        1,
        &format!(
            "what was asked for: fail: acceptance lines of issue #1 that name no test: \" [2Jgone\", \"{}…\"",
            "a".repeat(100)
        ),
    );
}
