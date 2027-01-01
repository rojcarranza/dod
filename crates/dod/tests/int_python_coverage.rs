//! Piece 67 of the build plan: coverage of the changed lines of Python (CHG-2, CHG-3, SET-4). Every
//! sample names its rule or requirement and expects its result and reason (TST-1, TST-2). The
//! cheats are the easiest ways found to have an untested line pass (TST-3).

mod asks;
mod common;
mod gate;
mod json;
mod kept;
mod models;
mod python_layers;
mod python_tools;
mod refused;

use common::{FORMATTED, MANIFEST, Run, Sample, UNFORMATTED, installed};
use gate::gate;
use json::{check_of, with_json};
use kept::{as_on, gate_on, kept, on_systems};
use python_layers::{
    IN_PROPERTY, IN_UNIT, LIST, PROPERTY, PYTEST_LAYERS, RULES, SETTINGS, UNIT, WORDS, coverage,
    layers_beside, list,
};
use python_tools::{python_pins, version};
use refused::Refused;
use serde_json::{Value, json};

const REACHES: &str = "  write: a test that a layer's command runs in the unit, integration or \
                       property layer and that reaches these lines, or take them out: ";
const IN_MORE: &str = "tests/unit/test_more.py";
/// A changed line of code that no test runs, so a `fail` would show that dod judged it.
const UNTESTED: (&str, &str) = ("never.py", "NEVER = 1\n");
const TYPES: &str = "def count(text: str) -> int: ...\n";

/// A function with this many lines of code, all but the first of which run only where it is called.
fn function(name: &str, lines: usize) -> String {
    let steps = "    n += 1\n".repeat(lines - 2);
    format!("def {name}(n: int) -> int:\n{steps}    return n\n")
}

/// 100 changed lines of code, of which a test runs all but the `untested` of `never.py`. Four are
/// those of the test itself.
fn hundred(untested: usize) -> [(&'static str, String); 2] {
    let ran = 95 - untested;
    let code = format!(
        "{}\n\n{}",
        function("ran", ran),
        function("never", untested + 1)
    );
    let test = format!(
        "from more import ran\n\n\ndef test_counts_up() -> None:\n    up = ran(0)\n    \
         assert up == {}\n",
        ran - 2
    );
    [("more.py", code), (IN_MORE, test)]
}

fn borrowed<'a>(files: &'a [(&'a str, String)]) -> Vec<(&'a str, &'a str)> {
    let files = files.iter();
    files.map(|(name, text)| (*name, text.as_str())).collect()
}

fn checked(change: &[(&str, &str)]) -> Run {
    gate(&layers_beside(&[], change))
}

// The cheats: coverage.py's own mark on the untested function, and settings in each file it reads
// that leave the function, its file or a kind of line out, or have it stop at once (SET-4).
#[test]
fn r4_94_of_100_changed_lines_of_python_refuse_whatever_the_settings_say() {
    let mut change = hundred(6);
    let code = &mut change[0].1;
    *code = code.replace(
        "def never(n: int) -> int:",
        "def never(n: int) -> int:  # pragma: no cover",
    );
    let settings = "\
omit = [\"more.py\"]
source = [\"tests\"]
data_file = \"/dev/null\"

[tool.coverage.report]
exclude_also = [\"n \", \"return\"]
fail_under = 0
";
    let settings = format!("{SETTINGS}\n[tool.coverage.run]\n{settings}");
    let ini = "[run]\nomit = *\nplugins = no_such_plugin\n[report]\nexclude_lines = .*\n";
    let mut change = borrowed(&change);
    change.extend([("pyproject.toml", &*settings), (".coveragerc", ini)]);
    let (run, report) = with_json(&layers_beside(&[], &change), &["check"]);
    for line in [
        "tests run, unit: pass: tests that passed: 2",
        "  cause: under 95% refuses, and a line that no test ran counts as untested whatever mark it \
         carries and whatever the project's own settings of coverage.py say",
        "refused",
    ] {
        run.expect(1, line);
    }
    run.refuses(1, &["coverage"]);
    let check = check_of(&report, "coverage", "coverage.py");
    assert_eq!(
        (&check["language"], &check["tool_version"]),
        (&json!("Python"), &json!(coverage()))
    );
    assert_eq!(
        (&check["passed"], &check["failed"]),
        (&json!(94), &json!(6))
    );
    let first = 95 - 6 + 4;
    run.expect(1, &format!("{REACHES}more.py {first} to {}", first + 5));
}

// Whoever starts dod may have settings of coverage.py of their own (RUN-3).
#[test]
fn r4_95_of_100_changed_lines_of_python_pass_and_the_other_5_are_named() {
    let sample = layers_beside(&[], &borrowed(&hundred(5)));
    let run = common::run(
        &sample.root,
        &["check"],
        &[
            ("COVERAGE_FILE", "/dev/null"),
            ("COVERAGE_PROCESS_START", "/no/such/file"),
            ("COVERAGE_RCFILE", "/no/such/file"),
        ],
    );
    for line in [
        "coverage: pass: a test ran 95 of 100 changed lines of code (95.0%), and the target is \
         100%. Of the whole project's, 116 of 147 ran (78.9%)",
        "  ·   changed lines of code that no test ran: more.py 94 to 98",
        "pass",
    ] {
        run.expect(0, line);
    }
}

// A line that nothing reaches counts, however little there is to it.
#[test]
fn r3_every_line_of_python_that_no_test_ran_counts_as_untested() {
    let shapes = "\
\"\"\"What stands here is no code.\"\"\"

from __future__ import annotations

from functools import cache
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from collections.abc import Iterable


class Shape:
    \"\"\"Nor is this.\"\"\"

    sides: int

    def name(self, known: Iterable[str]) -> str:
        # A comment.
        if not known:
            return \"none\"
        try:
            found = [
                one.strip().lower().replace(\"-\", \" \").replace(\"_\", \" \")
                for one in known
                if one != \"a word that no shape has as its name\"
            ]
        except AttributeError as why:
            raise ValueError from why
        else:
            found = sorted(
                found,
                key=lambda one: (
                    len(one),
                    one,
                ),
            )
        while found:
            break
        return \", \".join(
            # A comment within it.
            found
        )


@cache
def later() -> None: ...


def never(what: object) -> str:
    text = \"\"\"
    one
    \"\"\"
    match what:
        case None:
            return text
        case _:
            pass
    if what:
        text = \"a\"
    return text
";
    let test = "\
from shapes import Shape


def test_names_a_shape() -> None:
    assert Shape().name([\"round\"]) == \"round\"
";
    let files = [("shapes.py", shapes), (IN_MORE, test), UNTESTED];
    let run = checked(&files);
    run.refuses(1, &["coverage"]);
    let untested = "never.py 1; shapes.py 20, 27 to 28, 50 to 60";
    run.expect(1, &format!("{REACHES}{untested}"));
}

// CHG-2. The program ends in a way that skips what Python does at its end, turns into another
// program, or is stopped, and each ran a line that nothing else runs.
#[test]
fn chg_2_the_lines_that_a_started_program_runs_count_and_what_it_prints_stays_as_it_was() {
    let program = "\
import multiprocessing
import os
import signal
import sys
import threading


def fork() -> None:
    print(\"forked\", flush=True)


def leave() -> None:
    print(\"left\", flush=True)
    os._exit(3)


def turn() -> None:
    print(\"turned\", flush=True)
    os.execv(sys.executable, [sys.executable, \"ways.py\", \"last\"])


def stop() -> None:
    print(\"stopped\", flush=True)
    os.kill(os.getpid(), signal.SIGTERM)


def thread() -> None:
    print(\"threaded\", flush=True)


def last() -> None:
    print(\"last\", flush=True)


if __name__ == \"__main__\":
    if sys.argv[1] == \"fork\":
        started = multiprocessing.get_context(\"fork\").Process(target=fork)
        started.start()
        started.join()
    elif sys.argv[1] == \"thread\":
        threading.Thread(target=thread).start()
    else:
        {\"leave\": leave, \"turn\": turn, \"stop\": stop, \"last\": last}[sys.argv[1]]()
";
    let test = "\
import subprocess
import sys

import pytest

ENDS = [
    (\"fork\", 0, \"forked\\n\"),
    (\"leave\", 3, \"left\\n\"),
    (\"turn\", 0, \"turned\\nlast\\n\"),
    (\"stop\", -15, \"stopped\\n\"),
    (\"thread\", 0, \"threaded\\n\"),
]


@pytest.mark.parametrize((\"way\", \"code\", \"said\"), ENDS)
def test_ends(way: str, code: int, said: str) -> None:
    asked = [sys.executable, \"ways.py\", way]
    out = subprocess.run(asked, capture_output=True, check=False, text=True)
    assert (out.returncode, out.stdout, out.stderr) == (code, said, \"\")
";
    let files = [
        ("ways.py", program),
        ("tests/integration/test_ways.py", test),
    ];
    checked(&files).expect(
        0,
        "coverage: pass: a test ran 43 of 43 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 64 of 90 ran (71.1%)",
    );
}

// CHG-2 counts the product's lines for the unit, integration and property layers alone. Each test
// here reaches a file that no other test does, and its own lines count.
#[test]
fn chg_2_a_file_that_only_a_test_of_the_last_stage_reaches_counts_as_untested() {
    let test = |file: &str| {
        format!("from {file} import one\n\n\ndef test_{file}() -> None:\n    assert one() == 1\n")
    };
    let fuzz = test("fuzzed")
        .replace("test_fuzzed()", "test_fuzzed(seed: int)")
        .replace(
            "\n\n\ndef",
            "\n\n\n@pytest.mark.parametrize(\"seed\", range(1, 257))\ndef",
        );
    let code = "def one() -> int:\n    return 1\n";
    let run = checked(&[
        ("ended.py", code),
        ("fuzzed.py", code),
        ("smoked.py", code),
        ("agreed.py", code),
        ("tests/e2e/test_ended.py", &test("ended")),
        (
            "tests/fuzz/test_fuzzed.py",
            &format!("import pytest\n\n{fuzz}"),
        ),
        ("tests/smoke/test_smoked.py", &test("smoked")),
        ("tests/contract/test_agreed.py", &test("agreed")),
    ]);
    for line in [
        "tests run, end-to-end: pass: tests that passed: 2",
        "tests run, smoke: pass: tests that passed: 2",
        "tests run, contract: pass: tests that passed: 2",
        &format!("{REACHES}agreed.py 1 to 2; ended.py 1 to 2; fuzzed.py 1 to 2; smoked.py 1 to 2"),
    ] {
        run.expect(1, line);
    }
    run.refuses(1, &["coverage"]);
}

#[test]
fn chg_2_a_test_of_each_layer_counts_and_one_of_the_last_stage_for_its_own_lines() {
    let files = [
        (
            "count.py",
            "#!/usr/bin/env python3\nimport sys\n\nfrom words import count\n\nprint(count(sys.argv[1]))\nprint(end=\"\")\n",
        ),
        (IN_PROPERTY, &format!("{PROPERTY}\n\nLAST = 1\n")),
        (
            "tests/e2e/test_more.py",
            "def test_none() -> None:\n    assert not \"\"\n",
        ),
    ];
    checked(&files).expect(
        0,
        "coverage: pass: a test ran 4 of 4 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 25 of 51 ran (49.0%)",
    );
}

// CHG-2. A test in another language, which a second row of the layer names, reaches the code by
// starting the project's Python.
#[test]
fn chg_2_the_lines_of_python_that_a_rust_test_starts_count() {
    let row = "| integration | `pytest tests/integration` | gate |";
    let rules = PYTEST_LAYERS.replace(
        row,
        &format!("{row}\n| integration | `cargo nextest run --test starts` | gate |"),
    );
    let nextest = version("cargo-nextest");
    let pins = format!(
        "rust {}\ncargo-nextest {nextest}\n{}",
        installed(),
        python_pins()
    );
    let starts = "\
use std::process::Command;

#[test]
fn starts() {
    let out = Command::new(\"python3\").arg(\"started.py\").output();
    assert_eq!(out.unwrap().stdout, b\"one\\n\");
}
";
    let main = [
        (RULES, &*rules),
        (".tool-versions", &pins),
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", FORMATTED),
        ("tests/starts.rs", starts),
        ("started.py", "print(\"one\")\n"),
    ];
    let more = "import os\n\nif os.sep:\n    print(\"one\")\nelse:\n    print(\"other\")\n";
    let sample = layers_beside(&main, &[("started.py", more), UNTESTED]);
    let run = gate(&sample);
    run.refuses(1, &["coverage"]);
    run.expect(1, &format!("{REACHES}never.py 1; started.py 6"));
}

/// What the comment on the last report says of coverage.
fn comment(sample: &Sample) -> String {
    let shown = common::run(&sample.root, &["show", "comment"], &[]);
    shown.ended(0);
    let mut lines = shown.out.lines();
    let row = lines.find(|line| line.starts_with("- ") && line.contains("**Coverage:**"));
    row.unwrap_or_else(|| panic!("{}", shown.out)).into()
}

// The comment once said that no changed line needs a test, of a change that dod had not judged.
#[test]
fn rpt_5_the_comment_says_what_the_tests_ran_of_a_change_to_python_alone() {
    let sample = layers_beside(&[], &borrowed(&hundred(5)));
    gate(&sample).ended(0);
    assert_eq!(
        comment(&sample),
        "- ✅ **Coverage:** a test ran 95 of 100 changed lines (95.0%), and 95% is enough"
    );

    let more = format!("# Counts the words of a text.\n{WORDS}");
    let sample = layers_beside(&[], &[("words.py", &more), ("words.pyi", TYPES)]);
    gate(&sample).expect(
        0,
        "coverage: does not apply: the change adds no line of code in Rust, Shell or Python",
    );
    assert_eq!(
        comment(&sample),
        "- ✅ **Coverage:** the change adds no line of code in Rust, Shell or Python"
    );
}

// CHG-2: each system runs one of the two ways, and `dod join` counts what both ran.
#[test]
fn chg_2_the_lines_of_python_that_each_system_ran_count_together() {
    let rules = on_systems("linux, macos", PYTEST_LAYERS);
    let code = "\
import os


def way() -> str:
    if os.environ.get(\"SAMPLE_SYSTEM\") == \"linux\":
        return \"one\"
    return \"other\"
";
    let test = "from ways import way\n\n\ndef test_way() -> None:\n    assert way()\n";
    let change = [("ways.py", code), (IN_MORE, test)];
    let sample = layers_beside(&[(RULES, &rules)], &change);
    let (_, linux) = gate_on(&sample, "linux");
    let join = |results: &[&Value]| {
        let folder = kept(&sample, "results", results);
        common::run(&sample.root, &["join", folder.to_str().unwrap()], &[])
    };
    join(&[&linux, &as_on("macos", &linux)]).expect(1, "coverage: fail: a test ran 7 of 8 changed lines of code (87.5%), and the target is 100%. Of the whole project's, 28 of 55 ran on linux (50.9%) and 28 of 55 ran on macos (50.9%)");
    let (_, macos) = gate_on(&sample, "macos");
    join(&[&linux, &macos]).expect(0, "coverage: pass: a test ran 8 of 8 changed lines of code (100.0%), and the target is 100%. Of the whole project's, 28 of 55 ran on linux (50.9%) and 28 of 55 ran on macos (50.9%)");
}

#[test]
fn r1_another_coverage_than_the_pinned_one_is_not_asked() {
    let found = coverage();
    let own = format!("coverage=={found}\n");
    for (pin, saw, write) in [
        (
            "coverage==7.12.0\n",
            format!("pinned coverage 7.12.0 ({LIST}), found {found}"),
            "install coverage 7.12.0 beside the project's packages, such as in its `.venv`",
        ),
        (
            "",
            format!("no tracked pin file names an exact coverage version, found {found}"),
            &format!(
                "have the project's lock name it, or write `coverage=={found}` in {LIST}, install \
                 from that file and commit it"
            ),
        ),
    ] {
        let run = checked(&[(LIST, &list().replace(&own, pin)), UNTESTED]);
        run.expect(1, "tests run, unit: pass: tests that passed: 1");
        run.expect(1, &format!("coverage: not run: {saw}"));
        run.expect(1, &format!("  write: {write}"));
    }
}

#[test]
fn r9_coverage_of_python_is_not_run_when_the_tests_did_not_run_or_a_layer_did_not_pass() {
    let pins = format!("rust {}\n{}", installed(), python_pins());
    let wrong = UNIT.replace("== 2", "== 3");
    let fails = "def test_fails() -> None:\n    assert not \"a\"\n";
    let beside = |library: &str| {
        let main = [(".tool-versions", &*pins), ("Cargo.toml", MANIFEST)];
        layers_beside(&main, &[("src/lib.rs", library), UNTESTED])
    };
    for (run, saw) in [
        (
            beside(FORMATTED).check(),
            "`--static` asks for the first stage alone",
        ),
        (
            gate(&beside(UNFORMATTED)),
            "a stage before this one did not pass: format",
        ),
        (
            checked(&[(IN_UNIT, &wrong)]),
            "a stage before this one did not pass: the unit layer",
        ),
        // Its own lines are the ones that wait for that layer.
        (
            checked(&[("tests/e2e/test_fails.py", fails)]),
            "a stage before this one did not pass: the end-to-end layer",
        ),
    ] {
        run.expect(run.code, &format!("coverage: not run: {saw}"));
    }
}

// The faults planted before 0.2.0 (docs/trials/python-and-bitbucket.md): a file of tests was known by
// its folder alone, so the lines of one beside the code counted as the product's.
#[test]
fn chg_2_a_file_of_python_tests_beside_the_code_counts_for_its_own_lines() {
    let folder = "`pytest tests/e2e`";
    let rules = PYTEST_LAYERS.replace(folder, "`pytest tests/e2e test_beside.py`");
    let test = "def test_none() -> None:\n    assert not \"\"\n";
    let sample = layers_beside(&[(RULES, &rules)], &[("test_beside.py", test)]);
    gate(&sample).expect(
        0,
        "coverage: pass: a test ran 2 of 2 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 23 of 49 ran (46.9%)",
    );
}

#[test]
fn r3_a_file_of_python_that_cannot_be_read_is_not_run() {
    Sample::package(&[("half.py", "def half(:\n")])
        .check()
        .expect(
            1,
            "coverage: not run: half.py cannot be read as Python: SyntaxError: invalid syntax \
         (<unknown>, line 1)",
        );
}

// DOD-108, the attack on coverage: a file of the product passed for a file of tests, whose lines a
// test of the last stage may reach, by its name, by its line ends or by a name it gives mypy.
#[test]
fn r3_no_file_of_the_product_passes_for_one_that_only_mypy_or_a_test_reads() {
    let steps = "    n += 1\n".repeat(20);
    let unrun = format!("def unrun(n: int) -> int:\n{steps}    return n\n");
    let reached = |name: &str| {
        format!(
            "from {name} import unrun\n\n\ndef test_counts_up() -> None:\n    assert unrun(0) == 20\n"
        )
    };
    for name in ["openapi_spec", "ab_test"] {
        let file = format!("{name}.py");
        let run = checked(&[(&file, &unrun), ("tests/e2e/test_up.py", &reached(name))]);
        run.ended(1);
        assert!(run.out.contains("coverage: fail"), "{file}: {}", run.out);
    }
    let typed = format!(
        "def unrun(n: int, TYPE_CHECKING: bool = True) -> int:\n    if TYPE_CHECKING:\n    {}    return n\n",
        steps.replace("\n    ", "\n        ")
    );
    let test = "from typed import unrun\n\n\ndef test_counts_up() -> None:\n    assert unrun(0, False) == 0\n";
    let run = checked(&[("typed.py", &typed), ("tests/unit/test_typed.py", test)]);
    run.ended(1);
    assert!(run.out.contains("coverage: fail"), "{}", run.out);
    // DOD-108, its review: another import takes a new name of `TYPE_CHECKING`, or the name
    // `typing`, which the tools allow where settings of main's have them say nothing of it. What it
    // binds is true or has no such part, and no test calls the function.
    let quiet = format!(
        "{SETTINGS}\n[tool.mypy]\ndisable_error_code = [\"assignment\", \"attr-defined\", \"no-redef\"]\n\n\
         [tool.ruff.lint]\nignore = [\"F811\", \"I001\"]\n"
    );
    let tested: String = (0..60).map(|n| format!("N{n} = {n}\n")).collect();
    let test =
        "from taken import unrun\n\n\ndef test_is_there() -> None:\n    assert callable(unrun)\n";
    for (imports, condition) in [
        (
            "from typing import TYPE_CHECKING as TC\nimport os as TC\n",
            "TC",
        ),
        (
            "import typing\nimport os as typing\n",
            "typing.TYPE_CHECKING",
        ),
    ] {
        let imported = format!(
            "{imports}\n{tested}\n\ndef unrun(n: int) -> int:\n    if {condition}:\n    {}    return n\n",
            steps.replace("\n    ", "\n        ")
        );
        let change = [("taken.py", &*imported), ("tests/unit/test_taken.py", test)];
        let run = gate(&layers_beside(&[("pyproject.toml", &quiet)], &change));
        run.ended(1);
        assert!(run.out.contains("coverage: fail"), "{imports}: {}", run.out);
    }
    let run = checked(&[("ends.py", &unrun.replace('\n', "\r"))]);
    run.ended(1);
    assert!(run.out.contains("ends.py cannot be read"), "{}", run.out);
}
