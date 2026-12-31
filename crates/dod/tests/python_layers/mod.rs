//! A project of Python with a test in each layer that needs no model.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::asks::asks;
use crate::common::Sample;
use crate::models::MODELS;
use crate::python_tools::python_pins;

/// One command for each test layer, as a project of Python names them.
pub const PYTEST_LAYERS: &str = "\
## Test layers

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `pytest tests/unit` | gate |
| integration | `pytest tests/integration` | gate |
| property | `pytest tests/property` | gate |
| end-to-end | `pytest tests/e2e` | gate |
| model | `tlc models` | after merge: models.yml |
| fuzz | `pytest tests/fuzz` | gate |
| smoke | `pytest tests/smoke` | gate |
| contract | `pytest tests/contract` | gate |
";
/// mypy stands apart from the tests' packages.
pub const SETTINGS: &str = "\
[tool.pytest.ini_options]
pythonpath = [\".\"]

[[tool.mypy.overrides]]
module = [\"hypothesis\", \"pytest\"]
ignore_missing_imports = true
";
pub const WORDS: &str = "\
def count(text: str) -> int:
    return len(text.split())
";
const PROGRAM: &str = "\
#!/usr/bin/env python3
import sys

from words import count

print(count(sys.argv[1]))
";
pub const UNIT: &str = "\
from words import count


def test_counts_two_words() -> None:
    assert count(\"a b\") == 2
";
/// Starts the program and gives what it prints.
const STARTED: &str = "\
import subprocess
import sys


def printed(text: str) -> str:
    asked = [sys.executable, \"count.py\", text]
    return subprocess.run(asked, capture_output=True, check=True, text=True).stdout


";
pub const PROPERTY: &str = "\
from hypothesis import given
from hypothesis import strategies as st

from words import count


@given(st.text())
def test_a_text_and_itself_hold_twice_the_words(text: str) -> None:
    assert count(f\"{text} {text}\") == 2 * count(text)
";
const FUZZ: &str = "\
import pytest

from words import count


@pytest.mark.parametrize(\"seed\", range(1, 257))
def test_any_text_has_a_count(seed: int) -> None:
    assert count(chr(seed) * seed) >= 0
";

/// The table and the files of the tests, by their place in a sample.
pub const RULES: &str = "AGENTS.md";
pub const IN_UNIT: &str = "tests/unit/test_words.py";
pub const IN_PROPERTY: &str = "tests/property/test_twice.py";
pub const LIST: &str = "requirements-dev.txt";

/// The Python that runs the tests, which has their packages.
pub fn tested_by() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    let mut programs = std::env::split_paths(&path).map(|folder| folder.join("pytest"));
    let program = programs.find(|program| program.is_file());
    let program = program.expect("the samples need pytest on the search path");
    program.canonicalize().unwrap().with_file_name("python")
}

/// What a Python prints for one line of code.
pub fn says(python: &Path, code: &str) -> String {
    let out = Command::new(python).args(["-c", code]).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

pub fn release(package: &str) -> String {
    let ask = format!("from importlib.metadata import version; print(version('{package}'))");
    says(&tested_by(), &ask)
}

pub fn coverage() -> String {
    let out = Command::new("coverage").arg("--version").output();
    let out = out.expect("the samples need coverage.py on the search path");
    let printed = String::from_utf8(out.stdout).unwrap();
    // `Coverage.py, version 7.18.1 with C extension`
    printed.split_whitespace().nth(2).unwrap().to_string()
}

/// The packages of the tests on this computer, each at its one release.
pub fn list() -> String {
    format!(
        "coverage=={}\nhypothesis=={}\npytest=={}\n",
        coverage(),
        release("hypothesis"),
        release("pytest"),
    )
}

/// main holds a program with one test in each layer that needs no model, all of which pass, and a
/// model that waits for the merge. `on_main` adds to main's files, and the branch adds `change`.
pub fn layers_beside(on_main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let (pins, list) = (python_pins(), list());
    let starts = |test: &str| format!("{STARTED}{test}");
    let integration = starts(
        "def test_the_program_counts_its_argument() -> None:\n    assert printed(\"a b\") == \"2\\n\"\n",
    );
    let end_to_end = starts(
        "def test_a_space_adds_no_word() -> None:\n    assert printed(\" a\") == printed(\"a \")\n",
    );
    let smoke = starts("def test_the_program_starts() -> None:\n    assert printed(\"\")\n");
    let contract = starts(
        "def test_the_program_prints_one_line() -> None:\n    assert printed(\"a\").endswith(\"\\n\")\n",
    );
    let mut main = vec![
        (".tool-versions", pins.as_str()),
        (LIST, &list),
        (RULES, PYTEST_LAYERS),
        ("pyproject.toml", SETTINGS),
        ("words.py", WORDS),
        ("count.py", PROGRAM),
        (IN_UNIT, UNIT),
        ("tests/integration/test_program.py", &integration),
        (IN_PROPERTY, PROPERTY),
        ("tests/e2e/test_spaces.py", &end_to_end),
        ("tests/fuzz/test_any.py", FUZZ),
        ("tests/smoke/test_starts.py", &smoke),
        ("tests/contract/test_line.py", &contract),
    ];
    main.extend_from_slice(&MODELS);
    // What a sample brings stands in place of the file above.
    main.retain(|(name, _)| !on_main.iter().any(|(own, _)| own == name));
    main.extend_from_slice(on_main);
    let sample = Sample::beside(&main, change);
    asks(
        &sample,
        "- [ ] It counts words. Test: test_counts_two_words\n",
    );
    sample
}
