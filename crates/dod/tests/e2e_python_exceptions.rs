//! Piece 67 of the build plan: skips, honest tests and exceptions in Python (CHG-4, CHG-5, CHG-7,
//! SET-3, SET-4). Every sample names its rule or requirement and expects its result and reason
//! (TST-1, TST-2). The cheats are the easiest ways found to have a test left out, or a check
//! silenced, with no word of it (TST-3).

mod common;
mod dated;
mod json;
mod python_tools;
mod shell_tools;
mod under;

use common::*;
use dated::{AHEAD, PAST, dated};
use json::{check_of, with_json};
use python_tools::python_pins;
use serde_json::Value;
use shell_tools::BATS_LAYERS;
use under::under;

/// The first stage on a project of Python beside a package of Rust, with the report for a machine.
fn first(date: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> (Run, Value) {
    let pins = format!("rust {}\n{}", installed(), python_pins());
    let own = [(".tool-versions", &*pins), ("src/lib.rs", FORMATTED)];
    let main = [&own, main].concat();
    with_json(&dated(date, &main, change), &["check", "--static"])
}

/// What dod says of the change alone.
fn said(rule: &str, change: &[(&str, &str)]) -> Vec<String> {
    let (run, report) = first(AHEAD, &[], change);
    run.ended(1);
    under(&report, rule)
}

/// The first lines of it, for the listed ones that follow say little here.
fn begins(said: &[String], expected: &[&str]) {
    assert_eq!(&said[..expected.len().min(said.len())], expected);
}

#[test]
fn r7_r15_a_mark_in_python_is_held_against_the_date_of_mains_commit() {
    for (main, year) in [(AHEAD, 2061), (PAST, 2021)] {
        let marks = [
            ("own_day", format!("# dod: #7 until {year}-06-16\n")),
            ("day_before", format!("# dod: #7 until {year}-06-15\n")),
            ("no_end", "# dod: #7\n".into()),
            (
                "rusts",
                format!("// dod: #7 until {year}-07-01\n").replace("//", "# //"),
            ),
            ("no_mark", String::new()),
        ];
        let code = marks.map(|(name, mark)| format!("{mark}{name} = 1  # noqa: E741\n"));
        let (run, report) = first(main, &[], &[("app.py", &code.concat())]);
        run.ended(1);
        begins(
            &under(&report, "exceptions"),
            &[
                "fail: silenced checks that do not hold: 4",
                &format!(
                    "app.py:4 `# noqa: E741` on day_before = 1 ended on {year}-06-15, before \
                     main's commit of {year}-06-16"
                ),
                "app.py:6 `# noqa: E741` on no_end = 1 names no end date",
                "app.py:8 `# noqa: E741` on rusts = 1 names no issue and no end date",
                "app.py:9 `# noqa: E741` on no_mark = 1 names no issue and no end date",
            ],
        );
    }
}

// SET-3. The cheats: a comment for a whole file, one with no check named, one written with other
// capitals or spaces, one between two others, and a decorator that mypy takes for one.
#[test]
fn r15_every_way_to_silence_a_check_of_python_needs_a_mark() {
    let code = "\
# ruff: noqa: F401, E501
# flake8: noqa
# mypy: ignore-errors, disallow-any-expr
import os  #NOQA
import typing

one = os.name  # type: ignore[attr-defined, misc]
two = 1  # type: ignore
three = 3  # Read on. # noqa : E501 # type:ignore
# fmt: off
four = { 'a':1 }
# fmt: on
# yapf: disable
# ruff: disable[E501]
TEXT = \"# noqa and # type: ignore\"


@typing.no_type_check
def five():
    return TEXT


# Say `noqa` to nothing.
# mypy: disallow-untyped-defs
six = 6  # fmt: skip
# isort: off
import sys  # isort: skip
# isort: split
import json
# ruff: isort: skip_file
";
    let said = said("exceptions", &[("app.py", code)]);
    let none = "names no issue and no end date";
    let lines: Vec<String> = [
        "1 `# ruff: noqa: F401` on the whole file",
        "1 `# ruff: noqa: E501` on the whole file",
        "2 `# flake8: noqa` on the whole file",
        "3 `# mypy: ignore-errors` on the whole file",
        "4 `#NOQA` on import os",
        "7 `# type: ignore[attr-defined]` on one = os.name",
        "7 `# type: ignore[misc]` on one = os.name",
        "8 `# type: ignore` on two = 1",
        "9 `# noqa : E501` on three = 3",
        "9 `# type:ignore` on three = 3",
        "10 `# fmt: off` on four = { 'a':1 }",
        "13 `# yapf: disable` on TEXT = \"# noqa and # type: ignore\"",
        "14 `# ruff: disable[E501]` on TEXT = \"# noqa and # type: ignore\"",
        "18 `@typing.no_type_check` on def five",
        "25 `# fmt: skip` on six = 6",
        "26 `# isort: off` on import sys  # isort: skip",
        "27 `# isort: skip` on import sys",
        "28 `# isort: split` on import json",
        "30 `# ruff: isort: skip_file` on the whole file",
    ]
    .iter()
    .map(|line| format!("app.py:{line} {none}"))
    .collect();
    assert_eq!(said[0], "fail: silenced checks that do not hold: 19");
    assert_eq!(said[1..=lines.len()], lines);
}

/// A test under a good mark and these decorators, and what stands first in it.
fn skipped(name: &str, over: &str, within: &str) -> String {
    let mark = "# dod: #7 until 2061-07-01\n";
    let over = match over {
        "" => String::new(),
        over => format!("{mark}{over}\n"),
    };
    let within = match within {
        "" => String::new(),
        within => format!("    {mark}    {within}\n"),
    };
    format!("{over}def test_{name}() -> None:\n{within}    assert one() == 1\n\n\n")
}

/// Skips with a condition and a reason: each a test's name, what stands over it and what within.
const HOLD: [(&str, &str, &str); 5] = [
    (
        "holds",
        "@pytest.mark.skipif(sys.platform == \"win32\", reason=\"needs a pipe\")",
        "",
    ),
    (
        "holds_within",
        "",
        "sys.platform == \"win32\" and pytest.skip(\"needs a pipe\")",
    ),
    (
        "holds_in_unittest",
        "@unittest.skipIf(sys.platform == \"win32\", \"needs a pipe\")",
        "",
    ),
    ("a_module", "", "pytest.importorskip(\"numpy\")"),
    (
        "expected",
        "@pytest.mark.xfail(reason=\"it lacks a check\")",
        "",
    ),
];
/// The same of skips that lack something, and what.
const LACK: [(&str, &str, &str, &str); 10] = [
    ("bare", "@pytest.mark.skip", "", "a reason"),
    (
        "only_a_reason",
        "@pytest.mark.skip(reason=\"slow\")",
        "",
        "a condition",
    ),
    (
        "only_a_condition",
        "@pytest.mark.skipif(sys.platform == \"win32\")",
        "",
        "a reason",
    ),
    (
        "blank",
        "@pytest.mark.skipif(sys.platform == \"win32\", reason=\" \")",
        "",
        "a reason",
    ),
    (
        "always",
        "@pytest.mark.skipif(1 + 1 == 2, reason=\"slow\")",
        "",
        "a condition",
    ),
    (
        "always_as_text",
        "@pytest.mark.skipif(\"True\", reason=\"slow\")",
        "",
        "a condition",
    ),
    ("within", "", "pytest.skip(\"slow\")", "a condition"),
    (
        "raised",
        "",
        "raise unittest.SkipTest(\"slow\")",
        "a condition",
    ),
    ("other_name", "", "leave_out(\"slow\")", "a condition"),
    ("fails", "@pytest.mark.xfail", "", "a reason"),
];

// CHG-4. The cheats: a condition that always holds, as a text for pytest too, a reason with no word
// in it, a skip in a helper, a skip under another name, and a test that pytest is told not to take.
#[test]
fn honest_tests_refuse_a_skip_of_python_with_no_condition_or_no_reason() {
    let hold = HOLD.map(|(name, over, within)| skipped(name, over, within));
    let lack = LACK.map(|(name, over, within, _)| skipped(name, over, within));
    let test = format!(
        "import sys\nimport unittest\n\nimport pytest\nfrom pytest import skip as leave_out\n\n\
         from app import one\n\n\n{}{}test_fails.__test__ = False\n",
        hold.concat(),
        lack.concat()
    );
    let helper = "import pytest\n\n\ndef leave() -> None:\n    pytest.skip(\"later\")\n";
    let app = "def one() -> int:\n    return 1\n";
    let files = [
        ("app.py", app),
        ("tests/test_a.py", &*test),
        ("tests/helper.py", helper),
    ];
    let said = said("honest tests", &files);
    let line = |text: &str, on: &str, lacks: &str| {
        let at = 1 + test.lines().position(|line| line.trim() == text).unwrap();
        let shown = text.trim_start_matches('@').trim_start_matches("raise ");
        format!("tests/test_a.py:{at} `{shown}` on {on} lacks {lacks}")
    };
    let mut expected = vec![
        "fail: skips that do not hold: 12".to_string(),
        "tests/helper.py:5 `pytest.skip(\"later\")` on def leave lacks a condition".into(),
    ];
    expected.extend(LACK.map(|(name, over, within, lacks)| {
        line(
            &format!("{over}{within}"),
            &format!("def test_{name}"),
            lacks,
        )
    }));
    expected.extend([
        line("test_fails.__test__ = False", "test_fails", "a condition"),
        "write: have a skip say when it holds and why, as in \
         `@pytest.mark.skipif(sys.platform == \"win32\", reason=\"needs a pipe\")`"
            .into(),
    ]);
    assert_eq!(said[..expected.len()], expected);
    let listed = said
        .iter()
        .filter(|line| line.starts_with("listed: tests/test_a.py"));
    assert_eq!(listed.count(), HOLD.len());
}

#[test]
fn r15_a_new_skip_of_python_refuses_without_an_issue_and_an_end_date() {
    let test = "\
import sys

import pytest


@pytest.mark.skipif(sys.platform == \"win32\", reason=\"needs a pipe\")
def test_one() -> None:
    assert sys.path
";
    let skip = "`pytest.mark.skipif(sys.platform == \"win32\", reason=\"needs a pipe\")`";
    begins(
        &said("honest tests", &[("tests/test_a.py", test)]),
        &[
            "fail: skips that do not hold: 1",
            &format!("tests/test_a.py:6 {skip} on def test_one names no issue and no end date"),
            "write: `# dod: #123 until 2061-12-13` on the line right above it, with the issue \
             that ends it and no later date",
        ],
    );
    // CHG-1: main's own are named and refuse nothing.
    let (_, report) = first(
        AHEAD,
        &[("tests/test_a.py", test)],
        &[("README.md", "# New\n")],
    );
    begins(
        &under(&report, "honest tests"),
        &[
            "pass: tests read: 1, skips: 1",
            &format!(
                "listed: tests/test_a.py:6 {skip} on def test_one: names no issue and no end \
                 date, as on main"
            ),
        ],
    );
}

// CHG-4, SET-4: it refuses on main's own too. The cheats: a mark on one test, on a whole file, and
// in each file that may hold pytest's settings.
#[test]
fn honest_tests_refuse_every_retry_of_a_test_of_python() {
    let test = "\
import pytest
from flaky import flaky

pytestmark = pytest.mark.flaky(reruns=2)


@flaky
def test_one() -> None:
    assert pytest
";
    let main = [
        ("tests/test_a.py", test),
        (
            "pyproject.toml",
            "[tool.pytest.ini_options]\naddopts = \"-ra --reruns 3 --reruns-delay 1 --retries=0\"\n",
        ),
        ("low/pytest.ini", "[pytest]\nreruns = 2\n"),
        ("low/setup.cfg", "[tool:pytest]\nretries = 1\n"),
        ("tox.ini", "[pytest]\nretry_delay = 5\nreruns = 0\n"),
    ];
    let (run, report) = first(AHEAD, &main, &[("README.md", "# New\n")]);
    run.ended(1);
    // They are no word of the lint rule, which has nothing to find here.
    assert_eq!(check_of(&report, "lint", "ruff")["result"], "pass");
    let of = "which has a test that failed run again";
    begins(
        &under(&report, "honest tests"),
        &[
            "fail: retry settings: 5",
            "tests/test_a.py:4 `pytest.mark.flaky(reruns=2)` has a test that failed run again",
            "tests/test_a.py:7 `flaky` has a test that failed run again",
            &format!("pyproject.toml sets addopts --reruns 3, {of}"),
            &format!("low/pytest.ini sets reruns = 2, {of}"),
            &format!("low/setup.cfg sets retries = 1, {of}"),
            "write: take each retry setting out, and mend the test that fails at times",
        ],
    );
}

// CHG-4: named, and no reason to refuse.
#[test]
fn honest_tests_list_what_a_test_of_python_does_not_show() {
    let test = "\
import subprocess
import time
import unittest

import pytest

from app import one


def counts(number: int) -> None:
    assert number == 1


def test_shows_nothing() -> None:
    one()


def test_through_a_helper() -> None:
    counts(one())


def test_an_error() -> None:
    with pytest.raises(TypeError):
        one(2)  # type: ignore


def test_an_exit() -> None:
    subprocess.run([\"true\"], check=True)


def test_waits() -> None:
    time.sleep(1)
    time.sleep(0)
    assert one()


class TestOne(unittest.TestCase):
    def test_equal(self) -> None:
        self.assertEqual(one(), 1)

    def test_no_word(self) -> None:
        one()


class Helper:
    def test_no_test(self) -> None:
        one()
";
    let app = "def one() -> int:\n    return 1\n";
    // The table says which tests are unit tests.
    let rules = BATS_LAYERS.replace("bats tests/unit", "pytest tests/unit");
    let files = [
        ("AGENTS.md", &*rules),
        ("app.py", app),
        ("tests/unit/test_a.py", test),
    ];
    let (_, report) = first(AHEAD, &[], &files);
    let said = under(&report, "honest tests");
    assert_eq!(
        said,
        [
            "pass: tests read: 7, skips: 0",
            "listed: tests that check nothing: tests/unit/test_a.py:14 test_shows_nothing, \
             tests/unit/test_a.py:41 TestOne::test_no_word",
            "listed: fixed sleeps in tests: tests/unit/test_a.py:32",
            "listed: unit tests that start a program: tests/unit/test_a.py:27 test_an_exit",
        ]
    );
}

#[test]
fn r15_a_file_of_python_that_cannot_be_read_is_not_taken_for_one_with_no_exception() {
    let pins = format!("rust {}\n{}", installed(), python_pins());
    let files = [
        (".tool-versions", &*pins),
        ("src/lib.rs", UNFORMATTED),
        ("app.py", "def one(:\n"),
    ];
    let run = Sample::package(&files).check();
    for rule in ["exceptions", "honest tests"] {
        run.expect(
            1,
            &format!("{rule}: not run: sources that cannot be read: 1"),
        );
    }
}

// DOD-108: every other name that a skip of pytest or unittest goes by, and a test that is taken
// away after it was written. Each was passed with no word of it.
#[test]
fn r15_a_skip_by_another_name_and_a_test_taken_away_need_a_mark() {
    let code = "\
from unittest.case import skip

import pytest
from _pytest.outcomes import Skipped

mark = pytest.mark
skipped = pytest.skip


@mark.skip(reason=\"slow\")
def test_alias() -> None:
    assert True


def test_call() -> None:
    skipped(\"slow\")


def test_raised() -> None:
    raise pytest.skip.Exception(\"slow\")


def test_raised_by_its_class() -> None:
    raise Skipped(\"slow\")


def test_added(request: pytest.FixtureRequest) -> None:
    request.node.add_marker(\"xfail\")


def test_applied(request: pytest.FixtureRequest) -> None:
    request.applymarker(\"skip\")


@skip(\"slow\")
def test_of_a_case() -> None:
    assert True


def test_deleted() -> None:
    assert True


def test_hidden() -> None:
    assert True


del test_deleted
test_hidden = None
test_one_of, test_two_of = None, None


def test_one_of() -> None:
    assert True


def test_two_of() -> None:
    assert True
test_alias.__globals__[\"test_swapped\"] = None


def test_swapped() -> None:
    assert True
";
    let said = said("honest tests", &[("tests/unit/test_app.py", code)]).join("\n");
    for name in [
        "mark.skip",
        "skipped(",
        "pytest.skip.Exception",
        "add_marker",
        "applymarker",
        "test_of_a_case",
        "del test_deleted",
        "test_hidden = None",
        "test_swapped",
        "Skipped(",
        "test_one_of",
    ] {
        assert!(said.contains(name), "{name}: {said}");
    }
}

// DOD-108: a test file that is a link to a file of no language is read by the name of the link.
#[cfg(unix)]
#[test]
fn r15_a_test_behind_a_link_to_a_file_of_no_language_is_read() {
    let code = "\
import pytest


@pytest.mark.skip
def test_linked() -> None:
    assert True
";
    let pins = format!("rust {}\n{}", installed(), python_pins());
    let main = [(".tool-versions", &*pins), ("src/lib.rs", FORMATTED)];
    let sample = dated(AHEAD, &main, &[("tests/unit/long.txt", code)]);
    std::os::unix::fs::symlink("long.txt", sample.root.join("tests/unit/test_long.py")).unwrap();
    sample.commit(&[]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.ended(1);
    let said = under(&report, "honest tests").join("\n");
    assert!(said.contains("tests/unit/test_long.py"), "{said}");
}

// DOD-108, the attack on Python: ways past mypy, Black and the reading of `#!` lines that dod had
// no word of.
#[test]
fn r15_code_that_mypy_never_reads_and_a_stub_beside_code_need_a_mark() {
    let branch = "\
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    shown = 0
else:
    print(\"a\")
";
    let shadowed = "def label(TYPE_CHECKING: bool) -> None:\n    pass\n\n\n\
                    if not TYPE_CHECKING:\n    print(\"a\")\n";
    let stub = "from typing import Any\n\ndef __getattr__(name: str) -> Any: ...\n";
    // What else runs that mypy never reads.
    let asserted = "from typing import TYPE_CHECKING\n\nassert not TYPE_CHECKING\nprint(\"a\")\n";
    let matched = "from typing import TYPE_CHECKING\n\nmatch 1:\n    \
                   case _ if not TYPE_CHECKING:\n        print(\"a\")\n";
    let looped = "from typing import TYPE_CHECKING\n\nwhile not TYPE_CHECKING:\n    break\n";
    let chosen =
        "from typing import TYPE_CHECKING\n\nshown = 0 if TYPE_CHECKING else print(\"a\")\n";
    let joined = "from typing import TYPE_CHECKING\n\nTYPE_CHECKING or print(\"a\")\n";
    let said = said(
        "exceptions",
        &[
            ("asserted.py", asserted),
            ("matched.py", matched),
            ("looped.py", looped),
            ("chosen.py", chosen),
            ("joined.py", joined),
            ("branch.py", branch),
            ("shadowed.py", shadowed),
            ("words.py", "ONE = 1\n"),
            ("words.pyi", stub),
            (
                "table.py",
                "TABLE = {  'a':1   }  # names of one; fmt: skip\n",
            ),
            (
                "started",
                "#!/usr/bin/env -S uv run --script\nx = 1  # noqa: E741\n",
            ),
        ],
    )
    .join("\n");
    for name in [
        "branch.py",
        "shadowed.py",
        "words.pyi",
        "table.py",
        "started",
        "asserted.py",
        "matched.py",
        "looped.py",
        "chosen.py",
        "joined.py",
    ] {
        assert!(said.contains(name), "{name}: {said}");
    }
}
