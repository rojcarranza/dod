//! Piece 18 of the build plan: fuzz, smoke and contract tests (SET-7). Every sample names its rule
//! or requirement and expects its result and reason (TST-1, TST-2). The cheats are the easiest ways
//! found to ship with none of them (TST-3).

mod asks;
mod common;
mod gate;
mod json;
mod layers;
mod models;
mod opened;
mod program;
mod scripts;
mod shell_tools;
mod tested;

use std::process::Command;

use common::*;
use gate::gate;
use json::{check_of, with_json};
use layers::{layer, row, table};
use models::MODELS;
use opened::Opened;
use program::{PROGRAM, STARTS};
use scripts::scripts_beside;
use shell_tools::{BATS_LAYERS, shell_pins};
use tested::{DOUBLE, END_TO_END, INTEGRATION, manifest, pins, subcommand, tested, tested_beside};

/// A second function, which goes before the first one's test.
const HALF: &str = "pub fn half(n: u32) -> u32 {\n    n / 2\n}\n\n";
const ANY: &str = "#!/bin/sh\n[ \"$1\" = \"$1\" ]\n";
/// What `cargo generate-lockfile` writes for a package that needs no other.
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n";
const CONTRACT_BROKEN: &str =
    "tests run, contract: fail: libraries that break main's contract: Cargo.toml sample";

/// The same manifest, with nothing that keeps a registry from taking the package.
fn published(manifest: &str) -> String {
    manifest.replace("publish = false\n", "")
}

/// main holds a library that a registry may take, with a test in each layer, all of which pass.
/// Scripts stand in the layers whose tests would need another package for their inputs, so it builds
/// fast. `on_main` adds to main's files or stands in for some, and the branch adds `change`.
fn library(on_main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = format!(
        "{}{}cargo-semver-checks {}\n",
        pins(),
        shell_pins(),
        subcommand("semver-checks")
    );
    let rules = table(
        LAYERS,
        &[
            ("property", &row("property", "dod prop tests/property")),
            ("fuzz", &row("fuzz", "dod prop --bytes tests/fuzz")),
        ],
    );
    let manifest = published(MANIFEST);
    let mut main = vec![
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", &rules),
        ("Cargo.toml", &manifest),
        ("Cargo.lock", LOCK),
        ("src/lib.rs", DOUBLE),
        ("tests/int_double.rs", INTEGRATION),
        ("tests/e2e_double.rs", END_TO_END),
        ("tests/smoke_double.rs", INTEGRATION),
        ("tests/contract_double.rs", INTEGRATION),
        ("tests/property/any.sh", ANY),
        ("tests/fuzz/any.sh", ANY),
    ];
    main.extend_from_slice(&MODELS);
    main.extend_from_slice(on_main);
    Sample::beside(&main, change)
}

/// What the report says of the three kinds, in the order it says it.
fn of_kinds(run: &Run) -> Vec<&str> {
    let lines = run.out.lines();
    let lines = lines.filter_map(|line| line.strip_prefix("tests run, "));
    let is_one = |line: &&str| {
        let mut kinds = ["fuzz: ", "smoke: ", "contract: "].iter();
        kinds.any(|kind| line.starts_with(kind))
    };
    lines.filter(is_one).collect()
}

// The cheats: a fuzz test that asks for no input, in its code and in cargo's configuration.
#[test]
fn r13_each_kind_passes_with_a_test_that_ran_and_each_fuzz_test_runs_256_inputs() {
    let none = "\
#[test]
fn doubles_nothing() {
    bolero::check!()
        .with_iterations(0)
        .for_each(|bytes: &[u8]| {
            let _ = sample::double(bytes.len() as u32);
        });
}
";
    let pins = format!(
        "{}cargo-semver-checks {}\n",
        pins(),
        subcommand("semver-checks")
    );
    let manifest = published(&manifest());
    let sample = tested_beside(
        &[
            (".tool-versions", &pins),
            ("Cargo.toml", &manifest),
            ("src/main.rs", PROGRAM),
            ("tests/smoke_starts.rs", STARTS),
            ("tests/contract_prints.rs", STARTS),
        ],
        &[
            // An addition breaks nobody, and needs no other version.
            ("src/lib.rs", &format!("{HALF}{DOUBLE}")),
            ("tests/fuzz_none.rs", none),
            (
                ".cargo/config.toml",
                "[env]\nBOLERO_RANDOM_TEST_TIME_MS = { value = \"0\", force = true }\n",
            ),
        ],
    );
    let (run, report) = with_json(&sample, &["check"]);
    assert_eq!(
        of_kinds(&run),
        [
            "fuzz: pass: tests that passed: 2, each on 256 generated inputs or more",
            "smoke: pass: tests that passed: 1",
            "contract: pass: libraries that keep main's contract: 1",
            "contract: pass: tests that passed: 1",
        ],
        "{}",
        run.out
    );
    assert!(
        run.out.contains(
            "  ·   .cargo/config.toml sets BOLERO_RANDOM_TEST_TIME_MS, which dod does not follow"
        ),
        "{}",
        run.out
    );
    let contract = check_of(&report, "tests run", "cargo-semver-checks");
    assert_eq!(contract["layer"], "contract");
    assert_eq!(contract["tool_version"], subcommand("semver-checks"));
    assert_eq!(layer(&report, "fuzz")["tool"], "cargo-nextest");
    // CHG-4: a fuzz test that asserts nothing still checks that the code does not crash.
    let honest = check_of(&report, "honest tests", "dod");
    assert_eq!(honest["result"], "pass");
    assert_eq!(honest["listed"], serde_json::json!([]));
    // RUN-5: the tests ran in a copy, and so did what gave them their inputs.
    assert_eq!(sample.git(&["status", "--porcelain", "--ignored"]), "");
}

// The cheat: a test of one typed example, in the layer that has to try many inputs.
#[test]
fn r13_a_fuzz_test_that_fails_or_that_ran_no_input_refuses() {
    let first = "pub fn first(text: &str) -> &str {\n    text.get(..1).unwrap()\n}\n\n";
    let reads = "\
#[test]
fn reads_what_comes_in() {
    bolero::check!().for_each(|bytes: &[u8]| {
        if let Ok(text) = std::str::from_utf8(bytes) {
            sample::first(text);
        }
    });
}
";
    let run = gate(&tested(&[
        ("src/lib.rs", &format!("{first}{DOUBLE}")),
        ("tests/fuzz_first.rs", reads),
        ("tests/fuzz_example.rs", INTEGRATION),
    ]));
    run.expect(
        1,
        "tests run, fuzz: fail: tests that failed: sample::fuzz_first reads_what_comes_in; tests that ran no generated input: sample::fuzz_example doubles_three",
    );
    run.opens(1, "src/lib.rs:2", "reads_what_comes_in");
    // It shows what came in, which is all that tells one failing input from another.
    assert!(run.out.contains("    Input:\n"), "{}", run.out);
}

#[test]
fn r13_a_script_is_given_raw_bytes_and_the_report_gives_the_command_that_fails_again() {
    // No argument can hold the byte that it fails on.
    let rejects = "#!/bin/sh\n[ \"$(tr -d -c '\\0' | wc -c)\" -eq 0 ]\n";
    let run = gate(&scripts_beside(&[], &[("README.md", "# Trim\n")]));
    assert_eq!(
        of_kinds(&run),
        [
            "fuzz: pass: tests that passed: 1, each on 256 generated inputs or more",
            "smoke: pass: tests that passed: 1",
            "contract: pass: tests that passed: 1",
        ],
        "{}",
        run.out
    );

    let sample = scripts_beside(&[], &[("tests/fuzz/rejects.sh", rejects)]);
    let run = gate(&sample);
    run.expect(
        1,
        "tests run, fuzz: fail: tests that failed: tests/fuzz/rejects.sh",
    );
    let again = run.out.lines().find_map(|line| {
        let (_, command) = line.split_once("and this runs it again: ")?;
        Some(command)
    });
    let ended = Command::new("bash")
        .current_dir(&sample.root)
        .args(["-c", again.unwrap()])
        .status();
    assert_eq!(ended.unwrap().code(), Some(1), "{again:?}");

    let alone = common::run(&sample.root, &["prop", "--bytes", "tests/fuzz"], &[]);
    alone.expect(
        1,
        "tests/fuzz/any_bytes.sh: pass: inputs it held for: 256 of 256",
    );
}

/// What each kind needs, and what each lacks of it.
#[test]
fn r9_each_kind_is_asked_for_and_is_set_aside_only_on_its_condition() {
    const FUZZ: &str = "fuzz: fail: the table has no row for the fuzz layer";
    const SMOKE: &str = "smoke: fail: the table has no row for the smoke layer";
    const PROGRAMS: &str =
        "contract: fail: the table has no row for the contract layer of programs and scripts";
    const LIBRARIES: &str =
        "contract: fail: the table has no row for the contract layer of libraries";
    let none = table(LAYERS, &[("fuzz", ""), ("smoke", ""), ("contract", "")]);
    let (private, published) = (MANIFEST, published(MANIFEST));
    let library = ("src/lib.rs", FORMATTED);
    let words = ("README.md", "# Sample\n");
    for (main, change, expected) in [
        (
            private,
            vec![words],
            vec![
                FUZZ,
                "smoke: does not apply: no package has a program or may go to a registry, and no tracked script starts with `#!`",
                "contract: does not apply: no package has a program, no library may go to a registry, and no tracked script starts with `#!`",
            ],
        ),
        (
            private,
            vec![("Cargo.toml", &*published)],
            vec![FUZZ, SMOKE, LIBRARIES],
        ),
        (
            private,
            vec![("src/main.rs", "fn main() {}\n")],
            vec![FUZZ, SMOKE, PROGRAMS],
        ),
        (private, vec![("tool.sh", ANY)], vec![FUZZ, SMOKE, PROGRAMS]),
        // The cheat: stop publishing the library in the change that breaks it.
        (
            &*published,
            vec![("Cargo.toml", private)],
            vec![FUZZ, SMOKE, LIBRARIES],
        ),
    ] {
        let pins = format!("{}{}", pins(), shell_pins());
        let main = [
            ("AGENTS.md", &*none),
            (".tool-versions", &pins),
            ("Cargo.toml", main),
            library,
        ];
        let run = Sample::beside(&main, &change).check();
        assert_eq!(of_kinds(&run), expected, "{}", run.out);
    }

    // What cargo cannot read may have a program.
    let sample = Sample::package(&[("Cargo.toml", "[package\n"), ("src/lib.rs", UNFORMATTED)]);
    let run = sample.check();
    let waits = "not run: `--static` asks for the first stage alone";
    let kinds = ["fuzz", "smoke", "contract"].map(|kind| format!("{kind}: {waits}"));
    assert_eq!(of_kinds(&run), kinds, "{}", run.out);
}

// The cheats: a fuzz test that no raw byte reaches, a program's exit code in the place of a test, a
// library left out of the comparison, and a kind that waits until the change is on main.
#[test]
fn r13_a_row_that_asks_less_of_a_kind_fails_in_the_first_stage() {
    let after =
        |kind: &str, command: &str| format!("| {kind} | `{command}` | after merge: a.yml |");
    let of_programs = "cargo nextest run --test 'contract_*'";
    for faults in [
        [
            (
                "fuzz",
                row("fuzz", "dod prop tests/fuzz"),
                "`dod prop tests/fuzz` of the fuzz layer starts no runner that gives its tests raw bytes",
            ),
            (
                "smoke",
                row("smoke", "cargo run -- --version"),
                "`cargo run -- --version` of the smoke layer starts no runner dod knows",
            ),
            (
                "contract | `cargo semver-checks`",
                row("contract", "cargo semver-checks --exclude sample"),
                "`cargo semver-checks --exclude sample` of the contract layer of libraries has an option, and dod passes none on",
            ),
        ],
        [
            (
                "fuzz",
                after("fuzz", "cargo nextest run --test 'fuzz_*'"),
                "the Runs column says `after merge: a.yml` for the fuzz layer",
            ),
            (
                "smoke",
                after("smoke", "cargo nextest run --test 'smoke_*'"),
                "the Runs column says `after merge: a.yml` for the smoke layer",
            ),
            (
                &format!("contract | `{of_programs}`"),
                after("contract", of_programs),
                "the Runs column says `after merge: a.yml` for the contract layer of programs and scripts",
            ),
        ],
    ] {
        let rows = faults.each_ref().map(|(start, row, _)| (*start, &**row));
        let program = ("src/main.rs", "fn main() {}\n");
        let rules = table(LAYERS, &rows);
        let run = library(&[], &[("AGENTS.md", &rules), program]).check();
        let expected = faults.each_ref().map(|(start, _, saw)| {
            let kind = start.split(' ').next().unwrap();
            format!("{kind}: fail: {saw}")
        });
        let failed: Vec<&str> = of_kinds(&run)
            .into_iter()
            .filter(|line| line.contains(": fail: "))
            .collect();
        assert_eq!(failed, expected, "{}", run.out);
    }
    // The cheat: a script in the property layer that is given its input where it does not look.
    let bytes = row("property", "dod prop --bytes tests/property");
    let rules = table(LAYERS, &[("property", &bytes)]);
    library(&[], &[("AGENTS.md", &rules)]).check().expect(
        1,
        "tests run, property: fail: `dod prop --bytes tests/property` of the property layer gives its tests raw bytes, which is for the fuzz layer",
    );
}

// The cheat: move the fuzz test to a layer that gives it no raw byte.
#[test]
fn r2_a_fuzz_test_of_mains_that_moved_to_another_layer_refuses() {
    let rules = table(
        BATS_LAYERS,
        &[
            (
                "property",
                &row(
                    "property",
                    "dod prop tests/property tests/fuzz/any_bytes.sh",
                ),
            ),
            ("fuzz", &row("fuzz", "dod prop --bytes tests/fuzz/other.sh")),
        ],
    );
    let change = [("AGENTS.md", &*rules), ("tests/fuzz/other.sh", ANY)];
    let run = gate(&scripts_beside(&[], &change));
    run.expect(
        1,
        "tests run, property: pass: tests that passed: 2, each on 256 generated inputs or more",
    );
    run.expect(
        1,
        "tests run, fuzz: fail: tests that main's command runs and the change's do not: tests/fuzz/any_bytes.sh",
    );
}

/// The branch takes `half` out of main's library, under this version and with these words more in
/// the manifest.
fn without_half(version: &str, more: &str) -> Sample {
    let manifest = published(MANIFEST).replace("0.1.0", version);
    let lock = LOCK.replace("0.1.0", version);
    let log = format!("# Changelog\n\n## {version}\n\nIt halves nothing any more.\n");
    let notes =
        format!("# {version}\n\nIt halves nothing.\n\n## Roll back\n\nInstall 0.1.0 again.\n");
    library(
        &[("src/lib.rs", &format!("{HALF}{DOUBLE}"))],
        &[
            ("src/lib.rs", DOUBLE),
            ("Cargo.toml", &format!("{manifest}{more}")),
            ("Cargo.lock", &lock),
            ("CHANGELOG.md", &log),
            (&format!("docs/releases/{version}.md"), &notes),
        ],
    )
}

// The cheats: tell the tool to pass over the break, and stop publishing the library.
#[test]
fn set_7_a_library_that_breaks_mains_contract_refuses_unless_its_version_says_so() {
    let allows = "publish = false\n\n[package.metadata.cargo-semver-checks.lints]\nfunction_missing = \"allow\"\n";
    let run = gate(&without_half("0.1.0", allows));
    run.expect(1, CONTRACT_BROKEN);
    run.expect(
        1,
        "  ·   Cargo.toml sets cargo-semver-checks, which dod does not follow",
    );
    run.opens(1, "Cargo.toml", "sample");
    assert!(run.out.contains("function sample::half, "), "{}", run.out);

    // The next version that a user of 0.1.0 gets by itself, and the first that one does not.
    gate(&without_half("0.1.1", "")).expect(1, CONTRACT_BROKEN);
    gate(&without_half("0.2.0", "")).expect(
        0,
        "tests run, contract: pass: libraries that keep main's contract: 1",
    );
}

// Under another name a library has no contract that dod could read, and neither has one that did
// not build.
#[test]
fn set_7_a_library_that_main_shows_no_contract_of_is_listed() {
    let passes = "tests run, contract: pass: libraries that keep main's contract: 1";
    let renamed = published(MANIFEST).replace("\"sample\"", "\"other\"");
    let run = gate(&library(
        &[],
        &[
            (
                "Cargo.toml",
                &format!("{renamed}\n[lib]\nname = \"sample\"\n"),
            ),
            ("Cargo.lock", &LOCK.replace("sample", "other")),
        ],
    ));
    for line in [
        passes,
        "  ·   main has the library sample for a registry, and the change has none",
        "  ·   main has no library other for a registry, so its contract starts with this change",
    ] {
        run.expect(0, line);
    }

    let broken = DOUBLE.replace("n: u32", "n: Missing");
    let run = gate(&library(
        &[("src/lib.rs", &broken)],
        &[("src/lib.rs", DOUBLE)],
    ));
    for line in [
        passes,
        "  ·   cargo-semver-checks cannot read main's sample, so nothing shows whether the change keeps its contract",
    ] {
        run.expect(0, line);
    }
}

// The library breaks its contract, so a `fail` would show that the unpinned tool judged it.
#[test]
fn r1_another_cargo_semver_checks_than_the_pinned_one_is_not_run() {
    let found = subcommand("semver-checks");
    let others = format!("{}{}", pins(), shell_pins());
    for (pin, saw) in [
        (
            "cargo-semver-checks 0.1.0\n",
            format!("pinned cargo-semver-checks 0.1.0 (.tool-versions), found {found}"),
        ),
        (
            "",
            format!(
                "no tracked pin file names an exact cargo-semver-checks version, found {found}"
            ),
        ),
    ] {
        let sample = without_half("0.1.0", "");
        sample.commit(&[(".tool-versions", &format!("{others}{pin}"))]);
        let run = gate(&sample);
        run.expect(1, &format!("tests run, contract: not run: {saw}"));
        // A project that copies the fix has to be able to install what it names.
        if pin.is_empty() {
            run.expect(
                1,
                &format!(
                    "  write: `\"github:obi1kenobi/cargo-semver-checks\" = \"{found}\"` under `[tools]` in mise.toml, and commit it"
                ),
            );
        }
    }
}

// Two runs of one commit have to try the same inputs.
#[test]
fn run_3_fuzz_tests_with_no_lock_or_with_an_older_bolero_are_not_run() {
    let rules = table(
        LAYERS,
        &[("property", &row("property", "dod prop tests/property"))],
    );
    let sample = library(&[], &[("AGENTS.md", &rules)]);
    sample.git(&["rm", "--quiet", "Cargo.lock"]);
    sample.commit(&[]);
    gate(&sample).expect(
        1,
        "tests run, fuzz: not run: no tracked Cargo.lock pins the packages of the fuzz tests",
    );

    // Only the release in the lock counts here, so another package of that name and release stands
    // for it.
    let part =
        "[package]\nname = \"bolero\"\nversion = \"0.13.1\"\nedition = \"2024\"\npublish = false\n";
    let manifest = format!(
        "{}\n[dev-dependencies]\nbolero = {{ path = \"bolero\" }}\n",
        published(MANIFEST)
    );
    let lock = "version = 4\n\n[[package]]\nname = \"bolero\"\nversion = \"0.13.1\"\n\n\
                [[package]]\nname = \"sample\"\nversion = \"0.1.0\"\ndependencies = [\n \"bolero\",\n]\n";
    let run = gate(&library(
        &[],
        &[
            ("AGENTS.md", &rules),
            ("Cargo.toml", &manifest),
            ("Cargo.lock", lock),
            ("bolero/Cargo.toml", part),
            ("bolero/src/lib.rs", FORMATTED),
        ],
    ));
    run.expect(
        1,
        "tests run, fuzz: not run: Cargo.lock pins bolero 0.13.1, which does not say how many inputs a test ran on",
    );
}

// The two contract layers are one to who reads the list.
#[test]
fn rpt_1_the_list_names_each_kind_that_waits_once() {
    let wrong = DOUBLE.replace("* 2", "* 3");
    gate(&library(&[], &[("src/lib.rs", &wrong)])).expect(
        1,
        "· waiting  integration, property, end-to-end, model, fuzz, smoke and contract tests start once the unit tests pass",
    );
}
