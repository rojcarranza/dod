//! Piece 67 of the build plan: which kinds of test a project of Python needs (SET-7), and the
//! version that its settings give for a release (REL-1). Every sample names its rule or
//! requirement and expects its result and reason (TST-1, TST-2). The cheats are the easiest ways
//! found to ship with neither (TST-3).

mod asks;
mod common;
mod json;
mod layers;
mod models;
mod python_layers;
mod python_tools;
mod refused;

use common::{FORMATTED, Sample, UNFORMATTED, run};
use json::{check_of, with_json};
use layers::{layer, row, table};
use python_layers::{PYTEST_LAYERS, RULES, WORDS, layers_beside};
use refused::Refused;
use serde_json::json;

const CHANGELOG: (&str, &str) = (
    "CHANGELOG.md",
    "# Changelog\n\n## 1.1.0\n\n- Counts words.\n",
);
const NOTES: (&str, &str) = (
    "docs/releases/1.1.0.md",
    "# 1.1.0\n\nThe tool counts words.\n\n## Roll back\n\nInstall 1.0.0 again.\n",
);

// A file of Python may be started or imported as it stands, so each project with one needs both.
#[test]
fn r9_each_kind_is_asked_for_where_a_file_of_python_is_tracked() {
    let none = table(PYTEST_LAYERS, &[("smoke", ""), ("contract", "")]);
    let run = layers_beside(&[(RULES, &none)], &[("README.md", "# Words\n")]).check();
    for line in [
        "tests run, smoke: fail: the table has no row for the smoke layer",
        "tests run, contract: fail: the table has no row for the contract layer of programs and \
         scripts",
    ] {
        run.expect(1, line);
    }
    run.refuses(1, &["tests run"]);

    // No package of the Rust beside it has a program.
    let rows = [("unit", &*row("unit", "cargo nextest run")), ("smoke", "")];
    let rules = table(PYTEST_LAYERS, &rows);
    for (library, file, saw) in [
        (
            UNFORMATTED,
            "words.py",
            "fail: the table has no row for the smoke layer",
        ),
        (
            FORMATTED,
            "words.md",
            "does not apply: no package has a program or may go to a registry, and no tracked \
             script starts with `#!`",
        ),
    ] {
        let files = [("src/lib.rs", library), (RULES, &rules), (file, WORDS)];
        let run = Sample::package(&files).check();
        run.expect(1, &format!("tests run, smoke: {saw}"));
    }
}

#[test]
fn r13_a_kind_with_no_test_of_python_that_ran_fails() {
    let sample = layers_beside(&[], &[("README.md", "# Words\n")]);
    sample.git(&["rm", "--quiet", "tests/contract/test_line.py"]);
    sample.commit(&[]);
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, &["tests run"]);
    let contract = layer(&report, "contract");
    assert_eq!(contract["result"], "fail");
    assert_eq!(
        contract["detail"],
        "no test ran for `pytest tests/contract`"
    );
}

fn settings(table: &str, version: &str) -> String {
    format!("[{table}]\nname = \"words\"\nversion = \"{version}\"\n")
}

/// main holds the release 1.0.0 with its tag, and the branch adds `change`. There is no file of
/// Python, so no tool runs.
fn raise(table: &str, change: &[(&str, &str)]) -> Sample {
    let old = settings(table, "1.0.0");
    let main = [("pyproject.toml", &*old), ("CHANGELOG.md", "# Changelog\n")];
    let sample = Sample::beside(&main, change);
    sample.git(&["tag", "v1.0.0", "main"]);
    sample
}

#[test]
fn rel_1_a_version_raised_in_pyproject_toml_is_a_release() {
    for table in ["project", "tool.poetry"] {
        let new = settings(table, "1.1.0");
        let new = ("pyproject.toml", &*new);
        let run = raise(table, &[new]).check();
        run.refuses(1, &["release", "what was asked for"]);
        run.expect(1, "release: fail: no heading in CHANGELOG.md names 1.1.0; no docs/releases/1.1.0.md is tracked");
        let cause = format!(
            "  cause: the change raises the version to 1.1.0 in pyproject.toml [{table}], so it \
             is a release"
        );
        run.expect(1, &cause);
        let sample = raise(table, &[new, CHANGELOG, NOTES]);
        let (run, report) = with_json(&sample, &["check", "--static"]);
        let read = &check_of(&report, "release", "dod")["files"];
        assert_eq!(read, &json!([CHANGELOG.0, NOTES.0, "pyproject.toml"]));
        run.expect(
            0,
            &format!(
                "release: pass: no earlier tag names 1.1.0 in pyproject.toml [{table}], which \
                 has its changelog entry, notes and way to roll back"
            ),
        );
    }
}

#[test]
fn rel_1_a_release_says_that_no_program_of_python_was_run() {
    let new = settings("project", "1.1.0");
    let files = [
        ("pyproject.toml", &*new),
        ("words.py", FORMATTED),
        CHANGELOG,
        NOTES,
    ];
    let sample = raise("project", &files);
    sample.git(&["tag", "v1.1.0"]);
    run(&sample.root, &["release", "v1.1.0"], &[]).expect(
        0,
        "  ·   dod runs no script, so nothing shows which version a Python program prints",
    );
}

// PEP 440 writes them with no hyphen. A development release is of the time before a release, and
// names none.
#[test]
fn rel_1_a_candidate_is_a_release_and_a_development_release_is_none() {
    for (version, line) in [
        (
            "1.1.0rc1",
            "release: fail: no heading in CHANGELOG.md names 1.1.0rc1; no docs/releases/1.1.0rc1.md is tracked",
        ),
        ("1.1.0.dev1", "release: pass: the change raises no version"),
        ("0.9.0", "release: pass: the change raises no version"),
    ] {
        let new = settings("project", version);
        let run = raise("project", &[("pyproject.toml", &new)]).check();
        run.expect(run.code, line);
    }
}

// The cheat: have the build make the version up, so that no file shows a raise.
#[test]
fn r6_a_version_that_only_a_build_knows_reads_as_not_run() {
    let dynamic = "[project]\nname = \"words\"\ndynamic = [\"version\"]\n";
    raise("project", &[("pyproject.toml", dynamic)]).check().expect(
        1,
        "release: not run: pyproject.toml cannot be read: its version is dynamic, so only a build \
         knows it. Give it as `version` under [project]",
    );
    // Settings of tools alone give none, and hide nothing.
    let tools = "[tool.ruff]\nline-length = 88\n";
    let sample = Sample::beside(&[("pyproject.toml", tools)], &[("README.md", "# Words\n")]);
    sample
        .check()
        .expect(0, "release: pass: the change raises no version");
}
