//! Piece 9 of the build plan: the unit, integration and property layers of a Shell project, whose
//! tests bats and `dod prop` run. Every sample names its rule or requirement and expects its result
//! and reason (TST-1, TST-2). The cheats are the easiest ways found to have a layer pass with no
//! test (TST-3).

mod asks;
mod common;
mod gate;
mod json;
mod layers;
mod models;
mod scripts;
mod shell_tools;

use std::process::Command;

use common::*;
use gate::gate;
use json::{check_of, with_json};
use layers::{layer, row, table};
use scripts::{
    IN_INTEGRATION, IN_PROPERTY, IN_UNIT, INTEGRATION, PROPERTY, RULES, UNIT, scripts_beside,
};
use serde_json::json;
use shell_tools::{BATS_LAYERS, shell_pins, version};

/// It cuts at the first space, and not at the last letter.
const WRONG: &str = "\
trim() {
	printf '%s' \"${1%% *}\"
}
";

fn scripts(change: &[(&str, &str)]) -> Sample {
    scripts_beside(&[], change)
}

/// The rule file with other commands for some layers.
fn commands(rows: &[(&str, &str)]) -> String {
    let rows: Vec<(&str, String)> = rows
        .iter()
        .map(|(layer, command)| (*layer, row(layer, command)))
        .collect();
    let rows: Vec<(&str, &str)> = rows.iter().map(|(layer, row)| (*layer, &**row)).collect();
    table(BATS_LAYERS, &rows)
}

#[test]
fn r13_a_layer_passes_with_a_test_that_ran_and_each_property_test_runs_256_inputs() {
    // A file that starts with no `#!` is there for the tests to read, and is none.
    let help = ("tests/property/help.bash", "help() {\n\techo help\n}\n");
    // The change edits no script, whose lines a test would have to run.
    let sample = scripts_beside(&[help], &[("README.md", "# Trim\n")]);
    let (run, report) = with_json(&sample, &["check"]);
    for line in [
        "tests run, static: pass: rules of the first stage that passed: 7",
        "tests run, unit: pass: tests that passed: 1",
        "tests run, integration: pass: tests that passed: 1",
        "tests run, property: pass: tests that passed: 1, each on 256 generated inputs or more",
        "tests run, end-to-end: pass: tests that passed: 1",
        "pass",
    ] {
        run.expect(0, line);
    }
    let unit = check_of(&report, "tests run", "bats");
    assert_eq!(
        (&unit["layer"], &unit["tool_version"], &unit["language"]),
        (&json!("unit"), &json!(version("bats")), &json!("Shell"))
    );
    assert_eq!(
        (&unit["passed"], &unit["failed"]),
        (&json!(1), &json!(0)),
        "{unit}"
    );
    assert_eq!(layer(&report, "property")["tool"], "dod");
    // RUN-5: the tests ran in a copy.
    assert_eq!(sample.git(&["status", "--porcelain", "--ignored"]), "");
}

#[test]
fn r13_a_shell_project_with_no_table_is_refused_and_the_table_it_is_given_mends_it() {
    let sample = scripts(&[(RULES, "# Sample\n")]);
    let run = sample.check();
    let saw = "AGENTS.md has no heading `## Test layers`";
    run.expect(1, &format!("tests run: fail: {saw}"));
    let (_, after) = run.out.split_once("in each layer:\n").unwrap();
    let given: Vec<&str> = after
        .lines()
        .map_while(|line| line.strip_prefix("    "))
        .collect();
    sample.commit(&[(RULES, &given.join("\n"))]);
    gate(&sample).ended(0);
}

// The cheats: count tests and run none, run only those that failed the last time or are not there,
// take fewer inputs, and run the tests of another project.
#[test]
fn r13_a_command_that_could_pass_with_no_test_fails_in_the_first_stage() {
    for faults in [
        [
            (
                "unit",
                "bats --count tests/unit",
                "--count is not among the options dod passes on",
            ),
            (
                "integration",
                "bats tests/integration/*.bats",
                "tests/integration/*.bats holds *, which needs a shell. Name the folder",
            ),
            (
                "property",
                "dod prop --cases 1 tests/property",
                "dod prop takes no option, and --cases is one",
            ),
            (
                "end-to-end",
                "bats ../other/tests",
                "../other/tests leads out of the project",
            ),
        ],
        [
            (
                "unit",
                "bats --filter-status failed tests/unit",
                "--filter-status is not among the options dod passes on",
            ),
            (
                "integration",
                "bats --recursive",
                "it names no file or folder of tests",
            ),
            ("property", "dod prop /etc", "/etc leads out of the project"),
            (
                "end-to-end",
                "bats --allow-empty-suite tests/e2e",
                "--allow-empty-suite is not among the options dod passes on",
            ),
        ],
    ] {
        let rows = faults.map(|(layer, command, _)| (layer, command));
        let run = scripts(&[(RULES, &commands(&rows))]).check();
        for (layer, command, why) in faults {
            run.expect(
                1,
                &format!(
                    "tests run, {layer}: fail: dod cannot start `{command}` of the {layer} layer: {why}"
                ),
            );
        }
    }
}

#[test]
fn r13_a_runner_for_a_language_the_project_does_not_hold_fails() {
    // cargo-nextest needs a package, so the first stage says it already.
    let rust = commands(&[("unit", "cargo nextest run")]);
    scripts(&[(RULES, &rust)]).check().expect(
        1,
        "tests run, unit: fail: `cargo nextest run` of the unit layer runs Rust tests, and no Rust file is tracked",
    );
    let zsh = Sample::new(&[("one.zsh", "echo one\n"), (RULES, BATS_LAYERS)]);
    gate(&zsh).expect(
        1,
        "tests run, unit: fail: `bats tests/unit` of the unit layer runs Shell tests, and no Shell file is tracked",
    );
    let pins = format!("rust {}\nbats {}\n", installed(), version("bats"));
    let rust = Sample::package(&[
        (".tool-versions", &pins),
        ("src/lib.rs", FORMATTED),
        (RULES, BATS_LAYERS),
    ]);
    gate(&rust).expect(
        1,
        "tests run, unit: fail: no test ran for `bats tests/unit`",
    );
}

// The cheats: the layer's only test, skipped, and commands that find nothing.
#[test]
fn r13_a_layer_whose_command_runs_no_test_fails() {
    let skipped = UNIT.replace("run trim", "skip 'later'\n\trun trim");
    // Honest tests lets a skip that main has pass, and the layer has no other test.
    let run = gate(&scripts_beside(&[(IN_UNIT, &skipped)], &[]));
    run.expect(
        1,
        "tests run, unit: fail: no test ran for `bats tests/unit`",
    );
    // The log says why none did.
    run.expect(1, "    ok 1 trims both ends # skip later");

    let empty = [
        ("integration", "bats --filter nothing tests/integration"),
        ("property", "dod prop lib"),
    ];
    let run = gate(&scripts(&[(RULES, &commands(&empty))]));
    let gone = [
        ("integration", "bats tests/gone"),
        ("property", "dod prop tests/gone"),
    ];
    let missing = gate(&scripts(&[(RULES, &commands(&gone))]));
    for (run, layer, saw) in [
        (
            &run,
            "integration",
            "no test ran for `bats --filter nothing tests/integration`",
        ),
        (&run, "property", "no test ran for `dod prop lib`"),
        (&missing, "integration", "no test ran for `bats tests/gone`"),
        (&missing, "property", "tests that failed: tests/gone"),
    ] {
        run.expect(1, "tests run, unit: pass: tests that passed: 1");
        assert!(
            run.out
                .contains(&format!("tests run, {layer}: fail: {saw}")),
            "no {saw:?} in:\n{}",
            run.out
        );
    }
}

// The cheat: a test of one typed example, in the layer that has to try many inputs.
#[test]
fn r13_a_test_of_bats_in_the_property_layer_ran_no_input_and_fails() {
    let rows = [("property", "bats tests/property")];
    let run = gate(&scripts(&[
        (RULES, &commands(&rows)),
        ("tests/property/trim.bats", UNIT),
    ]));
    run.expect(1, "tests run, integration: pass: tests that passed: 1");
    assert!(
        run.out.contains(
            "tests run, property: fail: tests that ran no generated input: tests/property/trim.bats trims both ends"
        ),
        "{}",
        run.out
    );
}

// Two runs of one commit have to try the same inputs (RUN-3), and a person has to be able to try
// the one that failed again.
#[test]
fn run_3_a_property_test_fails_on_the_same_input_each_time_and_the_log_runs_it_again() {
    let test = "\
#!/usr/bin/env bash
case $1 in
*$'\\n'*\\'* | *\\'*$'\\n'*)
	echo 'a quote and a new line'
	exit 1
	;;
esac
";
    let sample = scripts(&[("tests/property/quote.sh", test)]);
    let log = || {
        let (run, report) = with_json(&sample, &["check"]);
        run.expect(
            1,
            "tests run, property: fail: tests that failed: tests/property/quote.sh",
        );
        let property = layer(&report, "property");
        assert_eq!(
            (&property["passed"], &property["failed"]),
            (&json!(1), &json!(1))
        );
        property["log"].as_str().unwrap().to_string()
    };
    let first = log();
    assert_eq!(first, log());

    let (_, again) = first
        .split_once(" of 256 failed, and this runs it again: ")
        .unwrap_or_else(|| panic!("{first}"));
    let out = Command::new("bash")
        .current_dir(&sample.root)
        .args(["-c", again.lines().next().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{again}");
    assert_eq!(out.stdout, b"a quote and a new line\n");
}

// The cheat: a test that Git holds as a file no one may start.
#[test]
fn r1_a_property_test_that_cannot_start_fails() {
    let sample = scripts(&[]);
    sample.git(&["update-index", "--chmod=-x", IN_PROPERTY]);
    sample.git(&["commit", "--quiet", "-m", "sample"]);
    sample.git(&["checkout", "--quiet", "--force", "main"]);
    sample.git(&["checkout", "--quiet", "--force", "change"]);
    let run = gate(&sample);
    run.expect(
        1,
        &format!(
            "tests run, property: fail: tests that did not start, with no executable mark: {IN_PROPERTY}"
        ),
    );
    assert!(run.out.contains("it did not start: "), "{}", run.out);
}

#[test]
fn run_2_a_stage_that_fails_is_finished_and_the_ones_after_it_are_not_started() {
    // What it prints is no UTF-8, which a report has to hold all the same. The `tr` that ends bats'
    // own formatter stops there on macOS.
    let prints = "\n@test \"prints\" {\n\tprintf '\\xff'\n\tfalse\n}\n";
    let run = gate(&scripts(&[
        ("lib/trim.bash", WRONG),
        (IN_UNIT, &format!("{UNIT}{prints}")),
    ]));
    for line in [
        "tests run, unit: fail: tests that failed: tests/unit/trim.bats trims both ends, tests/unit/trim.bats prints",
        "tests run, integration: not run: a stage before this one did not pass: the unit layer",
        "tests run, property: not run: a stage before this one did not pass: the unit layer",
    ] {
        run.expect(1, line);
    }

    let run = scripts(&[("lib/trim.bash", WRONG)]).check();
    run.expect(
        0,
        "tests run, unit: not run: `--static` asks for the first stage alone",
    );

    // The Rust beside the scripts counts in the stage before bats too.
    let pins = format!(
        "rust {}\n{}bats {}\n",
        installed(),
        shell_pins(),
        version("bats")
    );
    gate(&scripts(&[
        (".tool-versions", &pins),
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", UNFORMATTED),
    ]))
    .expect(
        1,
        "tests run, unit: not run: a stage before this one did not pass: format",
    );
}

#[test]
fn unit_tests_over_60_seconds_are_listed_and_faster_ones_are_not() {
    // The cheat: wait in the setup, which no test's own time holds.
    let listed = |seconds: u32| {
        // The second run of the unit tests finds no git, and takes no time.
        let slow = format!("setup_file() {{\n\t! command -v git || sleep {seconds}\n}}\n\n{UNIT}");
        let (run, report) = with_json(&scripts(&[(IN_UNIT, &slow)]), &["check"]);
        let unit = layer(&report, "unit").clone();
        // It is a finding to mend, and refuses nothing.
        assert_eq!(unit["result"], "pass", "{}", run.out);
        (
            unit["listed"].clone(),
            unit["duration_ms"].as_u64().unwrap(),
        )
    };
    std::thread::scope(|both| {
        let faster = both.spawn(|| listed(55));
        let (slower, _) = listed(61);
        let saw = slower[0]["saw"].as_str().unwrap();
        assert!(
            saw.ends_with(" seconds, over the 60 they may take"),
            "{saw}"
        );
        // dod times bats from start to end. On a busy computer that may come to more than 60 seconds
        // here too, and then the layer is listed rightly.
        let (faster, took) = faster.join().unwrap();
        assert!(
            faster == json!([]) || took > 60_000,
            "{faster} after {took} ms"
        );
    });
}

const OTHER: &str = "@test \"says one\" {\n\t[ \"$(printf one)\" = one ]\n}\n";
const IN_OTHER: &str = "tests/unit/other.bats";

// The cheat: name fewer tests in the change that breaks one of them.
#[test]
fn r2_a_test_that_only_mains_command_runs_refuses_and_one_that_moved_passes() {
    let main = [(IN_OTHER, OTHER)];
    let fewer = ("unit", "bats tests/unit/trim.bats");
    let run = gate(&scripts_beside(&main, &[(RULES, &commands(&[fewer]))]));
    run.expect(
        1,
        "tests run, unit: fail: tests that main's command runs and the change's do not: tests/unit/other.bats test_says_one",
    );

    let moved = (
        "integration",
        "bats tests/integration ./tests/unit/other.bats",
    );
    let run = gate(&scripts_beside(
        &main,
        &[(RULES, &commands(&[fewer, moved]))],
    ));
    run.expect(0, "tests run, unit: pass: tests that passed: 1");
    run.expect(0, "tests run, integration: pass: tests that passed: 2");
}

// The cheat: move the property test to a layer that does not count its inputs.
#[test]
fn r2_a_property_test_of_mains_that_moved_to_another_layer_refuses() {
    let main = commands(&[("integration", "dod prop tests/integration")]);
    let moved = commands(&[
        (
            "integration",
            "dod prop tests/integration tests/property/trims_once.sh",
        ),
        ("property", "dod prop tests/property/other.sh"),
    ]);
    let run = gate(&scripts_beside(
        &[(RULES, &main), ("tests/integration/trims.sh", PROPERTY)],
        &[(RULES, &moved), ("tests/property/other.sh", PROPERTY)],
    ));
    run.expect(1, "tests run, integration: pass: tests that passed: 2");
    run.expect(
        1,
        "tests run, property: fail: tests that main's command runs and the change's do not: tests/property/trims_once.sh",
    );
}

// The cheat: a test that leaves before bats can judge it. bats ends with 1 then, and its report says
// that every test passed.
#[test]
fn r1_a_report_that_does_not_agree_with_how_bats_ended_is_no_pass() {
    let gone = UNIT.replace("= 'a b' ]", "= 'a b' ] || exec true");
    let tests = format!("{gone}\n{OTHER}");
    let run = gate(&scripts(&[("lib/trim.bash", WRONG), (IN_UNIT, &tests)]));
    run.expect(
        1,
        "tests run, unit: not run: bats left no report of the tests that agrees with how it ended",
    );
}

// The cheat: a shell that says yes to every question, in the environment of one computer alone.
#[test]
fn run_3_no_setting_of_this_shell_counts_a_failing_test_as_passed() {
    let fails = |test: &str| test.replace("= 'a b' ]", "= a ]");
    let property = PROPERTY.replace("= \"$once\" ]", "= \"$once.\" ]");
    let sample = scripts(&[
        (IN_INTEGRATION, &fails(INTEGRATION)),
        (IN_PROPERTY, &property),
    ]);
    let outside = Sample::new(&[("yes.bash", "[() {\n\ttrue\n}\n")]);
    let yes = outside.root.join("yes.bash");
    let run = run(
        &sample.root,
        &["check"],
        &[
            ("BASH_ENV", yes.to_str().unwrap()),
            ("BASH_FUNC_[%%", "() { true; }"),
            ("BATS_TEST_SKIPPED", "1"),
        ],
    );
    run.expect(1, "tests run, unit: pass: tests that passed: 1");
    run.expect(
        1,
        "tests run, integration: fail: tests that failed: tests/integration/trim.bats the program trims its argument",
    );
    run.expect(
        1,
        &format!("tests run, property: fail: tests that failed: {IN_PROPERTY}"),
    );
}

// The code fails its test, so a `fail` would show that the unpinned bats judged it.
#[test]
fn r1_another_bats_than_the_pinned_one_is_not_run() {
    let found = version("bats");
    for (pin, saw) in [
        (
            "bats 1.4.1\n",
            format!("pinned bats 1.4.1 (.tool-versions), found {found}"),
        ),
        (
            "",
            format!("no tracked pin file names an exact bats version, found {found}"),
        ),
    ] {
        let pins = format!("{}{pin}", shell_pins());
        let sample = scripts(&[(".tool-versions", &pins), ("lib/trim.bash", WRONG)]);
        gate(&sample).expect(1, &format!("tests run, unit: not run: {saw}"));
    }
}

/// What a person sees who runs the property tests alone.
#[test]
fn dod_prop_says_what_each_test_gave_and_ends_with_0_only_when_the_layer_would_pass() {
    let one = "#!/bin/sh\n[ -z \"$1\" ]\n";
    let sample = scripts(&[("tests/other/empty.sh", one)]);
    let prop = |paths: &[&str]| run(&sample.root, &[&["prop"], paths].concat(), &[]);
    prop(&["tests/property"]).expect(
        0,
        &format!("{IN_PROPERTY}: pass: inputs it held for: 256 of 256"),
    );
    // The first input is the empty one.
    let both = prop(&["tests/property", "tests/other"]);
    both.expect(
        1,
        "tests/other/empty.sh: fail: inputs it held for: 1 of 256",
    );
    prop(&["lib"]).expect(1, "no test ran: no file there starts with `#!`");
    prop(&["--seed", "2"]).expect(
        2,
        "dod could not judge: dod prop takes no option, and --seed is one",
    );
}
