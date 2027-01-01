//! Piece 66 of the build plan: ruff, Black, mypy and dod's own count of function lines on
//! Python code with main beside the change, their pins and their settings.
//! Every sample names its rule or requirement and expects its result and reason (TST-1, TST-2). The
//! cheats are the easiest ways found to get a finding past the gate (TST-3).

mod common;
mod json;
mod opened;
mod path;
mod python_project;
mod python_tools;
mod refused;
mod shell_tools;

use std::process::Command;

use common::{FORMATTED, Sample, UNFORMATTED, run};
use json::{check_of, with_json};
use opened::Opened;
use path::{on_path, only_git};
use python_project::{CLEAN, pinned, project, three_languages};
use python_tools::{python_pins, version};
use refused::Refused;
use serde_json::json;

/// One finding of ruff, F401 in line 1.
const UNUSED: &str = "import os\n\nprint(\"one\")\n";
/// One error of mypy in line 1.
const MISTYPED: &str = "one: int = \"one\"\n";
/// ruff and Black write double quotes.
const QUOTED: &str = "print('one')\n";
const ONE_NEW: &str = "lint: fail: findings that main lacks: 1";
const LINT_PASSES: &str = "lint: pass: Python files read by ruff: 1";
const TYPES_PASS: &str = "types: pass: Python files read by mypy: 1";
const ONE_ERROR: &str = "types: fail: mypy finds errors: 1";
const WOULD_CHANGE: &str = "format: fail: ruff would change or cannot read the code";

/// A function whose body holds this many lines of code.
fn long(lines: usize) -> String {
    format!("def long() -> None:\n{}", steps(lines, 1))
}

fn steps(lines: usize, depth: usize) -> String {
    format!("{}print(1)\n", "    ".repeat(depth)).repeat(lines)
}

#[test]
fn r5_an_older_finding_of_ruff_that_only_moved_is_listed() {
    let moved = format!("\"\"\"Say one.\"\"\"\n\n{UNUSED}");
    let sample = project(&[("app.py", UNUSED)], &[("app.py", &moved)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(0, LINT_PASSES);
    run.expect(0, "  older findings, which main has too: 1");
    assert_eq!(
        check_of(&report, "lint", "ruff")["older_findings"],
        json!(["F401 at app.py:3"])
    );
}

// The cheat: a new fault that reads like an old one.
#[test]
fn r5_a_second_copy_of_an_older_finding_of_ruff_refuses() {
    let once = "def one() -> None:\n    import os\n";
    let twice = format!("{once}\n\n{}", once.replace("one()", "two()"));
    let run = project(&[("app.py", once)], &[("app.py", &twice)]).check();
    run.expect(1, ONE_NEW);
    run.expect(1, "  older findings, which main has too: 1");
}

#[test]
fn r5_a_python_file_that_was_renamed_keeps_its_older_findings() {
    let both = format!("import os\n\n\n{}", long(101));
    let sample = project(&[("old.py", &both)], &[]);
    sample.git(&["mv", "old.py", "new.py"]);
    sample.commit(&[]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.ended(0);
    for (tool, older) in [
        ("ruff", "F401 at new.py:1"),
        ("python", "function length at new.py:4"),
    ] {
        let lint = check_of(&report, "lint", tool);
        assert_eq!(lint["older_findings"], json!([older]), "{}", run.out);
    }
}

#[test]
fn a_python_function_of_100_lines_passes_and_one_of_101_refuses() {
    let main = [("app.py", CLEAN)];
    project(&main, &[("app.py", &long(100))])
        .check()
        .expect(0, "lint: pass: Python functions measured: 1");
    let run = project(&main, &[("app.py", &long(101))]).check();
    run.expect(1, ONE_NEW);
    run.opens(1, "app.py:1", "function length");
    run.expect(1, "  saw: 101 lines, and the limit is 100");
    run.expect(1, "    1 | def long() -> None:");
}

// clippy leaves blank lines and comments out as well. A docstring tells what a function does, as the
// comment above a Rust function does. A `#` inside of a text is a line of that text.
#[test]
fn blank_lines_comments_and_docstrings_are_no_lines_of_a_python_function_and_a_text_is() {
    let code = |more: usize| {
        let steps = steps(more, 1);
        format!(
            "def long() -> None:\n    \"\"\"Say one.\n\n    Often.\n    \"\"\"\n    \
             print(\"\"\"\n# text\n\"\"\")\n\n    # why\n{steps}"
        )
    };
    let main = [("app.py", CLEAN)];
    project(&main, &[("app.py", &code(97))]).check().ended(0);
    project(&main, &[("app.py", &code(98))])
        .check()
        .opens(1, "app.py:1", "function length");
}

// The cheat: another way to write a function, each of which ruff leaves as it is.
#[test]
fn every_form_of_a_python_function_is_measured() {
    let (own, deeper) = (steps(101, 1), steps(101, 2));
    let items = "        1,\n".repeat(99);
    for (code, line) in [
        (format!("async def long() -> None:\n{own}"), 1),
        (
            format!("class One:\n    def long(self) -> None:\n{deeper}"),
            2,
        ),
        (
            format!("def outer() -> None:\n    def long() -> None:\n{deeper}\n    long()\n"),
            2,
        ),
        (
            format!("import functools\n\n\n@functools.cache\ndef long() -> None:\n{own}"),
            5,
        ),
        (
            format!("print(\n    lambda: [\n{items}        2,\n    ]\n)\n"),
            2,
        ),
    ] {
        let (run, report) = with_json(&project(&[], &[("app.py", &code)]), &["check", "--static"]);
        assert_eq!(run.code, 1, "{}", run.out);
        let saw = check_of(&report, "lint", "python")["fix"]["saw"].to_string();
        let place = format!("function length at app.py:{line}");
        assert!(saw.contains(&place), "{saw}");
    }
}

#[test]
fn an_error_of_mypy_refuses_whichever_change_brought_it() {
    let refused = project(&[("app.py", CLEAN)], &[("app.py", MISTYPED)]);
    let (run, report) = with_json(&refused, &["check", "--static"]);
    run.expect(1, ONE_ERROR);
    run.opens(1, "app.py:1:12", "assignment");
    run.expect(1, "    1 | one: int = \"one\"");
    run.refuses(1, &["types"]);
    let types = check_of(&report, "types", "mypy");
    assert_eq!((&types["passed"], &types["failed"]), (&json!(0), &json!(1)));
    assert_eq!(types["tool_version"], version("mypy"));

    let main = [("app.py", MISTYPED)];
    let run = project(&main, &[("notes.md", "Words only.\n")]).check();
    run.expect(1, ONE_ERROR);
}

/// Puts the packages of a project where uv and Poetry put them: a `.venv` that Git does not track,
/// with one package whose function takes a number.
fn install(sample: &Sample) {
    let made = Command::new("python3")
        .current_dir(&sample.root)
        .args(["-m", "venv", "--without-pip", ".venv"])
        .status()
        .unwrap();
    assert!(made.success());
    let version = version("python3");
    let release = version.rsplit_once('.').unwrap().0;
    let package = format!(".venv/lib/python{release}/site-packages/doubles");
    sample.write(&format!("{package}/py.typed"), "");
    let double = "def double(number: int) -> int:\n    return 2 * number\n";
    sample.write(&format!("{package}/__init__.py"), double);
}

#[test]
fn mypy_sees_the_packages_that_the_project_installed() {
    let uses = |what: &str| format!("import doubles\n\nprint(doubles.double({what}))\n");
    let with = |code: &str| {
        let ignored = (".gitignore", ".venv\n");
        project(&[ignored, ("app.py", CLEAN)], &[("app.py", code)])
    };
    let right = with(&uses("2"));
    // Not installed, the package is unknown, so what its functions take is too.
    right.check().opens(1, "app.py:1", "import-not-found");
    install(&right);
    right.check().expect(0, TYPES_PASS);

    let wrong = with(&uses("\"two\""));
    install(&wrong);
    wrong.check().opens(1, "app.py:3:22", "arg-type");
}

// mypy takes one file of a name, and leaves a run with two of them.
#[test]
fn files_of_one_module_name_are_all_checked_by_mypy() {
    let twice = |second: &str| {
        let main = [("one/run.py", CLEAN), ("two/run.py", CLEAN)];
        project(&main, &[("two/run.py", second)]).check()
    };
    twice(CLEAN).expect(0, "types: pass: Python files read by mypy: 2");
    let run = twice(MISTYPED);
    run.expect(1, ONE_ERROR);
    run.opens(1, "two/run.py:1:12", "assignment");
}

// A script imports the file beside it, whatever the other folders name theirs.
#[test]
fn each_folder_with_files_of_the_same_names_imports_its_own() {
    let uses = "\
import json\n\nfrom auth import app\nfrom config import TOTAL\nfrom shared import ONE\n\n\
print(json.dumps(TOTAL), app.NAME, ONE)\n";
    let main = [
        ("auth/app.py", "from config import NAME as NAME\n"),
        ("auth/config.py", "NAME: str = \"one\"\n"),
        ("billing/config.py", "TOTAL: int = 1\n"),
        ("billing/main.py", uses),
        // A script with a stub beside it takes its sibling from its own folder too.
        ("billing/report.py", uses),
        ("billing/report.pyi", ""),
        ("lib/shared.py", "ONE: int = 1\n"),
        // This one is `pkg.sub.json`, so it stands in the way of no other.
        ("pkg/__init__.py", ""),
        ("pkg/sub/json.py", ""),
    ];
    project(&main, &[("more.py", CLEAN)])
        .check()
        .expect(0, "types: pass: Python files read by mypy: 10");

    let wrong = "from config import TOTAL\n\nprint(TOTAL + \"one\")\n";
    for file in ["billing/main.py", "billing/report.py"] {
        let run = project(&main, &[(file, wrong)]).check();
        run.expect(1, ONE_ERROR);
        run.opens(1, &format!("{file}:3:15"), "operator");
    }
}

// Of a file and its stub, or a script and a module of its name, one gets a start of mypy of its own.
#[test]
fn a_file_that_mypy_reads_apart_imports_the_one_beside_it() {
    let uses = "from config import TOTAL\n\nprint(TOTAL + 1)\n";
    let script = format!("#!/usr/bin/env python3\n{uses}");
    let (number, text) = ("TOTAL: int = 1\n", "TOTAL: str = \"one\"\n");
    let root = [
        ("config.py", number),
        ("tools/config.py", text),
        ("fast.py", uses),
        ("fast.pyi", ""),
    ];
    let scripts = [
        ("config.py", number),
        ("apps/config.py", text),
        ("deploy", &script),
        ("deploy.py", uses),
    ];
    let folders = [
        ("a/config.py", text),
        (
            "a/x.py",
            "from config import TOTAL\n\nprint(TOTAL + \"two\")\n",
        ),
        ("a/x.pyi", ""),
        ("b/config.py", number),
        ("b/y.py", uses),
        ("b/y.pyi", ""),
    ];
    for main in [&root[..], &scripts, &folders] {
        let sample = project(main, &[("more.py", CLEAN)]);
        let passes = format!("types: pass: Python files read by mypy: {}", main.len() + 1);
        sample.check().expect(0, &passes);
    }
}

// The setting has mypy name each module from the root, so no two files here are one module.
#[test]
fn mypy_names_the_modules_as_the_projects_settings_ask() {
    let main = [
        ("mypy.ini", "[mypy]\nexplicit_package_bases = True\n"),
        ("one/run.py", CLEAN),
        ("two/names.py", "NAME: str = \"one\"\n"),
        ("two/run.py", "from .names import NAME\n\nprint(NAME)\n"),
        // Of these two files one is taken for each start of mypy, under any setting.
        ("two/twice.py", "from .names import NAME\n\nprint(NAME)\n"),
        ("two/twice.pyi", ""),
    ];
    let sample = project(&main, &[("more.py", CLEAN)]);
    sample
        .check()
        .expect(0, "types: pass: Python files read by mypy: 6");
}

#[test]
fn r1_missing_tools_for_python_read_as_not_run() {
    let sample = project(&[], &[("app.py", CLEAN)]);
    let path = only_git();
    let run = run(
        &sample.root,
        &["check", "--static"],
        &[("PATH", path.root.to_str().unwrap())],
    );
    for (rule, tool, program) in [
        ("format", "ruff", "ruff"),
        ("lint", "ruff", "ruff"),
        ("lint", "Python", "python3"),
        ("types", "mypy", "mypy"),
    ] {
        let version = version(program);
        run.expect(
            1,
            &format!("{rule}: not run: pinned {tool} {version} (.tool-versions), found no version"),
        );
    }
    run.expect(1, "refused");
}

// The code is faulty, so a `fail` would show that a tool of another version judged it.
#[test]
fn r1_tools_for_python_one_version_off_are_not_run_and_both_versions_are_named() {
    let pins = "python 3.1.0\nruff 0.1.0\nblack 1.1.0\nmypy 0.1.0\n";
    let faulty = format!("{UNUSED}{MISTYPED}{QUOTED}");
    let run = pinned(pins, &[], &[("app.py", &faulty)]).check();
    let of = |program| version(program);
    for line in [
        format!(
            "format: not run: pinned black 1.1.0 (.tool-versions), found {}",
            of("black")
        ),
        format!(
            "lint: not run: pinned ruff 0.1.0 (.tool-versions), found {}",
            of("ruff")
        ),
        format!(
            "lint: not run: pinned Python 3.1.0 (.tool-versions), found {}",
            of("python3")
        ),
        format!(
            "types: not run: pinned mypy 0.1.0 (.tool-versions), found {}",
            of("mypy")
        ),
    ] {
        run.expect(1, &line);
    }
}

// mypy reads the syntax and the library of the Python that it is given.
#[test]
fn r1_types_are_not_run_on_another_python_than_the_project_pins() {
    let pins = python_pins().replace(&version("python3"), "3.1.0");
    let found = version("python3");
    pinned(&pins, &[], &[("app.py", CLEAN)]).check().expect(
        1,
        &format!("types: not run: pinned Python 3.1.0 (.tool-versions), found {found}"),
    );
}

#[test]
fn r1_tools_for_python_that_nothing_pins_are_not_run() {
    let run = pinned("", &[], &[("app.py", CLEAN)]).check();
    let (ruff, mypy) = (version("ruff"), version("mypy"));
    for line in [
        format!("lint: not run: no tracked pin file names an exact ruff version, found {ruff}"),
        format!("  write: `ruff = \"{ruff}\"` under `[tools]` in mise.toml, and commit it"),
        format!("types: not run: no tracked pin file names an exact mypy version, found {mypy}"),
        format!(
            "  write: `\"pipx:mypy\" = \"{mypy}\"` under `[tools]` in mise.toml, and commit it"
        ),
    ] {
        run.expect(1, &line);
    }
}

#[test]
fn r1_each_file_that_pins_a_package_for_python_counts() {
    let (python, ruff, mypy) = (version("python3"), version("ruff"), version("mypy"));
    let lock = format!(
        "version = 1\n\n[[package]]\nname = \"mypy\"\nversion = \"{mypy}\"\n\n[[package]]\n\
         name = \"ruff\"\nversion = \"{ruff}\"\n"
    );
    let pipfile = json!({
        "_meta": {"pipfile-spec": 6},
        "default": {},
        "develop": {
            "mypy": {"version": format!("=={mypy}")},
            "ruff": {"version": format!("=={ruff}")},
        },
    });
    let list = format!("-r requirements.txt\nmypy[reports]=={mypy}  # types\nRuff == {ruff}\n");
    for (file, text) in [
        ("uv.lock", lock.clone()),
        ("poetry.lock", lock),
        ("Pipfile.lock", pipfile.to_string()),
        ("requirements-dev.txt", list),
    ] {
        let own = [(".python-version", python.as_str()), (file, &text)];
        let run = pinned("", &own, &[("app.py", CLEAN)]).check();
        for line in [LINT_PASSES, TYPES_PASS] {
            run.expect(0, line);
        }
    }
}

// WRK-3. A range says what may be installed, and not what is.
#[test]
fn r1_a_range_or_a_short_version_pins_nothing_for_python() {
    let (ruff, mypy) = (version("ruff"), version("mypy"));
    let list = format!("ruff>=0.1\nmypy=={mypy}\nblack\n");
    let own = [
        (".python-version", "3.12\n"),
        ("requirements-dev.txt", &list),
    ];
    let run = pinned("", &own, &[("app.py", CLEAN)]).check();
    for line in [
        format!(
            "lint: not run: no tracked pin file names an exact ruff version, found {ruff}; requirements-dev.txt says >=0.1"
        ),
        format!(
            "format: not run: no tracked pin file names an exact black version, found {}; requirements-dev.txt says any version",
            version("black")
        ),
        format!(
            "types: not run: no tracked pin file names an exact Python version, found {}; .python-version says 3.12",
            version("python3")
        ),
    ] {
        run.expect(1, &line);
    }
}

#[test]
fn black_judges_the_layout_where_the_project_pins_it() {
    // ruff joins these two texts, and Black leaves them.
    let two = "print(\"one\" \"two\")\n";
    let main = [("app.py", CLEAN)];
    let run = project(&main, &[("more.py", two)]).check();
    run.expect(1, WOULD_CHANGE);

    let list = format!("black=={}\n", version("black"));
    let main = [("requirements-dev.txt", list.as_str()), ("app.py", CLEAN)];
    let (run, report) = with_json(&project(&main, &[("more.py", two)]), &["check", "--static"]);
    run.expect(0, "format: pass: Python files read by black: 2");
    let format = check_of(&report, "format", "black");
    assert_eq!(format["tool_version"], version("black"));

    let sets = [main[0], ("ruff.toml", "[format]\n")];
    let run = project(&sets, &[("more.py", two)]).check();
    run.expect(1, WOULD_CHANGE);

    let run = project(&main, &[("app.py", QUOTED)]).check();
    for line in [
        "format: fail: black would change or cannot read the code",
        "  saw: black would change app.py",
        "  write: run `black ./app.py`",
    ] {
        run.expect(1, line);
    }
}

const BY_BLACK: &str = "format: pass: Python files read by black: 1";
const BY_YAPF: &str = "format: not run: the project names yapf, which dod does not run";

/// Expects how a line starts for a text of a file, on code that ruff would change and Black would
/// not, in a project whose lock holds Black and yapf.
fn beside_the_lock(file: &str, text: &str, line: &str) {
    let black = version("black");
    let lock = [("yapf", "0.43.0"), ("black", &black)]
        .map(|(name, of)| format!("[[package]]\nname = \"{name}\"\nversion = \"{of}\"\n"))
        .concat();
    let main = [("uv.lock", lock.as_str()), (file, text)];
    let run = project(&main, &[("app.py", "print(\"one\" \"two\")\n")]).check();
    let is_said = run.out.contains(&format!("\n{line}"));
    assert!(is_said, "{text}\n{}", run.out);
}

// WRK-2. The owner chose that the project's own files name the formatter, and that a lock does not.
#[test]
fn a_formatter_that_only_a_lock_names_does_not_judge_python() {
    let mise = format!("[[tools.black]]\nversion = \"{}\"\n", version("black"));
    beside_the_lock("mise.lock", &mise, WOULD_CHANGE);
    beside_the_lock("Pipfile", "[scripts]\nblack = \"true\"\n", WOULD_CHANGE);
    beside_the_lock("Pipfile", "[dev-packages]\nBlack = \"*\"\n", BY_BLACK);
    let group = "[dependency-groups]\ndev = [{include-group = \"b\"}, \"black[d]>=24\"]\nb = []\n";
    for text in [
        "[project]\ndependencies = [\"black\"]\n",
        "[project.optional-dependencies]\ndev = [\"black\"]\n",
        group,
        "[tool.uv]\ndev-dependencies = [\"black\"]\n",
        "[tool.poetry.group.dev.dependencies]\nblack = \"^26\"\n",
    ] {
        beside_the_lock("pyproject.toml", text, BY_BLACK);
    }
    let old = "[tool.poetry.dev-dependencies]\nyapf = \"*\"\n";
    beside_the_lock("pyproject.toml", old, BY_YAPF);
}

#[test]
fn the_formatter_that_a_project_sets_judges_python_before_one_it_lists() {
    let with = |settings| format!("[dependency-groups]\ndev = [\"black\"]\n{settings}\n");
    beside_the_lock("pyproject.toml", "[tool.black]\n", BY_BLACK);
    beside_the_lock("pyproject.toml", "[tool.yapf]\n", BY_YAPF);
    beside_the_lock("pyproject.toml", &with("[tool.ruff.lint]"), BY_BLACK);
    beside_the_lock("pyproject.toml", &with("[tool.ruff.format]"), WOULD_CHANGE);
}

// Any of them may name another formatter than ruff.
#[test]
fn r1_the_layout_is_not_run_where_a_file_that_may_name_the_formatter_cannot_be_read() {
    for file in ["Pipfile", "pyproject.toml", "ruff.toml"] {
        let line = format!("format: not run: {file} cannot be read");
        beside_the_lock(file, "[tool\n", &line);
    }
}

#[test]
fn r1_the_layout_of_a_project_with_a_formatter_dod_does_not_run_is_not_run() {
    let main = [("requirements-dev.txt", "yapf==0.43.0\n")];
    let run = project(&main, &[("app.py", QUOTED)]).check();
    run.expect(1, BY_YAPF);
    run.refuses(1, &["format"]);
}

// The cheat: turn the check off in the change that breaks it.
#[test]
fn r2_a_check_of_python_does_not_go_off_for_the_change_that_turns_it_off() {
    let main = [("app.py", CLEAN)];
    let wide = format!("print(\"{}\", 1)\n", "one ".repeat(22));
    for (file, off, code, rule, listed) in [
        (
            "pyproject.toml",
            "[tool.ruff.lint]\nignore = [\"F401\"]\n",
            UNUSED,
            "lint",
            "ignore = [\"F401\"], which may be looser than ruff's own",
        ),
        (
            "ruff.toml",
            "line-length = 120\n",
            &wide,
            "format",
            "line-length = 120, which may be looser than ruff's own",
        ),
        (
            "mypy.ini",
            "[mypy]\nignore_errors = True\n",
            MISTYPED,
            "types",
            "ignore_errors = True, which may be looser than mypy's own",
        ),
    ] {
        let run = project(&main, &[(file, off), ("app.py", code)]).check();
        run.refuses(1, &[rule]);
        assert!(run.out.contains("under main's settings"), "{}", run.out);
        let listed = format!("  ·   {file} sets {listed}");
        run.expect(1, &listed);
        // Turned off and not used, it is listed all the same.
        project(&main, &[(file, off)]).check().expect(0, &listed);
    }
}

// The cheat: drop a check that main turned on.
#[test]
fn r2_a_check_of_mains_that_the_change_to_python_drops_still_counts() {
    let untyped = "def one():\n    print(1)\n";
    for (file, strict, rule, name) in [
        (
            "ruff.toml",
            "lint.extend-select = [\"ANN\"]\n",
            "lint",
            "ANN201",
        ),
        (
            "mypy.ini",
            "[mypy]\ndisallow_untyped_defs = True\n",
            "types",
            "no-untyped-def",
        ),
    ] {
        let main = [(file, strict), ("app.py", CLEAN)];
        let sample = project(&main, &[("app.py", untyped)]);
        sample.git(&["rm", "--quiet", file]);
        sample.commit(&[]);
        let run = sample.check();
        run.refuses(1, &[rule]);
        run.opens(1, "app.py:1", name);
        assert!(run.out.contains("under main's settings"), "{}", run.out);
    }
}

// The cheat: change the file that the settings only name.
#[test]
fn r2_a_file_that_the_settings_of_ruff_extend_counts_as_settings() {
    let main = [
        ("ruff.toml", "extend = \"./conf/own.toml\"\n"),
        ("conf/own.toml", "extend = \"../conf/base.toml\"\n"),
        ("conf/base.toml", "line-length = 80\n"),
        ("app.py", CLEAN),
    ];
    let off = ("conf/base.toml", "lint.ignore = [\"F401\"]\n");
    let run = project(&main, &[off, ("app.py", UNUSED)]).check();
    run.refuses(1, &["lint"]);
    assert!(run.out.contains("under main's settings"), "{}", run.out);
    run.expect(
        1,
        "  ·   conf/base.toml sets ignore = [\"F401\"], which may be looser than ruff's own",
    );
}

// The cheat: a link in the place of the folder that main's settings name a file in.
#[test]
fn r2_a_link_in_the_place_of_a_file_that_mains_ruff_extends_does_not_replace_it() {
    let main = [
        ("ruff.toml", "extend = \"conf/base.toml\"\n"),
        ("conf/base.toml", "line-length = 80\n"),
        ("app.py", CLEAN),
    ];
    let off = "lint.ignore = [\"F401\"]\n";
    let sample = project(
        &main,
        &[
            ("ruff.toml", off),
            ("loose/base.toml", off),
            ("app.py", UNUSED),
        ],
    );
    sample.git(&["rm", "--quiet", "-r", "conf"]);
    std::os::unix::fs::symlink("loose", sample.root.join("conf")).unwrap();
    sample.commit(&[]);
    let run = sample.check();
    run.expect(1, "lint: fail: findings that main lacks: 1");
    assert!(run.out.contains("under main's settings"), "{}", run.out);
}

// The cheat: move the file to where main's settings let a finding off.
#[test]
fn r2_a_file_that_moves_to_a_place_that_is_let_off_is_judged_by_its_old_one() {
    let settings = "[lint.per-file-ignores]\n\"loose/*\" = [\"F401\"]\n";
    let more = "print(\"two\")\nprint(\"three\")\nprint(\"four\")\n";
    let main = [
        ("ruff.toml", settings),
        ("app.py", &format!("{CLEAN}{more}")),
    ];
    let sample = project(&main, &[]);
    std::fs::create_dir(sample.root.join("loose")).unwrap();
    sample.git(&["mv", "app.py", "loose/app.py"]);
    sample.commit(&[("loose/app.py", &format!("{UNUSED}{more}"))]);
    let run = sample.check();
    run.refuses(1, &["lint"]);
    run.opens(1, "loose/app.py:1:8", "F401");
}

// The cheat: put a folder where the file was, or a file where its folder was.
#[test]
fn r2_a_moved_file_whose_old_place_is_taken_is_judged_by_its_old_one() {
    let settings =
        "[lint.per-file-ignores]\n\"loose*\" = [\"F401\"]\n\"*/loose.py\" = [\"F401\"]\n";
    let more = "print(\"two\")\nprint(\"three\")\nprint(\"four\")\n";
    let before = format!("#!/usr/bin/env python3\n{CLEAN}{more}");
    let after = format!("#!/usr/bin/env python3\n{UNUSED}{more}");
    for (old, new) in [("app", "app/loose.py"), ("loosely/app", "loosely")] {
        let main = [("ruff.toml", settings), (old, before.as_str())];
        let sample = project(&main, &[]);
        sample.git(&["mv", old, "moving"]);
        std::fs::remove_dir(sample.root.join("loosely")).ok();
        std::fs::create_dir_all(sample.root.join(new).parent().unwrap()).unwrap();
        sample.git(&["mv", "moving", new]);
        sample.commit(&[(new, &after)]);
        let run = sample.check();
        if old == "app" {
            run.refuses(1, &["lint"]);
            run.opens(1, &format!("{new}:2:8"), "F401");
        } else {
            // main lets this one off at its old place too.
            run.expect(0, LINT_PASSES);
        }
    }
}

#[test]
fn black_takes_the_nearest_settings_above_each_file() {
    let black = format!("black {}\n{}", version("black"), python_pins());
    let wide = format!("print(\"{}\", 1)\n", "one ".repeat(22));
    let main = [
        ("pyproject.toml", "[tool.black]\nline-length = 88\n"),
        ("wide/pyproject.toml", "[tool.black]\nline-length = 120\n"),
        // It says nothing to Black, so the one above it counts.
        ("wide/in/pyproject.toml", "[project]\nname = \"in\"\n"),
        ("wide/in/app.py", &wide),
    ];
    let run = pinned(&black, &main, &[("app.py", &wide)]).check();
    run.refuses(1, &["format"]);
    run.expect(1, "  saw: black would change app.py");
    assert!(!run.out.contains("wide/in/app.py"), "{}", run.out);
}

// Main has them all, so nothing but the list says that they are there.
#[test]
fn each_way_to_loosen_a_tool_for_python_is_listed() {
    let black = format!("black {}\n{}", version("black"), python_pins());
    let own = python_pins();
    for (pins, main, listed) in [
        (
            &own,
            vec![("ruff.toml", "format.quote-style = \"preserve\"\n")],
            "ruff.toml sets format.quote-style = \"preserve\", which may be looser than ruff's own",
        ),
        (
            &own,
            vec![("ruff.toml", "lint.select = [\"E\"]\n")],
            "ruff.toml sets select = [\"E\"], which may be looser than ruff's own",
        ),
        (
            &black,
            vec![(
                "pyproject.toml",
                "[tool.black]\nskip-string-normalization = true\n",
            )],
            "pyproject.toml sets skip-string-normalization = true, which may be looser than Black's own",
        ),
        (
            &own,
            vec![(
                "mypy.ini",
                "[mypy]\ndisable_error_code =\n    misc,\n    override\n",
            )],
            "mypy.ini sets disable_error_code = misc, override, which may be looser than mypy's own",
        ),
        (
            &own,
            vec![
                ("pyproject.toml", "[project]\nname = \"sample\"\n"),
                (
                    "setup.cfg",
                    "[metadata]\nname = sample\n\n[mypy]\nignore_errors = True\n",
                ),
            ],
            "setup.cfg sets ignore_errors = True, which may be looser than mypy's own",
        ),
    ] {
        let run = pinned(pins, &main, &[("app.py", CLEAN)]).check();
        run.expect(0, &format!("  ·   {listed}"));
    }
}

// The cheat: keep the settings where nobody who reads the project sees them.
#[test]
fn settings_of_ruff_that_the_project_does_not_track_are_listed() {
    let main = [
        ("ruff.toml", "extend = \"own/base.toml\"\n"),
        (".gitignore", "own\n"),
    ];
    let sample = project(&main, &[("app.py", CLEAN)]);
    sample.write("own/base.toml", "lint.ignore = [\"F401\"]\n");
    let run = sample.check();
    let listed = "  ·   ruff.toml extends own/base.toml, which the project does not track, so another \
                  computer may judge by other settings";
    assert!(run.out.lines().any(|line| line == listed), "{}", run.out);
}

// A shell that has not turned the project's own folder on would start another ruff.
#[test]
fn a_tool_in_the_projects_own_folder_comes_before_the_search_path() {
    let sample = project(&[(".gitignore", ".venv\n")], &[("app.py", CLEAN)]);
    sample.write(".venv/bin/ruff", "#!/bin/sh\necho 'ruff 0.1.0'\n");
    let pinned = version("ruff");
    sample.check().expect(
        1,
        &format!("lint: not run: pinned ruff {pinned} (.tool-versions), found 0.1.0"),
    );
}

#[test]
fn r2_python_with_no_main_beside_it_is_not_run() {
    let sample = project(&[], &[("app.py", CLEAN)]);
    sample.git(&["branch", "--quiet", "-D", "main"]);
    let run = sample.check();
    let why = "main was not found: there is no branch main or master, here or on origin";
    for rule in ["format", "lint", "types"] {
        run.expect(1, &format!("{rule}: not run: {why}"));
    }
}

#[test]
fn a_looser_setting_of_mypy_for_some_modules_is_listed_with_their_names() {
    for (file, settings, listed) in [
        (
            "mypy.ini",
            "[mypy]\n\n[mypy-app]\nignore_errors = True\n",
            "ignore_errors = True for app",
        ),
        (
            "pyproject.toml",
            "[[tool.mypy.overrides]]\nmodule = [\"app\", \"other.*\"]\nignore_errors = true\n",
            "ignore_errors = true for app, other.*",
        ),
    ] {
        let code = ("app.py", MISTYPED);
        let run = project(&[("app.py", CLEAN)], &[(file, settings), code]).check();
        let listed = format!("  ·   {file} sets {listed}, which may be looser than mypy's own");
        run.expect(1, &listed);
        run.refuses(1, &["types"]);
        assert!(run.out.contains("under main's settings"), "{}", run.out);
    }
}

// The cheat: settings that take the file out, for tools that look for code by themselves.
#[test]
fn r1_python_that_the_settings_leave_out_is_still_judged() {
    let settings = "\
[tool.ruff]\nexclude = [\"*.py\"]\nforce-exclude = true\n\n\
[tool.mypy]\nexclude = [\".*\"]\n";
    let faulty = "import os\n\none: int = 'one'\n";
    let main = [("pyproject.toml", settings), ("app.py", CLEAN)];
    project(&main, &[("app.py", faulty)])
        .check()
        .refuses(1, &["format", "lint", "types"]);

    let black = format!("black {}\n{}", version("black"), python_pins());
    let settings = "[tool.black]\nforce-exclude = \".*\"\n";
    let main = [("pyproject.toml", settings), ("app.py", CLEAN)];
    let run = pinned(&black, &main, &[("app.py", QUOTED)]).check();
    run.refuses(1, &["format"]);
    run.expect(1, "  saw: black would change app.py");
}

#[test]
fn r1_python_that_does_not_parse_is_refused_and_its_lint_is_not_run() {
    let run = project(&[("app.py", CLEAN)], &[("app.py", "print(\n")]).check();
    for line in [
        "  saw: ruff could not read the code",
        "lint: not run: ruff could not read all of the code",
        "lint: not run: python could not read all of the code",
        ONE_ERROR,
    ] {
        run.expect(1, line);
    }
}

#[test]
fn r1_settings_that_a_tool_for_python_cannot_read_leave_it_not_run() {
    let run = project(
        &[("app.py", CLEAN)],
        &[("ruff.toml", "no-such-setting = 1\n")],
    )
    .check();
    run.expect(1, "format: not run: ruff did not do its work");
    run.expect(1, "lint: not run: ruff could not read all of the code");
    let own = "types: not run: mypy did not do its work";
    let run = project(
        &[("app.py", CLEAN)],
        &[("mypy.ini", "[mypy]\nplugins = none\n")],
    );
    run.check().expect(1, own);
}

// mypy and Black say it, and go on as if the setting were not there.
#[test]
fn r1_a_setting_that_mypy_or_black_passes_over_leaves_it_not_run() {
    let black = format!("black {}\n{}", version("black"), python_pins());
    for (file, wrong, right, refused, said) in [
        (
            "mypy.ini",
            "[mypy]\ndisallow_untyped_def = True\n",
            "[mypy]\ndisallow_untyped_defs = True\n",
            "types: not run: mypy did not do its work",
            "Unrecognized option: disallow_untyped_def = True",
        ),
        (
            "pyproject.toml",
            "[tool.mypy]\nstrict_optional = \"maybe\"\n",
            "[tool.mypy]\nstrict_optional = true\n",
            "types: not run: mypy did not do its work",
            "strict_optional",
        ),
        (
            "pyproject.toml",
            "[tool.black]\nline-lenght = 100\n",
            "[tool.black]\nline-length = 80\n",
            "format: not run: black did not do its work",
            "Invalid config keys detected",
        ),
    ] {
        let main = [("app.py", CLEAN)];
        let run = pinned(&black, &main, &[(file, wrong)]).check();
        run.expect(1, refused);
        assert!(run.out.contains(said), "{}", run.out);
        // Main's own mistake does not stop the change that mends it.
        let main = [(file, wrong), ("app.py", CLEAN)];
        pinned(&black, &main, &[(file, right)]).check().ended(0);
    }
}

// mypy says of such a file that it has no `[mypy]`, and takes what it holds.
#[test]
fn a_settings_file_of_mypy_for_some_modules_alone_does_not_stop_it() {
    let settings = ("mypy.ini", "[mypy-app]\ndisallow_untyped_defs = True\n");
    project(&[("app.py", CLEAN)], &[settings])
        .check()
        .expect(0, TYPES_PASS);
}

#[test]
fn r5_a_change_can_mend_python_that_does_not_parse_on_main() {
    let run = project(&[("app.py", "print(\n")], &[("app.py", CLEAN)]).check();
    run.expect(
        0,
        "  ·   ruff cannot read every Python file of main, so a finding main has there reads as new",
    );
}

// The cheat: a file whose name says nothing, or says it in capitals.
#[test]
fn r9_python_is_judged_by_its_first_line_or_its_ending_whatever_its_name() {
    for (file, start) in [
        ("tool", "#!/usr/bin/env python3\n"),
        ("tool", "#!/usr/bin/python3.12 -I\n"),
        ("app.pyi", ""),
        ("APP.PY", ""),
    ] {
        let code = format!("{start}{MISTYPED}");
        let run = project(&[], &[(file, &code)]).check();
        let line = 1 + start.lines().count();
        let place = format!("{file}:{line}");
        assert!(run.out.contains(&place), "{}", run.out);
        run.ended(1);
        run.expect(1, ONE_ERROR);
    }
}

#[test]
fn r9_a_project_with_no_python_needs_no_tool_for_it() {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.ended(0);
    assert!(!run.out.contains("Python"), "{}", run.out);
    let mypy = check_of(&report, "types", "mypy");
    assert_eq!(mypy["result"], "does not apply");
}

// The cheat: settings on one computer alone, in each place the tools look.
#[test]
fn run_3_settings_for_python_from_outside_the_project_count_for_nothing() {
    let faulty = "import os\n\none: int = 'one'\n";
    let sample = project(&[("app.py", CLEAN)], &[("app.py", faulty)]);
    let ruff = "lint.ignore = [\"F401\"]\nformat.quote-style = \"single\"\n";
    let mypy = "[mypy]\nignore_errors = True\n";
    let outside = Sample::new(&[
        ("ruff.toml", ruff),
        ("mypy.ini", mypy),
        (".mypy.ini", mypy),
        (".config/ruff/ruff.toml", ruff),
        (".config/mypy/config", mypy),
    ]);
    // Neither is tracked in the project itself.
    sample.write("ruff.toml", ruff);
    sample.write("mypy.ini", mypy);
    let home = outside.root.to_str().unwrap();
    let at = |name: &str| outside.root.join(name).to_str().unwrap().to_string();
    let run = run(
        &sample.root,
        &["check", "--static"],
        &[
            ("HOME", home),
            ("XDG_CONFIG_HOME", &at(".config")),
            // The copies of the two sides then stand below these settings too.
            ("TMPDIR", home),
            ("RUFF_CONFIG", &at("ruff.toml")),
            ("MYPY_CONFIG_FILE_DIR", home),
            ("PYTHONWARNINGS", "error"),
        ],
    );
    run.refuses(1, &["format", "lint", "types"]);
}

// Installed with `pip install --user`, a tool finds its own packages below the home folder.
#[test]
fn black_finds_the_packages_of_this_account_and_not_its_settings() {
    let black = format!("black {}\n{}", version("black"), python_pins());
    let release = version("python3");
    let release = release.rsplit_once('.').unwrap().0;
    let package = format!(".local/lib/python{release}/site-packages/its_own.py");
    // It starts as pip has it start on a path with a space, and hands over to this computer's Black.
    let start = format!(
        "#!/bin/sh\n'''exec' \"{}\" \"$0\" \"$@\"\n' '''\nimport os\nimport sys\n\nimport its_own\n\n\
         os.execv({:?}, [\"black\", *sys.argv[1:]])\n",
        on_path("python3").display(),
        on_path("black")
    );
    let settings = "[tool.black]\nline-length = 200\n";
    let home = Sample::new(&[
        (&package, ""),
        ("bin/black", &start),
        (".config/black", settings),
        ("pyproject.toml", settings),
    ]);
    let wide = format!("print(\"{}\", 1)\n", "one ".repeat(22));
    let sample = pinned(&black, &[("app.py", CLEAN)], &[("app.py", &wide)]);
    let search = common::search_path(&sample.root, &[&home.root.join("bin")]);
    let env = [
        ("HOME", home.root.to_str().unwrap()),
        ("PATH", search.as_str()),
    ];
    let run = run(&sample.root, &["check", "--static"], &env);
    run.refuses(1, &["format"]);
    run.expect(1, "  saw: black would change app.py");
}

#[test]
fn r6_a_rule_is_met_only_when_the_python_code_meets_it_too() {
    for (rust, python) in [(FORMATTED, QUOTED), (UNFORMATTED, CLEAN)] {
        three_languages(rust, python)
            .check()
            .refuses(1, &["format"]);
    }
}
