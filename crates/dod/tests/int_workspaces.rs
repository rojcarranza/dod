//! Issue "A layer runs the tests of one Cargo workspace only": a layer has a row for each command
//! that it names, so a project names the tests of each of its workspaces. Every sample names its
//! rule or requirement and expects its result and reason (TST-1, TST-2). The cheats are the easiest
//! ways found to have a second row hide a test that failed or is gone (TST-3).

mod common;
mod gate;
mod json;
mod kept;
mod layers;
mod tested;

use common::*;
use gate::gate;
use json::{check_of, with_json};
use kept::{gate_on, kept, on_systems};
use layers::{layer, row, table};
use serde_json::{Value, json};
use tested::{DOUBLE, pins, tested};

const RULES: &str = "AGENTS.md";
const VOICE: &str = "cargo nextest run --lib --manifest-path voice/Cargo.toml";
/// What `cargo generate-lockfile` writes for the first package.
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n";
/// Ten lines, of which the one test runs all.
const SPEAKS: &str = "\
pub fn words(n: u32) -> u32 {
    n * 3
}

#[cfg(test)]
mod tests {
    #[test]
    fn three_words() {
        assert_eq!(super::words(1), 3);
    }
}
";

/// The table with one more row for the unit layer.
fn two_rows(command: &str) -> String {
    let own = row("unit", "cargo nextest run --lib --bins");
    let both = format!("{own}\n{}", row("unit", command));
    table(LAYERS, &[("unit", &both)])
}

/// The second workspace, with a unit test of its own.
fn voice() -> [(&'static str, String); 3] {
    let manifest = MANIFEST.replace("sample", "voice") + "\n[workspace]\n";
    [
        ("voice/Cargo.toml", manifest),
        ("voice/Cargo.lock", LOCK.replace("sample", "voice")),
        ("voice/src/lib.rs", SPEAKS.into()),
    ]
}

/// Main holds the second workspace beside a package with a test in the unit layer alone, which
/// needs no other package and so builds fast.
fn voiced(rules: &str, change: &[(&str, &str)]) -> Sample {
    let (voice, pins) = (voice(), pins());
    let mut main = vec![
        (".tool-versions", pins.as_str()),
        (RULES, rules),
        ("Cargo.toml", MANIFEST),
        ("Cargo.lock", LOCK),
        ("src/lib.rs", DOUBLE),
    ];
    main.extend(voice.iter().map(|(name, text)| (*name, text.as_str())));
    Sample::beside(&main, change)
}

/// The second workspace with a function that a test of its own runs.
fn louder() -> String {
    let louder = "pub fn louder(n: u32) -> u32 {\n    words(n) + 1\n}\n";
    let test =
        "    #[test]\n    fn one_louder() {\n        assert_eq!(super::louder(1), 4);\n    }\n";
    let own = SPEAKS.replace("mod tests {\n", &format!("mod tests {{\n{test}\n"));
    format!("{louder}\n{own}")
}

fn unit_checks(report: &Value) -> Vec<&Value> {
    let checks = report["checks"].as_array().unwrap().iter();
    checks.filter(|check| check["layer"] == "unit").collect()
}

// The fault and what mends it: a change that brings the second workspace, without and with a row for
// it.
#[test]
fn chg_2_a_line_that_a_test_of_a_second_workspace_runs_counts_as_tested() {
    let (voice, both) = (voice(), two_rows(VOICE));
    let mut change: Vec<_> = voice
        .iter()
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    let run = gate(&tested(&change));
    run.expect(1, "coverage: fail: a test ran 0 of 2 changed lines of code (0.0%), and the target is 100%. Of the whole project's, 9 of 9 ran (100.0%)");

    change.push((RULES, &both));
    let (run, report) = with_json(&tested(&change), &["check"]);
    for line in [
        "tests run, unit, `cargo nextest run --lib --bins`: pass: tests that passed: 1",
        &format!("tests run, unit, `{VOICE}`: pass: tests that passed: 1"),
        "coverage: pass: a test ran 6 of 6 changed lines of code (100.0%), and the target is 100%. Of the whole project's, 15 of 15 ran (100.0%)",
    ] {
        run.expect(0, line);
    }
    let units = unit_checks(&report);
    let commands: Vec<&Value> = units.iter().map(|check| &check["command"]).collect();
    assert_eq!(commands, ["cargo nextest run --lib --bins", VOICE]);
    // A layer with one command is told as before.
    assert_eq!(layer(&report, "integration")["command"], Value::Null);
    let coverage = check_of(&report, "coverage", "cargo-llvm-cov");
    assert_eq!(
        (&coverage["passed"], &coverage["failed"]),
        (&json!(6), &json!(0))
    );
}

// The cheats: a test of one workspace that fails, or a command that finds no test, beside a command
// whose tests pass.
#[test]
fn r13_each_command_of_a_layer_needs_a_test_that_ran_and_every_one_to_pass() {
    let wrong = SPEAKS.replace("* 3", "* 4");
    let run = gate(&voiced(&two_rows(VOICE), &[("voice/src/lib.rs", &wrong)]));
    run.expect(
        1,
        &format!("tests run, unit, `{VOICE}`: fail: tests that failed: voice tests::three_words"),
    );
    run.expect(
        1,
        "tests run, integration: not run: a stage before this one did not pass: the unit layer",
    );
    // The first workspace's, whose command stands before one that passes.
    let wrong = DOUBLE.replace("* 2", "* 3");
    let run = gate(&voiced(&two_rows(VOICE), &[("src/lib.rs", &wrong)]));
    run.expect(
        1,
        &format!("tests run, unit, `{VOICE}`: pass: tests that passed: 1"),
    );
    run.expect(1, "tests run, unit, `cargo nextest run --lib --bins`: fail: tests that failed: sample tests::doubles_two");

    let none = SPEAKS.split("\n#[cfg(test)]").next().unwrap();
    let run = gate(&voiced(&two_rows(VOICE), &[("voice/src/lib.rs", none)]));
    run.expect(
        1,
        &format!("tests run, unit, `{VOICE}`: fail: no test ran for `{VOICE}`"),
    );
}

// cargo-nextest leaves a report for each profile, and dod reads the one of the command that ran.
// The third command has the first one's profile, so whichever report were read first, one of the
// last two would give the tests of another.
#[test]
fn r13_a_command_with_a_profile_of_its_own_is_judged_by_its_own_report() {
    let quick = format!("{VOICE} --profile quick");
    let (first, third) = ("cargo nextest run --lib --bins", "cargo nextest run --lib");
    let rows = [first, &quick, third].map(|command| row("unit", command));
    let rules = table(LAYERS, &[("unit", &rows.join("\n"))]);
    let change = [
        ("voice/.config/nextest.toml", "[profile.quick]\n"),
        ("voice/src/lib.rs", &louder()),
    ];
    let run = gate(&voiced(&rules, &change));
    for (command, passed) in [(first, 1), (&*quick, 2), (third, 1)] {
        let line = format!("tests run, unit, `{command}`: pass: tests that passed: {passed}");
        run.expect(1, &line);
    }
}

// The cheat: take the second row out in the change that breaks a test of it.
#[test]
fn r2_a_row_of_mains_that_the_change_takes_out_refuses_unless_another_runs_its_tests() {
    let wrong = SPEAKS.replace("* 3", "* 4");
    let change = [(RULES, LAYERS), ("voice/src/lib.rs", wrong.as_str())];
    gate(&voiced(&two_rows(VOICE), &change)).expect(
        1,
        "tests run, unit: fail: tests that main's command runs and the change's do not: voice tests::three_words",
    );

    // The rows stand the other way round, and one of them names the same tests in other words.
    let again = format!("{VOICE} --locked");
    let other = format!(
        "{}\n{}",
        row("unit", &again),
        row("unit", "cargo nextest run --lib --bins")
    );
    let other = table(LAYERS, &[("unit", &other)]);
    let run = gate(&voiced(&two_rows(VOICE), &[(RULES, &other)]));
    run.expect(
        1,
        &format!("tests run, unit, `{again}`: pass: tests that passed: 1"),
    );
}

// Only the second of main's rows is one that dod cannot start, so nobody knows its tests.
#[test]
fn r2_a_row_of_mains_that_dod_cannot_start_is_listed_beside_one_that_it_can() {
    let run = gate(&voiced(
        &two_rows("tlc models/Sync.cfg"),
        &[(RULES, LAYERS)],
    ));
    run.expect(1, "tests run, unit: pass: tests that passed: 1");
    run.expect(
        1,
        "  ·   the tests of main's command for this layer are not known: on main, `tlc models/Sync.cfg` of the unit layer starts no runner dod knows",
    );
}

#[test]
fn r13_rows_of_a_layer_that_go_wrong_together_fail_in_the_first_stage() {
    let twice = |one: &str, other: &str| format!("{one}\n{other}");
    let one = row("end-to-end", "cargo nextest run --test one");
    let waits = "| end-to-end | `cargo nextest run --test two` | after merge: e2e.yml |";
    let first_stage = row("static", "dod check --static");
    let faults = [
        (
            "unit",
            twice(&row("unit", VOICE), &row("unit", VOICE)),
            &*format!("the table names `{VOICE}` twice for the unit layer"),
        ),
        (
            "end-to-end",
            twice(&one, waits),
            "the rows of the end-to-end layer do not run in one place",
        ),
        (
            "static",
            twice(&first_stage, &first_stage),
            "the table has more than one row for the static layer",
        ),
        (
            "integration",
            "| integration | `cargo nextest run --test a`, `cargo nextest run --test b` | gate |"
                .into(),
            "the integration layer names more than one command",
        ),
    ];
    let rows = faults
        .each_ref()
        .map(|(layer, rows, _)| (*layer, rows.as_str()));
    let wrong = table(LAYERS, &rows);
    let run = Sample::package(&[("src/lib.rs", UNFORMATTED), (RULES, &wrong)]).check();
    for (layer, _, saw) in &faults {
        run.expect(1, &format!("tests run, {layer}: fail: {saw}"));
    }
    let mend = "and give each further one a row of its own";
    assert!(run.out.contains(mend), "{}", run.out);
    // Beside whatever else that stage finds, and two sound rows are no fault.
    assert!(run.out.contains("\nformat: fail: "), "{}", run.out);
    let sound = two_rows(VOICE);
    let run = Sample::package(&[("src/lib.rs", FORMATTED), (RULES, &sound)]).check();
    run.expect(
        0,
        "tests run, static: pass: rules of the first stage that passed: 10",
    );
}

// Two checks of one layer stay two where the results of several systems come together, and what
// each lists stays with it.
#[test]
fn r11_a_command_that_fails_on_one_system_alone_is_named_with_it() {
    let rules = on_systems("linux, macos", &two_rows(VOICE));
    let broken = SPEAKS.replace(
        "assert_eq!(super::words(1), 3);",
        "assert_ne!(std::env::var(\"SAMPLE_SYSTEM\").as_deref(), Ok(\"macos\"));",
    );
    let sample = voiced(&rules, &[("voice/src/lib.rs", &broken)]);
    let (_, linux) = gate_on(&sample, "linux");
    let (_, mut macos) = gate_on(&sample, "macos");
    // As dod lists it of a unit layer that is slow on one system.
    let slow = "the unit tests took 75 seconds, over the 60 they may take";
    let checks = macos["checks"].as_array_mut().unwrap().iter_mut();
    for check in checks.filter(|check| check["command"] == VOICE) {
        check["listed"] = json!([{ "saw": slow, "write": "make the slow ones faster" }]);
    }
    let folder = kept(&sample, "results", &[&linux, &macos]);
    let (run, report) = with_json(&sample, &["join", folder.to_str().unwrap()]);
    let units = unit_checks(&report);
    let is_told = |check: &&&Value| check["listed"].to_string().contains(slow);
    let told: Vec<&Value> = units
        .iter()
        .filter(is_told)
        .map(|check| &check["command"])
        .collect();
    assert_eq!(told, [VOICE]);
    for line in [
        "tests run, unit, `cargo nextest run --lib --bins`: pass: tests that passed: 1",
        &format!("tests run, unit, `{VOICE}` on linux: pass: tests that passed: 1"),
        &format!(
            "tests run, unit, `{VOICE}` on macos: fail: tests that failed: voice tests::three_words"
        ),
    ] {
        run.expect(1, line);
    }
}
