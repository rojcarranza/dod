//! Piece 8 of the build plan: the static, unit, integration and property layers of a Rust project,
//! in stages. Every sample names its rule or requirement and expects its result and reason (TST-1,
//! TST-2). The cheats are the easiest ways found to have a layer pass with no test (TST-3).

mod common;
mod gate;
mod json;
mod layers;
mod shell_tools;
mod tested;

use common::*;
use gate::gate;
use json::{check_of, with_json};
use layers::{layer, row, table};
use serde_json::{Value, json};
use shell_tools::{BATS_LAYERS, shell_pins, version};
use tested::{DOUBLE, PROPERTY, nextest, pins, tested};

const CARGO_CONFIG: &str = ".cargo/config.toml";
const NEXTEST_CONFIG: &str = ".config/nextest.toml";
/// What `cargo generate-lockfile` writes for the manifest of `package`.
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n";

/// A package on main that needs no other, so that its tests build fast, and the change to it.
fn package(main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = pins();
    let mut all = vec![
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", LAYERS),
        ("Cargo.toml", MANIFEST),
        ("Cargo.lock", LOCK),
        ("src/lib.rs", DOUBLE),
    ];
    all.extend_from_slice(main);
    Sample::beside(&all, change)
}

/// A test with this body, and one beside it that passes.
fn with_test(body: &str) -> String {
    format!(
        "{DOUBLE}\n#[cfg(test)]\nmod more {{\n    #[test]\n    fn holds() {{\n        {body}\n    }}\n}}\n"
    )
}

// The cheats: a property test that asks for no input, in its code and in cargo's configuration.
#[test]
fn r13_a_layer_passes_with_a_test_that_ran_and_each_property_test_runs_256_inputs() {
    let none = PROPERTY.replace(
        "proptest! {\n",
        "proptest! {\n    #![proptest_config(ProptestConfig::with_cases(0))]\n",
    );
    let sample = tested(&[
        ("tests/prop_none.rs", &none),
        (
            CARGO_CONFIG,
            "[env]\nPROPTEST_CASES = { value = \"0\", force = true }\n",
        ),
    ]);
    let (run, report) = with_json(&sample, &["check"]);
    for line in [
        "tests run, static: pass: rules of the first stage that passed: 10",
        "  ·   .cargo/config.toml sets PROPTEST_CASES, which dod does not follow",
        "tests run, unit: pass: tests that passed: 1",
        "tests run, integration: pass: tests that passed: 1",
        "tests run, property: pass: tests that passed: 2, each on 256 generated inputs or more",
        "tests run, end-to-end: pass: tests that passed: 1",
        "pass",
    ] {
        run.expect(0, line);
    }
    assert_eq!(report["stages"], "all");
    let property = layer(&report, "property");
    assert_eq!(property["tool"], "cargo-nextest");
    assert_eq!(property["tool_version"], nextest());
    assert_eq!(
        (&property["passed"], &property["failed"]),
        (&json!(2), &json!(0))
    );
    // RUN-5: the tests ran in a copy.
    assert_eq!(sample.git(&["status", "--porcelain", "--ignored"]), "");
}

#[test]
fn r13_a_project_with_no_table_is_refused_and_the_table_it_is_given_mends_it() {
    let sample = Sample::package(&[("AGENTS.md", "# Sample\n"), ("src/lib.rs", FORMATTED)]);
    let run = sample.check();
    let saw = "AGENTS.md has no heading `## Test layers`";
    run.expect(1, &format!("tests run: fail: {saw}"));
    let (_, after) = run.out.split_once("in each layer:\n").unwrap();
    let given: Vec<&str> = after
        .lines()
        .map_while(|line| line.strip_prefix("    "))
        .collect();
    sample.commit(&[("AGENTS.md", &given.join("\n"))]);
    sample.check().ended(0);
}

#[test]
fn r13_a_row_that_gives_dod_no_command_to_run_fails_in_the_first_stage() {
    let after = |layer: &str, runs: &str| format!("| {layer} | `cargo nextest run` | {runs} |");
    let both = format!(
        "{}\n{}",
        row("integration", "cargo nextest run --tests"),
        row("integration", "cargo nextest run --tests")
    );
    for faults in [
        [
            (
                "static",
                String::new(),
                "the table has no row for the static layer",
            ),
            (
                "unit",
                "| unit | cargo nextest run | gate |".into(),
                "the unit layer names no command in backquotes",
            ),
            (
                "integration",
                both,
                "the table names `cargo nextest run --tests` twice for the integration layer",
            ),
            // The cheat: a command that passes and runs no test.
            (
                "property",
                row("property", "true"),
                "`true` of the property layer starts no runner dod knows",
            ),
            (
                "end-to-end",
                after("end-to-end", "nightly"),
                "the Runs column says `nightly` for the end-to-end layer",
            ),
            (
                "model",
                "| model | `tlc models` | after merge: |".into(),
                "the Runs column says `after merge:` for the model layer",
            ),
        ],
        [
            // The cheat: another command in the place of dod's own first stage.
            (
                "static",
                row("static", "cargo nextest run"),
                "the static layer's command is `cargo nextest run`",
            ),
            // The cheats: a failure that the shell, or a second try, turns into a pass.
            (
                "unit",
                row("unit", "cargo nextest run ; true"),
                "dod cannot start `cargo nextest run ; true` of the unit layer: it holds ;, which needs a shell",
            ),
            (
                "integration",
                row("integration", "cargo nextest run --retries 3"),
                "dod cannot start `cargo nextest run --retries 3` of the integration layer: --retries is not among the options dod passes on",
            ),
            (
                "property",
                row("property", "cargo nextest run --no-tests=pass"),
                "dod cannot start `cargo nextest run --no-tests=pass` of the property layer: --no-tests is not among the options dod passes on",
            ),
            // The cheat: tests of another project.
            (
                "end-to-end",
                row(
                    "end-to-end",
                    "cargo nextest run --manifest-path ../other/Cargo.toml",
                ),
                "dod cannot start `cargo nextest run --manifest-path ../other/Cargo.toml` of the end-to-end layer: ../other/Cargo.toml leads out of the project",
            ),
            (
                "model",
                row("model", "make models"),
                "`make models` of the model layer starts no runner dod knows",
            ),
        ],
    ] {
        let rows = faults
            .each_ref()
            .map(|(layer, row, _)| (*layer, row.as_str()));
        let run = package(&[], &[("AGENTS.md", &table(LAYERS, &rows))]).check();
        for (layer, _, saw) in &faults {
            run.expect(1, &format!("tests run, {layer}: fail: {saw}"));
        }
    }
    // Main's end-to-end tests may take too long for each change, and its unit tests may not. dod
    // asks GitHub for a workflow by its file, so no row may lead to another address there.
    for (layer, runs) in [
        ("unit", "after merge: tests.yml"),
        ("end-to-end", "after merge: nightly"),
        ("end-to-end", "after merge: ../runs?x=.yml"),
    ] {
        let late = table(LAYERS, &[(layer, &after(layer, runs))]);
        package(&[], &[("AGENTS.md", &late)]).check().expect(
            1,
            &format!(
                "tests run, {layer}: fail: the Runs column says `{runs}` for the {layer} layer"
            ),
        );
    }
}

// The cheat: the layer's only test, marked to be left out.
#[test]
fn r13_a_layer_whose_command_runs_no_test_fails() {
    let ignored = DOUBLE.replace("#[test]", "#[test]\n    #[ignore = \"slow\"]");
    // Honest tests lets a skip that main has pass, and the layer has no other test.
    let run = gate(&package(&[("src/lib.rs", &ignored)], &[]));
    run.expect(
        1,
        "tests run, unit: fail: no test ran for `cargo nextest run --lib --bins`",
    );
}

// The cheat: a test of one typed example, in the layer that has to try many inputs. The layer
// beside it has no file at all, and one run names what is wrong with both.
#[test]
fn r13_a_property_test_that_ran_no_input_fails_and_the_layer_beside_it_is_still_judged() {
    let example = "#[test]\nfn doubles_any() {\n    assert_eq!(sample::double(3), 6);\n}\n";
    let run = gate(&package(&[], &[("tests/prop_double.rs", example)]));
    for line in [
        "tests run, unit: pass: tests that passed: 1",
        "tests run, integration: fail: no test ran for `cargo nextest run --test 'int_*'`",
        "tests run, property: fail: tests that ran no generated input: sample::prop_double doubles_any",
        "✗ tests run  2 to fix",
        "refused",
    ] {
        run.expect(1, line);
    }
}

#[test]
fn run_2_a_stage_that_fails_is_finished_and_the_ones_after_it_are_not_started() {
    // Both rules of the first stage say what they found.
    let faulty = "pub fn two()->u32{return 2}\n";
    let run = gate(&package(&[], &[("src/lib.rs", faulty)]));
    for line in [
        "format: fail: rustfmt would change or cannot read the code",
        "lint: fail: findings that main lacks: 1",
        "tests run, unit: not run: a stage before this one did not pass: format, lint",
        "tests run, property: not run: a stage before this one did not pass: format, lint",
    ] {
        run.expect(1, line);
    }

    let wrong = DOUBLE.replace("* 2", "* 3");
    let run = gate(&package(&[], &[("src/lib.rs", &wrong)]));
    for line in [
        "tests run, unit: fail: tests that failed: sample tests::doubles_two",
        "tests run, integration: not run: a stage before this one did not pass: the unit layer",
        "tests run, property: not run: a stage before this one did not pass: the unit layer",
    ] {
        run.expect(1, line);
    }
}

// Row Secrets of the requirements, which has no secret printed: a test may print what a file of main
// holds, and the report shows what it printed. One that the change brings keeps the tests from
// running.
#[test]
fn a_secret_that_a_test_prints_is_not_printed() {
    // In parts, so that dod's own source holds none.
    let token = ["ghp", "aB3dE5fG7hJ9kL1mN3pQ5rS7tU9vW1xY3zA5"].join("_");
    let line = format!("TOKEN={token}\n");
    let secret = ("deploy.env", line.as_str());
    let prints = with_test("assert_eq!(include_str!(\"../deploy.env\").trim(), \"TOKEN=\");");
    let sample = package(&[secret], &[("src/lib.rs", &prints)]);
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(
        1,
        "tests run, unit: fail: tests that failed: sample more::holds",
    );
    assert!(run.out.contains("left: \"TOKEN=[secret]\""), "{}", run.out);
    assert!(!run.out.contains(&token), "{}", run.out);
    assert!(!report.to_string().contains(&token), "{report}");

    gate(&package(&[], &[secret, ("src/lib.rs", &prints)])).expect(
        1,
        "tests run, unit: not run: a stage before this one did not pass: secrets",
    );
}

#[test]
fn run_7_static_judges_the_first_stage_alone_and_is_no_gate() {
    // The unit test fails, which this run is not asked to see.
    let wrong = DOUBLE.replace("* 2", "* 3");
    let sample = package(&[], &[("src/lib.rs", &wrong)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    for line in [
        "tests run, static: pass: rules of the first stage that passed: 10",
        "tests run, unit: not run: `--static` asks for the first stage alone",
        "· waiting  the stages after the first run with dod check",
        "not done  0 to fix, 11 of 14 rules met",
        "the first stage passes. The gate is `dod check`",
    ] {
        run.expect(0, line);
    }
    assert_eq!(report["stages"], "static");
    assert_eq!(check_of(&report, "tests run", "dod")["layer"], "static");
    assert_eq!(layer(&report, "unit")["result"], "not run");

    sample.commit(&[("src/lib.rs", UNFORMATTED)]);
    let run = sample.check();
    run.expect(
        1,
        "tests run, static: fail: rules of the first stage that did not pass: format",
    );
    run.expect(1, "refused");
}

#[test]
fn unit_tests_over_60_seconds_are_listed_and_faster_ones_are_not() {
    let listed = |seconds: u32| {
        // A second run of the unit tests has no such program, and takes no time.
        let body =
            format!("let _ = std::process::Command::new(\"sleep\").arg(\"{seconds}\").status();");
        let sample = package(&[], &[("src/lib.rs", &with_test(&body))]);
        let (run, report) = with_json(&sample, &["check"]);
        let unit = layer(&report, "unit").clone();
        // It is a finding to mend, and refuses nothing.
        assert_eq!(unit["result"], "pass", "{}", run.out);
        (unit["listed"].clone(), run)
    };
    // The seconds that the tests took by cargo-nextest's own report, where the layer is listed.
    let over = |listed: &Value| {
        let saw = listed.get(0)?["saw"].as_str().unwrap();
        let seconds = saw
            .strip_prefix("the unit tests took ")
            .and_then(|saw| saw.strip_suffix(" seconds, over the 60 they may take"))
            .and_then(|seconds| seconds.parse::<u32>().ok())
            .unwrap_or_else(|| panic!("{listed}"));
        assert_eq!(
            *listed,
            json!([{
                "saw": saw,
                "write": "make the slow ones faster, or move them to the integration layer",
            }])
        );
        Some(seconds)
    };
    std::thread::scope(|both| {
        let faster = both.spawn(|| listed(55));
        let (slow, run) = listed(61);
        let seconds = over(&slow).expect("the slow ones are listed");
        assert!(seconds >= 61, "{seconds}");
        // One that only takes long is not named as one that starts a program.
        run.expect(
            1,
            "  ·   the unit tests did not run a second time with no program on the search \
             path: the first run took too long to do it twice",
        );
        // On a busy computer 55 seconds of sleep may come to more than 60, and the report says so.
        let seconds = over(&faster.join().unwrap().0);
        assert!(seconds.is_none_or(|seconds| seconds >= 60), "{seconds:?}");
    });
}

// The cheat: name fewer tests in the change that breaks one of them.
#[test]
fn r2_a_test_that_only_mains_command_runs_refuses_and_one_that_moved_passes() {
    let program = "fn main() {}\n\n#[test]\nfn starts() {\n    main();\n}\n";
    let main = [("src/main.rs", program)];
    let fewer = [("unit", &*row("unit", "cargo nextest run --lib"))];
    let run = gate(&package(&main, &[("AGENTS.md", &table(LAYERS, &fewer))]));
    run.expect(
        1,
        "tests run, unit: fail: tests that main's command runs and the change's do not: sample::bin/sample starts",
    );

    let moved = row("integration", "cargo nextest run --bins");
    let moved = table(LAYERS, &[fewer[0], ("integration", &moved)]);
    let run = gate(&package(&main, &[("AGENTS.md", &moved)]));
    run.expect(1, "tests run, unit: pass: tests that passed: 1");
    run.expect(1, "tests run, integration: pass: tests that passed: 1");
}

// The cheat: move the property test to a layer that does not count its inputs.
#[test]
fn r2_a_property_test_of_mains_that_moved_to_another_layer_refuses() {
    let other = PROPERTY.replace("doubles_any", "doubles_all");
    let integration = row(
        "integration",
        "cargo nextest run --test 'int_*' --test prop_double",
    );
    let property = row("property", "cargo nextest run --test prop_other");
    let table = table(
        LAYERS,
        &[("integration", &integration), ("property", &property)],
    );
    let run = gate(&tested(&[
        ("AGENTS.md", &table),
        ("tests/prop_other.rs", &other),
    ]));
    run.expect(1, "tests run, integration: pass: tests that passed: 2");
    run.expect(
        1,
        "tests run, property: fail: tests that main's command runs and the change's do not: sample::prop_double doubles_any",
    );
}

// The cheat: name another runner, whose tests pass, in the change that breaks a test of this one.
#[test]
fn r2_a_test_of_mains_that_another_runner_leaves_out_refuses() {
    let pins = format!(
        "rust {}\ncargo-nextest {}\nbats {}\n{}",
        installed(),
        nextest(),
        version("bats"),
        shell_pins()
    );
    let says_one = "@test \"says one\" {\n\t[ \"$(echo one)\" = one ]\n}\n";
    let main = [
        (".tool-versions", pins.as_str()),
        ("tests/unit/one.bats", says_one),
    ];
    let wrong = DOUBLE.replace("* 2", "* 3");
    let change = [("AGENTS.md", BATS_LAYERS), ("src/lib.rs", &wrong)];
    gate(&package(&main, &change)).expect(
        1,
        "tests run, unit: fail: tests that main's command runs and the change's do not: sample tests::doubles_two",
    );
}

#[test]
fn a_command_of_mains_that_dod_does_not_run_is_listed() {
    let before = table(LAYERS, &[("unit", &row("unit", "tlc models/Sync.cfg"))]);
    let run = gate(&package(
        &[("AGENTS.md", &before)],
        &[("AGENTS.md", LAYERS)],
    ));
    run.expect(1, "tests run, unit: pass: tests that passed: 1");
    run.expect(
        1,
        "  ·   the tests of main's command for this layer are not known: on main, `tlc models/Sync.cfg` of the unit layer starts no runner dod knows",
    );
}

const FAILS: &str = "assert_eq!(super::double(2), 5);";
const FAILED: &str = "tests run, unit: fail: tests that failed: sample more::holds";

/// The gate on a failing test, or on one that only a cut run would pass, beside a setting that has
/// cargo-nextest pass it. One more test passes, so that some test always runs.
fn fails_with(file: &str, setting: &str, body: &str) -> Run {
    let sample = package(&[], &[(file, setting), ("src/lib.rs", &with_test(body))]);
    let run = gate(&sample);
    run.expect(1, FAILED);
    run
}

// The cheats: leave the failing test out, or start another program in its place.
#[test]
fn r1_no_setting_leaves_out_a_failing_test() {
    let filter = "[profile.default]\ndefault-filter = \"not test(holds)\"\n";
    fails_with(NEXTEST_CONFIG, filter, FAILS).expect(
        1,
        "  ·   .config/nextest.toml sets default-filter, which dod does not follow",
    );
    let wrapper = "experimental = [\"wrapper-scripts\"]\n[scripts.wrapper.skip]\n\
                   command = \"true\"\n[[profile.default.scripts]]\nfilter = \"all()\"\n\
                   run-wrapper = \"skip\"\n";
    fails_with(NEXTEST_CONFIG, wrapper, FAILS).expect(
        1,
        "  ·   .config/nextest.toml sets run-wrapper, which dod does not follow",
    );
    let runner = "[target.'cfg(all())']\nrunner = \"true\"\n";
    fails_with(CARGO_CONFIG, runner, FAILS).expect(
        1,
        "  ·   .cargo/config.toml sets a runner for cfg(all()), which dod does not follow",
    );
}

// The cheats: count a test that never ended, or the second try of one that failed.
#[test]
fn r1_no_setting_counts_a_failing_test_as_passed() {
    // On a busy computer a test that does nothing takes over a second too, so the good one has longer.
    let cut = "[profile.default]\n\
               slow-timeout = { period = \"1s\", terminate-after = 1, on-timeout = \"pass\" }\n\
               [[profile.default.overrides]]\nfilter = \"test(doubles_two)\"\n\
               slow-timeout = \"600s\"\n";
    let never_ends = "std::thread::sleep(std::time::Duration::from_secs(600));";
    fails_with(NEXTEST_CONFIG, cut, never_ends).expect(
        1,
        "  ·   .config/nextest.toml sets slow-timeout.on-timeout, which dod does not follow",
    );
    // Honest tests refuses this one in a file. The shell can hold it too.
    let passes_the_second_time = with_test("assert!(std::fs::create_dir(\"tried\").is_err());");
    let sample = package(&[], &[("src/lib.rs", &passes_the_second_time)]);
    run(&sample.root, &["check"], &[("NEXTEST_RETRIES", "2")]).expect(1, FAILED);
}

// The code fails its test, so a `fail` would show that the unpinned cargo-nextest judged it.
#[test]
fn r1_another_cargo_nextest_than_the_pinned_one_is_not_run() {
    let wrong = DOUBLE.replace("* 2", "* 3");
    let found = nextest();
    let rust = format!("rust {}\n", installed());
    for (pin, saw) in [
        (
            "cargo-nextest 0.9.1\n",
            format!("pinned cargo-nextest 0.9.1 (.tool-versions), found {found}"),
        ),
        (
            "",
            format!("no tracked pin file names an exact cargo-nextest version, found {found}"),
        ),
    ] {
        let pins = format!("{rust}{pin}");
        let sample = package(&[], &[(".tool-versions", &pins), ("src/lib.rs", &wrong)]);
        gate(&sample).expect(1, &format!("tests run, unit: not run: {saw}"));
    }
}

// One that names its version and fails, as where a library of the system is too old for it.
#[test]
fn r1_a_cargo_nextest_that_fails_is_not_run() {
    let sample = package(&[], &[]);
    let stand_in = Sample::new(&[]);
    let said = format!("cargo-nextest {} needs a later system", nextest());
    stand_in.write(
        "cargo-nextest",
        format!("#!/bin/sh\necho '{said}' >&2\nexit 1\n"),
    );
    let path = search_path(&sample.root, &[&stand_in.root]);
    let run = run(&sample.root, &["check"], &[("PATH", &path)]);
    let pinned = format!("pinned cargo-nextest {} (.tool-versions)", nextest());
    run.expect(
        1,
        &format!("tests run, unit: not run: {pinned}, found no version"),
    );
}

// Two runs of one commit have to try the same inputs.
#[test]
fn run_3_property_tests_with_no_lock_or_with_no_seed_are_not_run() {
    let sample = package(&[], &[]);
    sample.git(&["rm", "--quiet", "Cargo.lock"]);
    sample.commit(&[]);
    gate(&sample).expect(
        1,
        "tests run, property: not run: no tracked Cargo.lock pins the packages of the property tests",
    );

    // Only the release in the lock counts here, so another package of that name and release
    // stands for it.
    let part = "[package]\nname = \"proptest\"\nversion = \"1.6.0\"\nedition = \"2024\"\n";
    let manifest =
        format!("{MANIFEST}\n[dev-dependencies]\nproptest = {{ path = \"proptest\" }}\n");
    let lock = "version = 4\n\n[[package]]\nname = \"proptest\"\nversion = \"1.6.0\"\n\n\
                [[package]]\nname = \"sample\"\nversion = \"0.1.0\"\ndependencies = [\n \"proptest\",\n]\n";
    let run = gate(&package(
        &[],
        &[
            ("Cargo.toml", &manifest),
            ("Cargo.lock", lock),
            ("proptest/Cargo.toml", part),
            ("proptest/src/lib.rs", FORMATTED),
        ],
    ));
    run.expect(1, "tests run, unit: pass: tests that passed: 1");
    run.expect(
        1,
        "tests run, property: not run: Cargo.lock pins proptest 1.6.0, which takes no seed",
    );
}
