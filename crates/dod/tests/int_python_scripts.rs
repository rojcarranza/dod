//! Piece 67 of the build plan: dod's own Python, each file run by itself on files written for it.
//! The samples of `dod check` run a copy of these files that is a part of the program, so only these
//! tests show which of their lines run.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const SOURCES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src");

/// A folder that goes with its test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("{name}-{}", std::process::id());
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder.canonicalize().unwrap())
    }

    fn put(&self, file: &str, text: &str) -> PathBuf {
        let path = self.0.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    /// dod names two of its files another way where it has Python load them.
    fn link(&self, script: &str, name: &str) {
        std::os::unix::fs::symlink(Path::new(SOURCES).join(script), self.0.join(name)).unwrap();
    }

    fn json(&self, file: &str) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.0.join(file)).unwrap()).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn printed(out: &Output) -> String {
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout.clone()).unwrap()
}

/// What dod's reader of Python says of one file.
fn read(name: &str, text: &str) -> Value {
    answer("python_source.py", name, text)
}

/// What a script that is given the names of files answers for one that holds this text.
fn answer(script: &str, name: &str, text: &str) -> Value {
    let folder = Folder::new(name);
    asked(script, &folder.put("read.py", text))
}

fn asked(script: &str, file: &Path) -> Value {
    let mut asked = Command::new("python3")
        .arg(Path::new(SOURCES).join(script))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = asked.stdin.take().unwrap();
    write!(input, "{}\0", file.display()).unwrap();
    drop(input);
    serde_json::from_str(&printed(&asked.wait_with_output().unwrap())).unwrap()
}

/// What a file holds of one kind, each as its line, what it is and what it lacks.
fn held(said: &Value, kind: &str) -> Vec<String> {
    let all = said["read"][kind].as_array().unwrap().iter();
    let one = |held: &Value| {
        let lacks = held["lacks"].as_str().unwrap_or("nothing");
        let what = held["what"].as_str().unwrap();
        format!("{} {what} lacks {lacks}", held["at"])
    };
    all.map(one).collect()
}

/// R2 of the PRD: a skip names a reason and a condition, however it is written.
#[test]
fn r2_each_way_to_skip_a_test_is_found_with_what_it_lacks() {
    let text = "\
import sys
import unittest as u
from unittest import TestCase

import pytest
from pytest import *

LATE = pytest.importorskip(\"late\")


@pytest.mark.skip
def test_one():
    pass


@pytest.mark.skipif(sys.platform == \"win32\", reason=\"needs a pipe\")
def test_two():
    pass


@pytest.mark.skipif(\"True\", reason=\"off\")
def test_three():
    pass


@u.skipIf(sys.version_info < (3, 12), \"needs 3.12\")
class TestFour(TestCase):
    def test_five(self):
        self.skipTest(\"\")

    @u.expectedFailure
    def test_six(self):
        if sys.platform == \"darwin\":
            skip(\"no such system\")
        raise u.SkipTest(\"always\")


def test_seven():
    try:
        import late
    except ImportError:
        skip(\"needs late\")


test_seven.__test__ = False


def test_eight():
    pytest.xfail(\"#7\") if LATE else sys.platform and mark.xfail
    match sys.platform:
        case \"linux\":
            skip(reason=\"a mac's\")


@pytest.mark.skipif(\"not python\", reason=\"no code\")
@flaky
@pytest.mark.flaky(reruns=2)
def test_nine():
    pass
";
    let said = read("skips", text);
    assert_eq!(
        held(&said, "skips"),
        [
            "8 pytest.importorskip(\"late\") lacks nothing",
            "11 pytest.mark.skip lacks a reason",
            "16 pytest.mark.skipif(sys.platform == \"win32\", reason=\"needs a pipe\") lacks nothing",
            "21 pytest.mark.skipif(\"True\", reason=\"off\") lacks a condition",
            "26 u.skipIf(sys.version_info < (3, 12), \"needs 3.12\") lacks nothing",
            "29 self.skipTest(\"\") lacks a reason",
            "31 u.expectedFailure lacks a reason",
            "34 skip(\"no such system\") lacks nothing",
            "35 u.SkipTest(\"always\") lacks a condition",
            "42 skip(\"needs late\") lacks nothing",
            "45 test_seven.__test__ = False lacks a condition",
            "49 pytest.xfail(\"#7\") lacks nothing",
            "49 mark.xfail lacks a reason",
            "52 skip(reason=\"a mac's\") lacks nothing",
            "55 pytest.mark.skipif(\"not python\", reason=\"no code\") lacks nothing",
        ]
    );
    assert_eq!(
        held(&said, "retries"),
        ["57 pytest.mark.flaky(reruns=2) lacks nothing"]
    );
}

/// R3 of the PRD: each silenced check is one that a change adds, however many a comment names.
#[test]
fn r3_each_check_that_a_comment_silences_is_found_by_itself() {
    let text = "\
# ruff: noqa: F401, E501
# mypy: disable-error-code=\"misc, arg-type\", ignore-errors
from typing import no_type_check

import os  # noqa
import re  # type: ignore[attr-defined, misc]

# ruff: disable[E741]
l = 1  # fmt: skip
NOTE = \"# noqa\"


@no_type_check
def one(): ...


# isort:skip_file
# ruff: isort: off
import sys  # note isort:skip
import io  # note isort: skip_file
import ast  # isort: skipped

# isort: split
import json
";
    let said = read("silenced", text);
    let all = said["read"]["silenced"].as_array().unwrap().iter();
    let all = all.map(|one| (one["what"].as_str().unwrap(), one["on"].as_str().unwrap()));
    let whole = "the whole file";
    assert_eq!(
        all.collect::<Vec<_>>(),
        [
            ("# ruff: noqa: F401", whole),
            ("# ruff: noqa: E501", whole),
            ("# mypy: disable-error-code=\"misc, arg-type\"", whole),
            ("# mypy: ignore-errors", whole),
            ("# noqa", "import os"),
            ("# type: ignore[attr-defined]", "import re"),
            ("# type: ignore[misc]", "import re"),
            ("# ruff: disable[E741]", "l = 1  # fmt: skip"),
            ("# fmt: skip", "l = 1"),
            ("@no_type_check", "def one"),
            ("# isort:skip_file", whole),
            ("# ruff: isort: off", "import sys  # note isort:skip"),
            ("# note isort:skip", "import sys"),
            ("# note isort: skip_file", "import io"),
            ("# isort: skipped", "import ast"),
            ("# isort: split", "import json"),
        ]
    );
}

/// R1 and R13 of the PRD: a test asserts something, waits for no fixed time, and one that starts a
/// program is no unit test.
#[test]
fn r13_what_each_function_does_is_told_through_its_imports() {
    let text = "\
import subprocess as sp
from time import sleep

import pytest


def helper(it):
    sleep(2)
    (it or it).close()
    sp.run([\"ls\"], check=True)


def test_one(helper):
    assert helper


async def test_two():
    with pytest.raises(ValueError):
        raise ValueError


class Holder:
    def test_none(self):
        self.assertTrue(1)
        sleep(0)
";
    let said = read("functions", text);
    let functions = said["read"]["functions"].as_array().unwrap().iter();
    let functions = functions.map(|one| {
        json!([
            one["path"],
            one["is_test"],
            one["asserts"],
            one["checks"],
            one["sleeps"],
            one["starts"]
        ])
    });
    assert_eq!(
        functions.collect::<Vec<_>>(),
        [
            json!([["helper"], false, false, true, [8], [10]]),
            json!([["test_one"], true, true, false, [], []]),
            json!([["test_two"], true, true, true, [], []]),
            json!([["Holder", "test_none"], false, true, false, [], []]),
        ]
    );
    let mentioned = &said["read"]["functions"][1]["mentions"];
    assert_eq!(*mentioned, json!(["helper"]));
}

/// R4 of the PRD: a line of code belongs to its smallest statement, and what Python never runs is no
/// line of code.
#[test]
fn r4_the_lines_of_each_statement_are_told_without_those_that_never_run() {
    let text = "\
\"\"\"Words.\"\"\"
import typing
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    import os
if typing.TYPE_CHECKING:
    import re
size: int


@staticmethod
def one(
    a,  # a comment
):
    global size

    try:
        size = [
            a,

        ]
    except ValueError:
        match a:
            case 1:
                pass
    else:
        size = 2
    finally:
        call(lambda:
             a)
";
    let said = read("statements", text);
    assert_eq!(
        said["read"]["statements"],
        json!([
            [2, 2, [2]],
            [3, 3, [3]],
            [5, 5, [5]],
            [7, 7, [7]],
            [12, 15, [12, 13, 14, 15]],
            [18, 18, [18]],
            [23, 23, [23]],
            [24, 24, [24]],
            [25, 25, [25]],
            [26, 26, [26]],
            [19, 22, [19, 20, 22]],
            [28, 28, [28]],
            [31, 31, [31]],
            [30, 31, [30]],
        ])
    );
}

/// R9 of the PRD: a file that cannot be read says so, and is never one that holds nothing.
#[test]
fn r9_a_file_that_is_no_python_says_why() {
    // DOD-108: Git takes a lone carriage return for no line end, and Python does.
    let said = read("lone", "ONE = 1\rTWO = 2\n");
    let why = said["error"].as_str().unwrap();
    assert!(why.contains("a lone carriage return"), "{why}");
    let said = read("broken", "def one(:\n");
    let why = said["error"].as_str().unwrap();
    assert!(why.starts_with("SyntaxError: "), "{why}");
}

/// R5 of the PRD: a function holds the lines of code of its body, and neither its docstring, its
/// blank lines and comments nor its decorators and head.
#[test]
fn r5_the_lines_of_code_in_the_body_of_each_function_are_told() {
    let text = "\
@decorated
def two(
    one: int,
) -> int:
    \"\"\"Say it
    twice.\"\"\"
    # Not counted.

    again = one  # Counted.
    return again


async def told_alone():
    \"\"\"Hold no code.\"\"\"


class Inner:
    def holds(self):
        @decorated
        def inside():
            pass

        return lambda: inside
";
    let said = answer("python_functions.py", "functions", text);
    // The line of each function's own name or word, and how many lines its body holds.
    let expected = json!([[2, 2], [13, 0], [18, 4], [20, 1], [23, 1]]);
    assert_eq!(said, json!({"functions": expected}));
    let said = answer("python_functions.py", "no-functions", "def one(:\n");
    let why = said["error"].as_str().unwrap();
    assert!(why.starts_with("SyntaxError: "), "{why}");
}

/// The Python that has coverage.py or pytest: the one beside that program.
fn beside(tool: &str) -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    let mut programs = std::env::split_paths(&path).map(|folder| folder.join(tool));
    let program = programs.find(|program| program.is_file()).unwrap();
    program.canonicalize().unwrap().with_file_name("python")
}

/// R4 of the PRD: what several processes ran counts together, and half a note counts for nothing.
#[test]
fn r4_the_lines_of_every_process_count_together() {
    let folder = Folder::new("ran");
    let notes = "\
import sys
from coverage import CoverageData
for name, lines in ((\"ran.1\", [1, 2]), (\"ran.2\", [2, 5])):
    data = CoverageData(f\"{sys.argv[1]}/{name}\")
    data.add_lines({\"/app/one.py\": lines})
    data.write()
";
    let python = beside("coverage");
    let wrote = Command::new(&python)
        .args(["-c", notes])
        .arg(&folder.0)
        .output();
    printed(&wrote.unwrap());
    folder.put("ran.3", "half a note");
    let said = Command::new(&python)
        .arg(Path::new(SOURCES).join("python_ran.py"))
        .arg(&folder.0)
        .output();
    let said: Value = serde_json::from_str(&printed(&said.unwrap())).unwrap();
    assert_eq!(said, json!({"/app/one.py": [1, 2, 5]}));
}

/// The search path with a folder of the test's at its end. dod's own stands before it where dod
/// notes the lines of this very test, and hands on.
fn search_path(folder: &Path) -> std::ffi::OsString {
    let own = std::env::var_os("PYTHONPATH").unwrap_or_default();
    let own = std::env::split_paths(&own).filter(|path| !path.as_os_str().is_empty());
    std::env::join_paths(own.chain([folder.to_path_buf()])).unwrap()
}

/// R1 of the PRD: a file of the project that runs from outside dod's copy is told, wherever it
/// stands, and a file of the copy or of a test's own is not.
#[test]
fn r1_each_file_that_runs_from_outside_the_copy_is_noted() {
    let folder = Folder::new("outside");
    let dod = Folder(folder.0.join("dod"));
    dod.put("outside/kept", "");
    dod.link("python_start.py", "sitecustomize.py");
    let (copy, project) = (folder.0.join("copy"), folder.0.join("project"));
    let told = json!({
        "places": [copy, project],
        "tracked": ["pkg/one.py", "alone.py"],
        "modules": {"pkg/one.py": "pkg/one.py"},
        "coverage": [],
    });
    dod.put("told.json", &told.to_string());
    // One of the project, one that was installed, one of the copy and one that is nobody's.
    let outside = [
        folder.put("project/alone.py", ""),
        folder.put("site-packages/pkg/one.py", ""),
    ];
    let others = [
        folder.put("copy/pkg/one.py", ""),
        folder.put("elsewhere/pkg/one.py", ""),
        folder.put("project/other.py", ""),
    ];
    // What stands behind dod's own still runs.
    let next = folder.put(
        "next/sitecustomize.py",
        "import sys\nsys.handed_on = True\n",
    );
    let mut path = search_path(&dod.0);
    path.push(":");
    path.push(next.parent().unwrap());
    let run = "\
import runpy, sys
for name in sys.argv[1:]:
    runpy.run_path(name)
print(sys.handed_on)
";
    let out = Command::new("python3")
        .args(["-c", &format!("{TRACED}{run}")])
        .args(outside.iter().chain(&others))
        .env("PYTHONPATH", path)
        .output();
    assert_eq!(printed(&out.unwrap()), "True\n");
    let [alone, one] = outside;
    let expected = [("alone.py", alone), ("pkg/one.py", one)];
    assert_eq!(
        noted(&dod),
        expected.map(|(name, path)| (name.to_string(), path)).into()
    );
}

/// Python traces no hook of its audit without this, and the lines of dod's would read as never run.
const TRACED: &str = "\
import gc
for one in gc.get_objects():
    if type(one).__name__ == \"Outside\":
        type(one).hook.__cantrace__ = True
";

/// The files that a Python noted as the project's from outside the copy.
fn noted(dod: &Folder) -> BTreeMap<String, PathBuf> {
    let mut noted = BTreeMap::new();
    for file in std::fs::read_dir(dod.0.join("outside")).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        let lines = text.lines().map(|line| serde_json::from_str(line).unwrap());
        noted.extend(lines.collect::<Vec<(String, PathBuf)>>());
    }
    noted
}

/// R1 of the PRD: an editable install of setuptools brings the modules of another working copy
/// through a finder of its own, and the folder never stands on the search path.
#[test]
fn r1_a_module_that_a_finder_brings_from_another_working_copy_is_noted() {
    let folder = Folder::new("finder");
    let dod = Folder(folder.0.join("dod"));
    dod.put("outside/kept", "");
    folder.put("temporary/kept", "");
    dod.link("python_start.py", "sitecustomize.py");
    let told = json!({
        "places": [folder.0.join("copy"), folder.0.join("project")],
        "tracked": [],
        "modules": {
            "pkg/__init__.py": "src/pkg/__init__.py",
            "pkg/one.py": "src/pkg/one.py",
            "tool.py": "tool.py",
            "made.py": "made.py",
            "same.py": "same.py",
        },
        "coverage": [],
    });
    dod.put("told.json", &told.to_string());
    let whole = folder.put("other/src/pkg/__init__.py", "");
    let one = folder.put("other/src/pkg/one.py", "");
    let tool = folder.put("other/tool.py", "");
    // A test wrote the first for itself, and the second is a module of another package.
    let made = folder.put("temporary/made.py", "");
    let same = folder.put("other/another/same.py", "");
    let finds = "\
import importlib, importlib.util, json, runpy, sys


class Finder:
    @staticmethod
    def find_spec(name, path=None, target=None):
        if name in found:
            return importlib.util.spec_from_file_location(name, found[name])


found = json.loads(sys.argv[1])
sys.meta_path.append(Finder)
importlib.import_module(\"pkg.one\")
importlib.import_module(\"made\")
importlib.import_module(\"another_same\")
runpy.run_module(\"tool\", run_name=\"__main__\", alter_sys=True)
";
    let found =
        json!({"pkg": whole, "pkg.one": one, "tool": tool, "made": made, "another_same": same});
    let out = Command::new("python3")
        .args(["-c", &format!("{TRACED}{finds}"), &found.to_string()])
        .env("PYTHONPATH", search_path(&dod.0))
        .env("TMPDIR", folder.0.join("temporary"))
        .output();
    printed(&out.unwrap());
    let expected = [
        ("src/pkg/__init__.py", whole),
        ("src/pkg/one.py", one),
        ("tool.py", tool),
    ];
    assert_eq!(
        noted(&dod),
        expected.map(|(name, path)| (name.to_string(), path)).into()
    );
}

/// RUN-3 of the PRD: dod gives the same result in what another dod started, as its own gate has it.
/// Each found the other's `sitecustomize` without end, and the one behind both never ran.
#[test]
fn one_dod_that_runs_in_another_hands_on_to_what_stands_behind_both() {
    let folder = Folder::new("nested");
    let told =
        json!({"places": [folder.0, folder.0], "tracked": [], "modules": {}, "coverage": []});
    let nested = ["inner", "outer"].map(|name| {
        let dod = Folder(folder.0.join(name));
        dod.put("told.json", &told.to_string());
        dod.link("python_start.py", "sitecustomize.py");
        dod
    });
    let next = folder.put("next/sitecustomize.py", "print(\"handed on\")\n");
    let [inner, outer] = &nested;
    let next = next.parent().unwrap();
    let mut path = search_path(&inner.0);
    for behind in [&outer.0, next] {
        path.push(":");
        path.push(behind);
    }
    let out = Command::new("python3")
        .args(["-c", "print(\"ran\")"])
        .env("PYTHONPATH", path)
        .output();
    assert_eq!(printed(&out.unwrap()), "handed on\nran\n");
}

const CONFTEST: &str = "\
collect_ignore = [\"test_ignored.py\"]


def pytest_collection_modifyitems(items):
    items[:] = [one for one in items if one.name != \"test_taken_out\"]
";
const TESTS: &str = "\
import pytest
from hypothesis import given, settings
from hypothesis import strategies as st


@given(st.integers())
@settings(max_examples=256)
def test_made(number):
    assert number == number


@pytest.mark.parametrize(\"seed\", range(1, 257))
def test_seeded(seed):
    assert seed


@pytest.mark.parametrize(\"seed\", range(1, 4))
def test_few(seed):
    assert seed


@pytest.mark.flaky
def test_taken_out():
    raise ValueError
";

/// pytest run in a folder of tests with dod's plug-in, as dod runs it.
fn plugged(folder: &Folder, dod: &Path, tests: &Path) -> Output {
    // Where dod notes the lines of this very test, its folder on the path has a plug-in too.
    let own = std::env::var_os("PYTHONPATH").unwrap_or_default();
    let own = std::env::split_paths(&own).filter(|path| !path.as_os_str().is_empty());
    let path = std::env::join_paths([dod.to_path_buf()].into_iter().chain(own)).unwrap();
    Command::new(beside("pytest"))
        .current_dir(tests)
        .args(["-m", "pytest", "-p", "dod_pytest", "-p", "no:cacheprovider"])
        .args(["-o", "junit_family=xunit1", "--junitxml=../report.xml"])
        .args(["--continue-on-collection-errors", "--rootdir=.", "-q"])
        .env("PYTHONPATH", path)
        .env("DOD_NOTES", folder.0.join("notes.json"))
        .env("DOD_SEED", "1")
        .env("DOD_CASES", "256")
        .output()
        .unwrap()
}

/// R1 and R13 of the PRD: no setting leaves a failing test out, and each test says on how many
/// inputs it ran.
#[test]
fn r13_the_plug_in_puts_tests_back_and_counts_their_inputs() {
    let folder = Folder::new("plug-in");
    let dod = Folder(folder.0.join("dod"));
    std::fs::create_dir(&dod.0).unwrap();
    dod.link("pytest_plugin.py", "dod_pytest.py");
    let tests = folder.put("tests/conftest.py", CONFTEST);
    folder.put("tests/test_one.py", TESTS);
    folder.put("tests/test_ignored.py", "def test_back():\n    pass\n");
    folder.put("tests/test_unread.py", "import nothing_of_this_name\n");
    folder.put("tests/kept/pyvenv.cfg", "");
    folder.put("tests/kept/test_of_an_environment.py", "raise ValueError\n");
    let out = plugged(&folder, &dod.0, tests.parent().unwrap());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let noted = folder.json("notes.json");
    assert_eq!(
        noted["restored"],
        json!(["test_ignored.py", "test_one.py::test_taken_out"])
    );
    assert_eq!(noted["failed"], json!(["test_one.py::test_taken_out"]));
    assert_eq!(noted["unread"][0][0], "test_unread.py");
    // The one that was made, 256 and 3 with seeds, the one put back and the one of the other file.
    assert_eq!(noted["found"].as_array().unwrap().len(), 1 + 256 + 3 + 2);
    let report = std::fs::read_to_string(folder.0.join("report.xml")).unwrap();
    let inputs = |test: &str| {
        let named = format!("name=\"dod-test\" value=\"{test}\"");
        let after = report.split(&named);
        let values = after.skip(1).map(|after| {
            let value = after.split("value=\"").nth(1).unwrap();
            value.split('"').next().unwrap().to_string()
        });
        values.collect::<Vec<_>>()
    };
    let seeds = |last| (1..=last).map(|seed| format!("seed={seed}"));
    assert_eq!(inputs("test_one.py::test_made"), ["256"]);
    assert_eq!(
        inputs("test_one.py::test_seeded"),
        seeds(256).collect::<Vec<_>>()
    );
    assert_eq!(
        inputs("test_one.py::test_few"),
        seeds(3).collect::<Vec<_>>()
    );
}

// DOD-108, the attack on Python: a test that the files write out and that never runs is named, and
// one that only runs or is turned off in another way is not.
#[test]
fn r13_the_plug_in_names_each_written_test_that_never_runs() {
    let folder = Folder::new("plug-in-never");
    let dod = Folder(folder.0.join("dod"));
    std::fs::create_dir(&dod.0).unwrap();
    dod.link("pytest_plugin.py", "dod_pytest.py");
    let tests = folder.put("tests/test_two.py", NEVER);
    let out = plugged(&folder, &dod.0, tests.parent().unwrap());
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        folder.json("notes.json")["passed_over"],
        json!([
            [
                "test_two.py::TestMade",
                "pytest collects no test of a class that has a constructor"
            ],
            [
                "test_two.py::TestLater::test_never_awaited",
                "an `async def` test of a plain `TestCase` never runs its body"
            ],
            ["test_two.py::test_gone", "pytest did not collect this test"],
        ])
    );
}

const NEVER: &str = "\
import unittest


def kept(test):
    return test


class TestMade:
    def __init__(self):
        pass

    def test_never(self):
        raise ValueError


class TestLater(unittest.TestCase):
    async def test_never_awaited(self):
        raise ValueError


class Held(unittest.TestCase):
    __test__ = False

    def test_quiet(self):
        pass


class TestBase:
    def test_shared(self):
        pass


class TestBuilt(TestBase):
    pass


del TestBase


def test_gone():
    pass


del test_gone


@kept
def test_decorated():
    pass


def test_off():
    pass


test_off.__test__ = False
";

/// R2 of the PRD, for DOD-108: a skip under another name, or a switch that turns tests off.
#[test]
fn r2_a_skip_by_another_name_is_found() {
    let text = "\
import pytest
from _pytest.outcomes import Skipped

mark: object = pytest.mark


@mark.skip(reason=\"slow\")
def test_alias():
    pass


def test_added(request):
    request.node.add_marker(\"xfail\")


def test_raised():
    raise Skipped(\"slow\")


class TestQuiet:
    __test__: bool = False
";
    assert_eq!(
        held(&read("other-names", text), "skips"),
        [
            "7 mark.skip(reason=\"slow\") lacks a condition",
            "13 request.node.add_marker(\"xfail\") lacks a reason",
            "17 Skipped(\"slow\") lacks a condition",
            "21 __test__: bool = False lacks a condition",
        ]
    );
}

/// R15 of the PRD, for DOD-108: code that runs and that mypy never reads is a silenced check. What
/// only binds a name, or compares without a call, holds nothing to check.
#[test]
fn r15_code_that_mypy_never_reads_is_found_at_its_line() {
    let text = "\
import sys
from typing import TYPE_CHECKING

if not TYPE_CHECKING:
    print(\"body\")
if TYPE_CHECKING or sys.argv:
    pass
else:
    print(\"else\")
one = not TYPE_CHECKING and print(\"right of and\")
two = TYPE_CHECKING or print(\"right of or\")
match sys.argv:
    case _ if not TYPE_CHECKING:
        print(\"case\")
if not TYPE_CHECKING:
    import os
    three = 3
    \"a text\"
four = not TYPE_CHECKING and sys.version_info >= (3, 11)
if TYPE_CHECKING and sys.argv:
    print(\"read\")
assert not TYPE_CHECKING
print(\"after\")
";
    let mut found = held(&read("unread", text), "silenced");
    found.sort_by_key(|one| one.split(' ').next().unwrap().parse::<u32>().unwrap());
    let unread = |at| format!("{at} code beside TYPE_CHECKING that mypy never reads lacks nothing");
    assert_eq!(found, [5, 9, 10, 11, 14, 23].map(unread));
}

/// R15 of the PRD, for DOD-108: a stub beside its code that leaves a type open ends the check of
/// every file that imports it.
#[test]
fn r15_a_stub_beside_its_code_that_leaves_a_type_open_is_found() {
    let typed = "def one(x: int) -> int: ...\n";
    let any = "from typing import Any\n\ndef one(x: Any) -> int: ...\n";
    let getattr = "def __getattr__(name: str) -> int: ...\n";
    let method = "class One:\n    def get(self, name) -> int: ...\n";
    for (name, stub, at) in [
        ("typed", typed, None),
        ("any", any, Some(3)),
        ("getattr", getattr, Some(1)),
        ("method", method, Some(2)),
    ] {
        let folder = Folder::new(name);
        folder.put("read.py", "ONE = 1\n");
        let said = asked("python_source.py", &folder.put("read.pyi", stub));
        let found = |at| format!("{at} a stub that stands for the code beside it lacks nothing");
        let expected: Vec<_> = at.into_iter().map(found).collect();
        assert_eq!(held(&said, "silenced"), expected, "{name}");
    }
}
