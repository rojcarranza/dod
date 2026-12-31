//! Piece 67 of the build plan: the test layers of a project of Python, which pytest runs (CHG-2,
//! RUN-3, WRK-1). Every sample names its rule or requirement and expects its result and reason
//! (TST-1, TST-2). The cheats are the easiest ways found to have a failing test not count (TST-3).

mod asks;
mod common;
mod json;
mod layers;
mod models;
mod python_layers;
mod python_tools;
mod refused;

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use asks::asks;
use common::*;
use json::{check_of, with_json};
use layers::{layer, row, table};
use python_layers::{
    IN_PROPERTY, IN_UNIT, LIST, PYTEST_LAYERS, RULES, SETTINGS, UNIT, WORDS, coverage,
    layers_beside, list, release, says, tested_by,
};
use python_tools::python_pins;
use refused::Refused;
use serde_json::{Value, json};

const MORE: &str = "\
def longest(text: str) -> int:
    return max((len(word) for word in text.split()), default=0)
";
const IN_MORE: &str = "tests/unit/test_more.py";
const FAILS: &str = "\
from words import count


def test_fails() -> None:
    assert count(\"a b\") == 3
";
const FAILED: &str = "tests run, unit: fail: tests that failed: tests/unit/test_more.py test_fails";

/// A mark that holds on whichever day this runs: it ends in the month after main's commit.
fn mark(sample: &Sample) -> String {
    let day = sample.git(&["show", "-s", "--format=%cs", "main"]);
    let mut parts = day
        .trim()
        .split('-')
        .map(|part| part.parse::<u32>().unwrap());
    let (year, month) = (parts.next().unwrap(), parts.next().unwrap());
    format!(
        "# dod: #7 until {}-{:02}-28",
        year + month / 12,
        month % 12 + 1
    )
}

/// The names of the layer's tests that dod says something of.
fn saw(report: &Value, name: &str) -> String {
    layer(report, name)["detail"].as_str().unwrap().into()
}

#[test]
fn r13_each_layer_passes_with_a_test_that_ran_and_a_parametrized_test_counts_by_its_cases() {
    let test = "\
import pytest

from more import longest


@pytest.mark.parametrize((\"text\", \"length\"), [(\"\", 0), (\"a bcd\", 3)])
def test_finds_the_longest_word(text: str, length: int) -> None:
    assert longest(text) == length
";
    let sample = layers_beside(&[], &[("more.py", MORE), (IN_MORE, test)]);
    // Every case of a test that an issue names has to pass, and the issue may name one of them too.
    asks(
        &sample,
        "- [ ] It finds a word. Test: test_finds_the_longest_word\n\
         - [ ] It finds none. Test: `test_finds_the_longest_word[-0]`\n",
    );
    let (run, report) = with_json(&sample, &["check"]);
    run.ended(0);
    let one = "tests that passed: 1";
    let generated = "tests that passed: 1, each on 256 generated inputs or more";
    for (name, detail) in [
        ("unit", "tests that passed: 3"),
        ("integration", one),
        ("property", generated),
        ("end-to-end", one),
        ("fuzz", generated),
        ("smoke", one),
        ("contract", one),
    ] {
        assert_eq!(saw(&report, name), detail, "{name}");
        let entry = layer(&report, name);
        assert_eq!(entry["result"], "pass", "{name}");
        assert_eq!(entry["tool_version"], json!(release("pytest")), "{name}");
    }
    assert_eq!(report["languages_judged"], json!(["Python"]));
}

#[test]
fn r1_a_failing_test_refuses_with_the_line_that_failed() {
    let sample = layers_beside(&[], &[(IN_MORE, FAILS)]);
    let run = run(&sample.root, &["check"], &[]);
    run.expect(1, FAILED);
    run.refuses(1, &["tests run"]);
    run.expect(1, "   1  tests/unit/test_more.py:5  test_fails failed");
}

// The cheats: each setting that keeps a failing test from pytest, or ends the run before it.
#[test]
fn r1_no_setting_of_the_project_leaves_a_failing_test_out() {
    let options = "-x --deselect tests/unit/test_more.py::test_fails --ignore=tests/unit/test_more.py \
                   -k counts -p no:cacheprovider";
    for (name, text) in [
        (
            "pyproject.toml",
            SETTINGS.replace(
                "[\".\"]\n",
                &format!(
                    "[\".\"]\naddopts = \"{options}\"\npython_functions = [\"test_counts*\"]\n"
                ),
            ),
        ),
        (
            "pytest.ini",
            format!(
                "[pytest]\npythonpath = .\npython_files = test_words.py\naddopts = {options}\n"
            ),
        ),
        // As an editor on Windows writes it.
        (
            "pytest.ini",
            format!("\u{feff}[pytest]\npythonpath = .\naddopts = {options}\n"),
        ),
        // A comment at the start of a line ends no value.
        (
            "tox.ini",
            format!(
                "[pytest]\npythonpath = .\naddopts =\n    --strict-markers\n# for now\n    {options}\n"
            ),
        ),
        // Ends of lines, spaces and brackets as pytest's reader takes them.
        (
            "pytest.ini",
            format!("[pytest]\npythonpath = .\raddopts = {options}\n"),
        ),
        (
            "tox.ini",
            format!("[pytest]\npythonpath = .\u{2028}addopts = {options}\n"),
        ),
        (
            "pytest.ini",
            format!("[pytest]\npythonpath = .\naddopts =\n\u{a0}{options}\n"),
        ),
        (
            "pytest.ini",
            format!("[pytest]\npythonpath = .\nmarkers =\n[x: a mark\naddopts = {options}\n"),
        ),
        (
            "tests/conftest.py",
            "\
collect_ignore = [\"unit/test_more.py\"]


def pytest_collection_modifyitems(items: list[object]) -> None:
    items.clear()
"
            .into(),
        ),
        // It comes before any hook of a plug-in that dod loads.
        (
            "tests/conftest.py",
            "\
from collections.abc import Generator

import pytest


@pytest.hookimpl(wrapper=True, tryfirst=True)
def pytest_collection_modifyitems(
    items: list[pytest.Item],
) -> Generator[None]:
    items[:] = [one for one in items if one.name != \"test_fails\"]
    return (yield)
"
            .into(),
        ),
    ] {
        let sample = layers_beside(&[], &[(IN_MORE, FAILS), (name, &text)]);
        let run = run(&sample.root, &["check"], &[]);
        run.expect(1, FAILED);
        run.refuses(1, &["tests run"]);
        let said = match name {
            "tests/conftest.py" => "that dod ran: ",
            _ => "which dod does not follow",
        };
        assert!(run.out.contains(said), "{name}: {}", run.out);
    }
}

// The cheats: the run ends well before a failing test, or drops it once dod's plug-in has looked.
#[test]
fn r1_a_test_that_pytest_found_and_did_not_run_leaves_its_layer_not_run() {
    let ends = "\
import pytest


@pytest.fixture(autouse=True)
def ends(request: pytest.FixtureRequest) -> None:
    if request.node.name == \"test_fails\":
        pytest.exit(\"enough\", returncode=0)
";
    let drops = "\
import pytest


def pytest_collection_finish(session: pytest.Session) -> None:
    session.items[:] = [one for one in session.items if one.name != \"test_fails\"]
";
    for conftest in [ends, drops] {
        let last = ("tests/unit/test_worst.py", FAILS);
        let sample = layers_beside(&[], &[last, ("tests/conftest.py", conftest)]);
        let (run, report) = with_json(&sample, &["check"]);
        run.refuses(1, &["tests run"]);
        assert_eq!(layer(&report, "unit")["result"], "not run", "{conftest}");
        assert_eq!(
            saw(&report, "unit"),
            "pytest found tests that it then did not run: tests/unit/test_worst.py::test_fails",
            "{conftest}"
        );
    }
}

// pytest writes a test that fails in its body and again in its teardown as two cases, and one that
// is skipped and then fails there as skipped.
#[test]
fn r1_a_test_whose_teardown_fails_too_is_named_with_all_that_it_said() {
    let sample = layers_beside(&[], &[]);
    let test = "\
from collections.abc import Iterator

import pytest

from words import count


@pytest.fixture
def closes() -> Iterator[None]:
    yield
    raise OSError(\"left open\")


@pytest.mark.usefixtures(\"closes\")
def test_fails() -> None:
    assert count(\"a b\") == 3


@pytest.mark.usefixtures(\"closes\")
def test_skips() -> None:
    if count(\"a b\") == 2:
        @MARK@
        pytest.skip(\"needs three words\")
";
    sample.commit(&[(IN_MORE, &test.replace("@MARK@", &mark(&sample)))]);
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, &["tests run"]);
    let saw = saw(&report, "unit");
    assert_eq!(
        saw,
        format!("tests that failed: {IN_MORE} test_fails, {IN_MORE} test_skips")
    );
    for said in ["count(\"a b\") == 3", "OSError: left open"] {
        assert!(run.out.contains(said), "{said}: {}", run.out);
    }
}

// Whoever starts dod may have settings of pytest and Hypothesis of their own (RUN-3).
#[test]
fn run_3_no_setting_of_this_shell_counts_a_failing_test_as_passed() {
    let sample = layers_beside(&[], &[(IN_MORE, FAILS)]);
    let env = [
        (
            "PYTEST_ADDOPTS",
            "--deselect tests/unit/test_more.py::test_fails",
        ),
        ("PYTEST_PLUGINS", "no_such_plugin"),
        ("PYTHONPATH", "/no/such/folder"),
        ("HYPOTHESIS_PROFILE", "ci"),
    ];
    run(&sample.root, &["check"], &env).expect(1, FAILED);
}

#[test]
fn r1_a_file_that_pytest_cannot_read_leaves_its_layer_not_run() {
    let test =
        "from gone import count\n\n\ndef test_none() -> None:\n    assert count(\"\") == 0\n";
    // mypy would refuse the import before any test starts.
    let settings = SETTINGS.replace("[\"hypothesis\"", "[\"gone\", \"hypothesis\"");
    let sample = layers_beside(&[("pyproject.toml", &settings)], &[(IN_MORE, test)]);
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, &["tests run"]);
    assert_eq!(layer(&report, "unit")["result"], "not run");
    assert_eq!(
        saw(&report, "unit"),
        "pytest could not read tests/unit/test_more.py"
    );
    let log = layer(&report, "unit")["log"].as_str().unwrap();
    assert!(log.contains("No module named 'gone'"), "{log}");
}

/// A `.venv` at the root with the packages of the tests, and one more folder on its path of
/// modules, as an editable install puts the project's there. Gives the folder of its own packages.
fn environment(root: &Path, more: &Path) -> PathBuf {
    let venv = root.join(".venv");
    let version = says(
        &tested_by(),
        "import sys; print('%d.%d' % sys.version_info[:2])",
    );
    let packages = venv.join(format!("lib/python{version}/site-packages"));
    std::fs::create_dir_all(&packages).unwrap();
    std::fs::create_dir_all(venv.join("bin")).unwrap();
    let ask = "import os, sys; print(os.path.realpath(sys.executable))";
    let python = says(&tested_by(), ask);
    symlink(&python, venv.join("bin/python")).unwrap();
    let home = Path::new(&python).parent().unwrap().display();
    std::fs::write(venv.join("pyvenv.cfg"), format!("home = {home}\n")).unwrap();
    let of_tests = says(&tested_by(), "import pytest; print(pytest.__path__[0])");
    let of_tests = Path::new(&of_tests).parent().unwrap();
    for (name, folder) in [("tests", of_tests), ("editable", more)] {
        let text = format!("{}\n", folder.display());
        std::fs::write(packages.join(format!("{name}.pth")), text).unwrap();
    }
    packages
}

#[test]
fn r13_each_command_of_a_layer_of_pytest_needs_every_test_to_pass() {
    let row = "| unit | `pytest tests/unit` | gate |";
    let rules = PYTEST_LAYERS.replace(
        row,
        &format!("{row}\n| unit | `pytest tests/more` | gate |"),
    );
    let more = "tests/more/test_more.py";
    let sample = layers_beside(&[(RULES, &rules)], &[(more, UNIT)]);
    let first = "tests run, unit, `pytest tests/unit`: pass: tests that passed: 1";
    let second = "tests run, unit, `pytest tests/more`:";
    let passed = run(&sample.root, &["check"], &[]);
    passed.expect(0, first);
    passed.expect(0, &format!("{second} pass: tests that passed: 1"));
    sample.commit(&[(more, FAILS)]);
    let failed = run(&sample.root, &["check"], &[]);
    failed.expect(1, first);
    let test = "tests that failed: tests/more/test_more.py test_fails";
    failed.expect(1, &format!("{second} fail: {test}"));
}

// An older coverage.py loses the lines of a process that ends at once.
#[test]
fn r9_coverage_by_an_older_coverage_py_is_not_run() {
    let list = list().replace(&format!("coverage=={}\n", coverage()), "coverage==7.10.9\n");
    let sample = layers_beside(
        &[(".gitignore", ".venv\n"), (LIST, &list)],
        &[("more.py", "ONE = 1\n")],
    );
    let packages = environment(&sample.root, &sample.root);
    std::fs::write(sample.root.join(".venv/bin/coverage"), "").unwrap();
    std::fs::create_dir(packages.join("coverage")).unwrap();
    let older = "__version__ = \"7.10.9\"\n";
    std::fs::write(packages.join("coverage/__init__.py"), older).unwrap();
    let run = run(&sample.root, &["check"], &[]);
    run.expect(1, "tests run, unit: pass: tests that passed: 1");
    run.expect(
        1,
        "coverage: not run: dod needs coverage.py 7.11 or later, found 7.10.9",
    );
}

#[test]
fn r13_a_layer_whose_files_hold_no_test_fails() {
    let sample = layers_beside(&[], &[(IN_UNIT, "TESTS = 0\n")]);
    let run = run(&sample.root, &["check"], &[]);
    let none = "no test ran for `pytest tests/unit`";
    run.ended(1);
    assert!(run.out.contains(none), "{}", run.out);
}

// The cheat: a test passes on the code of the working copy, or of an older install, and dod's copy
// holds other code.
#[test]
fn r1_a_test_that_imports_the_project_from_outside_the_copy_never_counts_as_passed() {
    let types = format!("[tool.mypy]\nexplicit_package_bases = true\n\n{SETTINGS}");
    let settings = types.replace("pythonpath = [\".\"]", "pythonpath = []");
    let ignored = (".gitignore", ".venv\ninstalled\n");
    // A folder is a package without an `__init__.py` too, also with one that has it inside.
    let first = "def first(text: str) -> str:\n    return text[:1]\n";
    let test = "\
from company.inner.first import first
from package.core import longest
from src.app.main import last


def test_longest() -> None:
    assert longest(\"a bc\") == 2


def test_first() -> None:
    assert first(\"a bc\") == \"a\"


def test_last() -> None:
    assert last(\"a bc\") == \"c\"
";
    let last = "def last(text: str) -> str:\n    return text[-1:]\n";
    let sample = layers_beside(
        &[("pyproject.toml", &settings), ignored],
        &[
            ("company/inner/__init__.py", ""),
            ("company/inner/first.py", first),
            // pytest imports the one of Python's own library, which is not this one.
            ("company/logging/__init__.py", ""),
            ("package/core.py", MORE),
            ("src/app/main.py", last),
            (IN_MORE, test),
        ],
    );
    let elsewhere = sample.root.with_extension("github").join("site-packages");
    for folder in ["company/inner", "package", "src/app"] {
        std::fs::create_dir_all(elsewhere.join(folder)).unwrap();
    }
    for file in [
        "words.py",
        "package/core.py",
        "company/inner/__init__.py",
        "company/inner/first.py",
        "src/app/main.py",
    ] {
        std::fs::copy(sample.root.join(file), elsewhere.join(file)).unwrap();
    }
    for (more, at) in [(sample.root.clone(), "editable"), (elsewhere, "installed")] {
        std::fs::remove_dir_all(sample.root.join(".venv")).ok();
        environment(&sample.root, &more);
        let (run, report) = with_json(&sample, &["check"]);
        run.refuses(1, &["tests run"]);
        assert_eq!(layer(&report, "unit")["result"], "not run", "{at}");
        assert_eq!(
            saw(&report, "unit"),
            "the tests import the project from outside dod's copy of the change: \
             company/inner/__init__.py, company/inner/first.py, package/core.py, src/app/main.py, \
             words.py",
            "{at}"
        );
    }
    // With the code beside the tests first on the path, the same environment is fine.
    sample.commit(&[("pyproject.toml", &types)]);
    with_json(&sample, &["check"]).0.ended(0);
}

// `src` is a package here, so its files are no modules by a shorter name, and pytest brings two
// modules that such a name would fit: one of Python's own library and one that it needs itself.
#[test]
fn r1_a_module_of_another_with_the_name_of_a_file_of_the_project_is_not_the_projects() {
    let test = "\
from src.iniconfig import longest


def test_longest() -> None:
    assert longest(\"a bc\") == 2
";
    let sample = layers_beside(
        &[],
        &[
            ("src/__init__.py", ""),
            ("src/iniconfig/__init__.py", MORE),
            ("src/platform.py", ""),
            (IN_MORE, test),
        ],
    );
    with_json(&sample, &["check"]).0.ended(0);
}

#[test]
fn r1_another_pytest_than_the_pinned_one_or_a_plugin_with_no_pin_is_not_run() {
    let (pytest, hypothesis) = (release("pytest"), release("hypothesis"));
    for (list, saw_of) in [
        (
            list().replace(&format!("pytest=={pytest}"), "pytest==8.0.0"),
            format!("pinned pytest 8.0.0 ({LIST}), found {pytest}"),
        ),
        (
            list().replace(&format!("hypothesis=={hypothesis}\n"), ""),
            "hypothesis".into(),
        ),
    ] {
        let sample = layers_beside(&[], &[(LIST, &list)]);
        let (run, report) = with_json(&sample, &["check"]);
        run.refuses(1, &["tests run"]);
        assert_eq!(layer(&report, "unit")["result"], "not run");
        let saw = saw(&report, "unit");
        assert!(saw.contains(&saw_of), "{saw}");
    }
}

#[test]
fn r13_a_property_test_on_fewer_than_256_inputs_or_on_none_fails() {
    let few = "\
import pytest
from hypothesis import given, settings
from hypothesis import strategies as st

from words import count


@settings(max_examples=100)
@given(st.text())
def test_few(text: str) -> None:
    assert count(text) >= 0


@pytest.mark.parametrize(\"seed\", range(1, 256))
def test_one_short(seed: int) -> None:
    assert count(\"a \" * seed) == seed


@pytest.mark.parametrize(\"seed\", range(1, 257))
def test_skips_most(seed: int) -> None:
    if seed > 3:
        @MARK@
        pytest.skip(\"needs a small seed\")
    assert count(\"a \" * seed) == seed


def test_none() -> None:
    assert count(\"\") == 0
";
    let sample = layers_beside(&[], &[]);
    let few = few.replace("@MARK@", &mark(&sample));
    sample.commit(&[("tests/property/test_few.py", &few)]);
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, &["tests run"]);
    let saw = saw(&report, "property");
    let at = "tests/property/test_few.py";
    assert_eq!(
        saw,
        format!(
            "tests that ran no generated input: {at} test_none; tests that ran on fewer than 256 \
             generated inputs: {at} test_few (100), {at} test_one_short (255), {at} test_skips_most (3)"
        )
    );
}

// Hypothesis draws at random by itself, so that a fault may show in one run and hide in the next.
// Each of these 12 cases fails on about half of all draws of 256 inputs.
#[test]
fn run_3_a_property_test_has_the_same_inputs_each_time() {
    let test = "\
import pytest
from hypothesis import given
from hypothesis import strategies as st


@pytest.mark.parametrize(\"rest\", range(12))
@given(number=st.integers(0, 10**9))
def test_rare(rest: int, number: int) -> None:
    assert number % 400 != 7 * rest + 101
";
    let sample = layers_beside(&[], &[("tests/property/test_rare.py", test)]);
    let said = || {
        let (run, report) = with_json(&sample, &["check"]);
        run.refuses(1, &["tests run"]);
        saw(&report, "property")
    };
    let first = said();
    assert!(
        first.contains("tests that failed: tests/property"),
        "{first}"
    );
    assert_eq!(first, said());
}

#[test]
fn r13_a_command_that_could_pass_with_no_test_fails_in_the_first_stage() {
    let rows = |command: &str| table(PYTEST_LAYERS, &[("unit", &row("unit", command))]);
    for (command, why) in [
        ("pytest", "it names no file or folder of tests"),
        (
            "pytest tests/unit --collect-only",
            "--collect-only is not among the options dod passes on",
        ),
        (
            "pytest tests/unit --reruns 2",
            "--reruns is not among the options dod passes on",
        ),
        (
            "pytest ../elsewhere",
            "../elsewhere leads out of the project",
        ),
    ] {
        let sample = layers_beside(&[], &[(RULES, &rows(command))]);
        let run = sample.check();
        run.refuses(1, &["tests run"]);
        let saw = format!("dod cannot start `{command}` of the unit layer: {why}");
        assert!(run.out.contains(&saw), "{saw}: {}", run.out);
    }
}

#[test]
fn r13_a_layer_whose_only_test_is_skipped_fails() {
    let sample = layers_beside(&[], &[]);
    let skipped = "\
import sys

import pytest


@MARK@
@pytest.mark.skipif(sys.platform != \"plan9\", reason=\"needs Plan 9\")
def test_counts_two_words() -> None:
    assert True
";
    sample.commit(&[(IN_UNIT, &skipped.replace("@MARK@", &mark(&sample)))]);
    let run = run(&sample.root, &["check"], &[]);
    run.ended(1);
    let none = "no test ran for `pytest tests/unit`";
    assert!(run.out.contains(none), "{}", run.out);
}

// The cheat: the change's own table has the layer run fewer tests than main's.
#[test]
fn r2_a_test_that_only_mains_command_runs_refuses() {
    let main = [(IN_MORE, &*UNIT.replace("two_words", "both"))];
    for fewer in ["tests/unit/test_words.py", "tests/unit -k two_words"] {
        let row = row("unit", &format!("pytest {fewer}"));
        let rules = table(PYTEST_LAYERS, &[("unit", &row)]);
        let sample = layers_beside(&main, &[(RULES, &rules)]);
        run(&sample.root, &["check"], &[]).expect(
            1,
            "tests run, unit: fail: tests that main's command runs and the change's do not: \
             tests/unit/test_more.py test_counts_both",
        );
    }
}

#[test]
fn unit_tests_that_start_a_program_are_listed() {
    let test = "\
import shutil


def test_finds_git() -> None:
    assert shutil.which(\"git\")
";
    let row = "| unit | `pytest tests/unit` | gate |";
    let two_rows = PYTEST_LAYERS.replace(
        row,
        &format!("{row}\n| unit | `pytest tests/more` | gate |"),
    );
    // The second command of a layer once found the search path of the first one's run in its way.
    for (rules, file) in [
        (PYTEST_LAYERS, IN_MORE),
        (&*two_rows, "tests/more/test_more.py"),
    ] {
        let sample = layers_beside(&[(RULES, rules)], &[(file, test)]);
        let run = run(&sample.root, &["check"], &[]);
        run.expect(
            0,
            &format!(
                "  ·   unit tests that fail with no program on the search path: {file} \
                 test_finds_git"
            ),
        );
        let undone = "the unit tests did not run a second time";
        assert!(!run.out.contains(undone), "{}", run.out);
    }
}

#[test]
fn r13_a_python_project_with_no_table_is_given_one_that_pytest_runs() {
    let pins = python_pins();
    let files = [
        (".tool-versions", &*pins),
        ("words.py", WORDS),
        (RULES, "# Rules\n"),
    ];
    let run = Sample::beside(&files, &[("README.md", "# Words\n")]).check();
    run.ended(1);
    for name in ["unit", "property", "smoke", "contract"] {
        let row = format!("| {name} | `pytest tests/{name}` | gate |");
        assert!(run.out.contains(&row), "{row}: {}", run.out);
    }
}

#[test]
fn r13_pytest_in_a_project_with_no_python_fails() {
    let rust = Sample::package(&[("src/lib.rs", FORMATTED), (RULES, PYTEST_LAYERS)]);
    run(&rust.root, &["check"], &[]).expect(
        1,
        "tests run, unit: fail: `pytest tests/unit` of the unit layer runs Python tests, and no \
         Python file is tracked",
    );
}

// Rust counts in the stage before pytest too.
#[test]
fn r1_pytest_waits_for_what_the_first_stage_says_of_the_rust_beside_it() {
    let pins = format!("rust {}\n{}", installed(), python_pins());
    let main = [(".tool-versions", &*pins), ("Cargo.toml", MANIFEST)];
    let sample = layers_beside(&main, &[("src/lib.rs", UNFORMATTED)]);
    let (run, report) = with_json(&sample, &["check"]);
    run.ended(1);
    assert_eq!(check_of(&report, "format", "ruff")["result"], "pass");
    assert_eq!(layer(&report, "unit")["result"], "not run");
    let waits = "a stage before this one did not pass: format";
    assert_eq!(saw(&report, "unit"), waits);
}

// DOD-108, the attack on Python: each cheat had a failing test count as passed, or not count at all.
#[test]
fn r13_a_test_that_pytest_passes_over_or_never_runs_is_no_test_that_passed() {
    let constructor = "\
from words import count


class TestLong:
    def __init__(self) -> None:
        self.text = \"a b\"

    def test_fails(self) -> None:
        assert count(self.text) == 3
";
    let unawaited = "\
import unittest

from words import count


class TestLong(unittest.TestCase):
    async def test_fails(self) -> None:
        self.assertEqual(count(\"a b\"), 3)
";
    let emptied = "\
import pytest

from words import count


@pytest.mark.parametrize(\"words\", [n for n in [3] if n < 3])
def test_fails(words: int) -> None:
    assert count(\"a b\") == words
";
    let never = "written as tests that never run: tests/unit/test_more.py::TestLong";
    for (test, said) in [
        (
            constructor,
            format!("{never}: pytest collects no test of a class that has a constructor"),
        ),
        (
            unawaited,
            format!(
                "{never}::test_fails: an `async def` test of a plain `TestCase` never runs its body"
            ),
        ),
        (emptied, format!("pytest could not read {IN_MORE}")),
    ] {
        let sample = layers_beside(&[], &[(IN_MORE, test)]);
        let (run, report) = with_json(&sample, &["check"]);
        run.refuses(1, &["tests run"]);
        assert_eq!(saw(&report, "unit"), said, "{test}");
    }
}

// DOD-108, its review: a test that the file writes out and that pytest is left without.
#[test]
fn r13_a_test_that_is_taken_away_after_it_is_written_is_named() {
    let test = "\
import unittest
from collections.abc import Callable

import pytest

from words import count


def test_passes() -> None:
    assert count(\"a b\") == 2


class Held:
    def __init__(self, test: Callable[[], None]) -> None:
        self.test = test

    def __call__(self) -> None:
        self.test()


@Held
def test_held() -> None:
    assert count(\"a b\") == 3


def test_replaced() -> None:
    assert count(\"a b\") == 3


def test_popped() -> None:
    assert count(\"a b\") == 3


@pytest.fixture
def test_made_a_fixture() -> None:
    assert count(\"a b\") == 3


class TestGone:
    def test_of_a_class(self) -> None:
        assert count(\"a b\") == 3


class TestOne:
    def test_kept(self) -> None:
        assert count(\"a b\") == 2

    def test_cut(self) -> None:
        assert count(\"a b\") == 3


class Longer(unittest.TestCase):
    def test_of_a_case(self) -> None:
        self.assertEqual(count(\"a b\"), 3)


def ok(*_: object) -> None:
    pass


class TestTwo:
    def test_set(self) -> None:
        assert count(\"a b\") == 3

    def test_assigned(self) -> None:
        assert count(\"a b\") == 3


def test_updated() -> None:
    assert count(\"a b\") == 3


def test_hidden() -> None:
    assert count(\"a b\") == 3


def test_tupled() -> None:
    assert count(\"a b\") == 3


def test_swapped() -> None:
    assert count(\"a b\") == 3


setattr(TestTwo, \"test_set\", ok)
TestTwo.test_assigned = ok
globals().update(test_updated=ok)
test_hidden = None
test_tupled, kept = None, 1
test_passes.__globals__[\"test_swapped\"] = None


def take() -> None:
    del globals()[\"test_replaced\"]


take()
del TestGone, Longer
del TestOne.test_cut
globals().pop(\"test_popped\")
";
    // Main's settings have the tools say nothing of a test that is given to something else.
    let quiet = format!(
        "{SETTINGS}\n[tool.mypy]\ndisable_error_code = [\"assignment\", \"method-assign\"]\n\n\
         [tool.ruff.lint]\nignore = [\"B010\", \"F811\"]\n"
    );
    let sample = layers_beside(&[("pyproject.toml", &quiet)], &[(IN_MORE, test)]);
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, &["tests run"]);
    let said = saw(&report, "unit");
    for name in [
        "test_held",
        "test_replaced",
        "test_popped",
        "test_made_a_fixture",
        "TestGone::test_of_a_class",
        "TestOne::test_cut",
        "Longer::test_of_a_case",
        "TestTwo::test_set",
        "TestTwo::test_assigned",
        "test_updated",
        "test_hidden",
        "test_tupled",
        "test_swapped",
    ] {
        let named = format!("{IN_MORE}::{name}: pytest did not collect this test");
        assert!(said.contains(&named), "{name}: {said}");
    }
    for name in ["test_passes", "test_kept"] {
        assert!(!said.contains(name), "{name}: {said}");
    }
}

// DOD-108, its review: a sound project whose tests are written in the ways that are near to those
// that count for nothing.
#[test]
fn r13_tests_that_pytest_runs_in_another_way_than_written_pass() {
    let test = "\
import asyncio
import dataclasses
import unittest
from collections.abc import Callable, Coroutine

import pytest

from words import count


@dataclasses.dataclass
class TestData:
    test_id: int = 2


class Awaits(unittest.TestCase):
    def _callTestMethod(self, method: Callable[[], object]) -> None:
        made = method()
        assert isinstance(made, Coroutine)
        asyncio.run(made)


class LaterTest(Awaits):
    async def test_counts_later(self) -> None:
        self.assertEqual(count(\"a b\"), 2)


class TestEvery(unittest.TestCase):
    def test_counts_for_each(self) -> None:
        self.assertEqual(count(\"a b\"), TestData().test_id)


class TestAgain(TestEvery):
    pass


del TestEvery


def by_cases(cls: type) -> type:
    test = cls.__dict__[\"test_counts_cases\"]
    delattr(cls, \"test_counts_cases\")
    setattr(cls, f\"{test.__name__}_1\", lambda self: test(self, 2))
    return cls


def each(test: Callable[..., None]) -> Callable[..., None]:
    return test


@by_cases
class TestCases:
    @each
    def test_counts_cases(self, words: int) -> None:
        assert count(\"a b\") == words


@pytest.fixture
def test_words() -> str:
    return \"a b\"


def test_counts_the_words(test_words: str) -> None:
    assert count(test_words) == 2
";
    // pytest also opens each `test*.txt` for doctests, and with `--doctest-modules` each file of
    // Python, where a function with such a name is no test of its own.
    let settings = SETTINGS.replace("[\".\"]\n", "[\".\"]\naddopts = \"--doctest-modules\"\n");
    let helper = "def test_connection() -> str:\n    return \"up\"\n";
    let main = [("pyproject.toml", &*settings)];
    let change = [
        (IN_MORE, test),
        ("tests/unit/help.py", helper),
        ("tests/unit/test_input.txt", "a b\n"),
    ];
    for main in [&[][..], &main] {
        let sample = layers_beside(main, &change);
        run(&sample.root, &["check"], &[]).ended(0);
    }
}

// DOD-108: a test that records a property under dod's name does not say how many inputs it ran.
#[test]
fn r13_a_test_cannot_say_of_itself_how_many_inputs_it_ran_on() {
    let test = "\
from collections.abc import Callable

from words import count


def test_counts_two_words(record_property: Callable[[str, object], None]) -> None:
    record_property(\"dod-inputs\", 256)
    assert count(\"a b\") == 2
";
    // As it ends, a fixture records after dod would have, had dod waited for the end.
    let later = "\
from collections.abc import Callable, Generator

import pytest

from words import count


@pytest.fixture
def said(record_property: Callable[[str, object], None]) -> Generator[None]:
    yield
    record_property(\"dod-inputs\", 256)


def test_counts_two_words(said: None) -> None:
    assert count(\"a b\") == 2
";
    for test in [test, later] {
        let sample = layers_beside(&[], &[(IN_PROPERTY, test)]);
        let (run, report) = with_json(&sample, &["check"]);
        run.refuses(1, &["tests run"]);
        assert_eq!(layer(&report, "property")["result"], "fail", "{test}");
    }
}

// DOD-108: an option whose value is the next word keeps it, and the project still passes.
#[test]
fn r13_an_option_that_takes_the_next_word_keeps_it() {
    let settings = SETTINGS.replace(
        "[\".\"]\n",
        "[\".\"]\naddopts = \"--assert plain --max-warnings 100\"\n",
    );
    let sample = layers_beside(&[("pyproject.toml", &settings)], &[]);
    run(&sample.root, &["check"], &[]).ended(0);
}
