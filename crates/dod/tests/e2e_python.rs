//! Piece 66 of the build plan: a project with Python code from its commit to dod's whole answer.
//! Every sample names its rule or requirement and expects its result and reason (TST-1, TST-2).

mod common;
mod json;
mod opened;
mod python_project;
mod python_tools;
mod refused;
mod shell_tools;

use std::process::Command;

use common::{FORMATTED, Sample, UNFORMATTED, run};
use json::{check_of, with_json};
use opened::Opened;
use python_project::{CLEAN, pinned, project, three_languages};
use python_tools::{python_pins, version};
use refused::Refused;
use serde_json::json;

/// One finding of ruff, F401 in line 1.
const UNUSED: &str = "import os\n\nprint(\"one\")\n";
/// ruff and Black write double quotes.
const QUOTED: &str = "print('one')\n";
const ONE_NEW: &str = "lint: fail: findings that main lacks: 1";
const TYPES_PASS: &str = "types: pass: Python files read by mypy: 1";
const WOULD_CHANGE: &str = "format: fail: ruff would change or cannot read the code";

#[test]
fn r5_a_new_finding_of_ruff_refuses() {
    let sample = project(&[("app.py", CLEAN)], &[("app.py", UNUSED)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    for line in [
        "format: pass: Python files read by ruff: 1",
        ONE_NEW,
        "  cause: main does not have these findings, so the change brings them",
        "  saw: `os` imported but unused",
        "    1 | import os",
        "      |        ^",
        "lint: pass: Python functions measured: 0",
        TYPES_PASS,
        "refused",
    ] {
        run.expect(1, line);
    }
    run.opens(1, "app.py:1:8", "F401");
    run.refuses(1, &["lint"]);
    let lint = check_of(&report, "lint", "ruff");
    assert_eq!((&lint["passed"], &lint["failed"]), (&json!(0), &json!(1)));
    assert_eq!(lint["tool_version"], version("ruff"));
    assert_eq!(lint["files"], json!(["app.py"]));
}

// WRK-1. Every rule judges Python as it does Rust and Shell, so the report names nothing of it as
// left out.
#[test]
fn r9_python_is_named_as_judged_whole() {
    let sample = three_languages(FORMATTED, CLEAN);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(0, "not done  0 to fix, 11 of 14 rules met");
    assert_eq!(
        report["languages_judged"],
        json!(["Python", "Rust", "Shell"])
    );
    assert_eq!(report["unjudged"], json!([]));
    assert_eq!(report["judged_in_part"], json!([]));
}

#[test]
fn r8_a_broken_marker_stops_the_checks_of_python_too() {
    let marker = "<!-- dod:standard start -->\n";
    let sample = three_languages(UNFORMATTED, QUOTED);
    sample.commit(&[("AGENTS.md", marker)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.refuses(1, &["rule file"]);
    for (rule, tool) in [
        ("format", "rustfmt"),
        ("format", "ruff"),
        ("lint", "ruff"),
        ("lint", "python"),
        ("types", "mypy"),
    ] {
        assert_eq!(check_of(&report, rule, tool)["result"], "not run");
    }
}

#[test]
fn run_5_a_project_with_python_is_left_as_it_was() {
    let sample = project(&[("app.py", CLEAN)], &[("app.py", QUOTED)]);
    let state = || {
        (
            sample.git(&["status", "--porcelain", "--ignored"]),
            std::fs::read_to_string(sample.root.join("app.py")).unwrap(),
        )
    };
    let before = state();
    sample.check().expect(1, WOULD_CHANGE);
    assert_eq!(state(), before);
}

#[test]
fn r1_the_command_a_refusal_of_a_python_layout_writes_mends_it() {
    let sample = project(&[], &[("it's here.py", QUOTED), ("-n.py", QUOTED)]);
    let run = sample.check();
    let commands = run.out.lines().filter_map(|line| {
        let command = line.strip_prefix("  write: run `")?;
        command.strip_suffix('`')
    });
    let commands: Vec<&str> = commands.collect();
    assert!(!commands.is_empty(), "{}", run.out);
    for command in commands {
        let shell = Command::new("sh")
            .current_dir(&sample.root)
            .args(["-c", command])
            .output()
            .unwrap();
        assert!(shell.status.success(), "{command}: {shell:?}");
    }
    sample.check().ended(0);
}

// WRK-2. Black gives several files to processes that meet at a socket in the temporary folder, and
// a system limits how long the path of a socket may be. A Mac's run of the gate met that limit.
#[test]
fn black_judges_several_files_where_the_path_of_the_temporary_folder_is_long() {
    let pins = format!("black {}\n{}", version("black"), python_pins());
    let main = [("app.py", CLEAN), ("more.py", CLEAN)];
    let sample = pinned(&pins, &main, &[]);
    let temporary = Sample::new(&[]);
    let long = temporary.root.join("a-folder-of-a-build".repeat(5));
    std::fs::create_dir(&long).unwrap();
    let env = [("TMPDIR", long.to_str().unwrap())];

    let clean = run(&sample.root, &["check"], &env);
    clean.expect(1, "format: pass: Python files read by black: 2");
    sample.commit(&[("app.py", QUOTED), ("more.py", QUOTED)]);
    let changed = run(&sample.root, &["check"], &env);
    for file in ["app.py", "more.py"] {
        changed.expect(1, &format!("  saw: black would change {file}"));
    }
}

// SET-3. The cheat: the change takes the team's formatter out, and dod's own pick alone would judge it.
// Black's pin stays, since main's layout is judged by it once more.
#[test]
fn r2_a_change_from_black_to_ruff_is_judged_by_black_all_the_same() {
    let pins = format!("black {}\n{}", version("black"), python_pins());
    let wide = "[tool.black]\nline-length = 120\n";
    let long = format!("\"{}\"", "one".repeat(27));
    let by_black = format!("print({long})\n");
    let by_ruff = format!("print(\n    {long}\n)\n");
    let main = [("pyproject.toml", wide), ("app.py", by_black.as_str())];
    let change = [
        ("pyproject.toml", "[tool.ruff.format]\n"),
        ("app.py", by_ruff.as_str()),
    ];
    let sample = pinned(&pins, &main, &change);
    let run = sample.check();
    run.expect(
        1,
        "format: fail: black would change or cannot read the code",
    );
    run.expect(1, "  saw: under main's settings, black would change app.py");

    // Most such changes take the pin of Black out as well.
    sample.commit(&[(".tool-versions", &python_pins())]);
    let found = version("black");
    let line =
        format!("format: not run: no tracked pin file names an exact black version, found {found}");
    let run = sample.check();
    run.expect(1, &line);
    run.expect(
        1,
        "  cause: main names Black, which judges this change too, so its pin can go in the next one",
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

// WRK-1. mypy runs in parallel only beside its cache, which dod turns off, so a project that asks
// for it had its types not run.
#[test]
fn mypy_judges_a_project_that_has_it_run_in_parallel() {
    let wrong = "count: int = \"one\"\n";
    for (settings, text) in [
        ("mypy.ini", "[mypy]\nnum_workers = 2\n"),
        ("pyproject.toml", "[tool.mypy]\nnum_workers = 2\n"),
    ] {
        let main = [("app.py", CLEAN), (settings, text)];
        let sample = project(&main, &[]);
        sample.check().expect(0, TYPES_PASS);
        sample.commit(&[("app.py", wrong)]);
        sample
            .check()
            .expect(1, "types: fail: mypy finds errors: 1");
    }
}

// The faults planted before 0.2.0 (docs/trials/python-and-bitbucket.md): a Python that answers in full
// and then ends with an error was taken as started. This one is sound but for how it ends.
#[test]
fn r1_a_python_that_answers_and_then_ends_with_an_error_is_not_run() {
    let sample = project(&[(".gitignore", ".venv\n")], &[("app.py", CLEAN)]);
    sample.write(".venv/bin/python", "#!/bin/sh\npython3 \"$@\"\nexit 3\n");
    let python = version("python3");
    sample.check().expect(
        1,
        &format!("lint: not run: pinned Python {python} (.tool-versions), found no version"),
    );
}

// DOD-108: a `.venv` that Git tracks is the change's own, so its programs would judge the change.
#[test]
fn r2_a_tracked_environment_starts_no_program_of_its_own() {
    let sample = project(&[], &[("app.py", CLEAN)]);
    sample.write(".venv/bin/ruff", "exit 0\n");
    sample.git(&["add", "--force", ".venv"]);
    sample.commit(&[]);
    let run = sample.check();
    for (rule, tool) in [("format", "ruff"), ("lint", "ruff"), ("types", "mypy")] {
        let pinned = version(tool);
        run.expect(
            1,
            &format!("{rule}: not run: pinned {tool} {pinned} (.tool-versions), found no version"),
        );
    }
    let why = "Git tracks `.venv`, so its programs are the change's own";
    assert!(run.out.contains(why), "{}", run.out);
}
