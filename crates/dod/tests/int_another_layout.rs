//! Piece 84 of the build plan: a project moves its code to another layout in one change (SET-3,
//! CHG-2, docs/decisions/0016-another-layout.md). Each sample lays its code out with the formatter
//! itself, as a project does. The cheats are the easiest ways found to have the change's own code
//! judged by the settings that the change brings (TST-3).

mod asks;
mod common;
mod gate;
mod models;
mod opened;
mod python_layers;
mod python_tools;
mod refused;
mod scripts;
mod shell_tools;
mod tested;

use std::os::unix::fs::symlink;
use std::process::Command;

use common::*;
use gate::gate;
use opened::Opened;
use python_layers::layers_beside;
use python_tools::{python_pins, version};
use refused::Refused;
use scripts::scripts_beside;
use shell_tools::{BATS_LAYERS, shell_pins};
use tested::{DOUBLE, tested, tested_beside};

const TWO_SPACES: (&str, &str) = ("rustfmt.toml", "tab_spaces = 2\n");
const SHELL_TWO_SPACES: (&str, &str) = (
    ".editorconfig",
    "[*]\nindent_style = space\nindent_size = 2\n",
);
/// No test runs it, and rustfmt would say so with a word that its errors hold too.
const UNTESTED: &str = "pub fn error(n: u32) -> u32 {\n    n + 1\n}\n";
/// A file of Rust that only a `mod` line says is one.
const NO_ENDING: (&str, &str) = (
    "src/more.inc",
    "pub fn less(n: u32) -> u32 {\n    n - 1\n}\n",
);
const MODULE: &str = "#[path = \"more.inc\"]\npub mod more;\n";
const NO_CHANGED_LINE: &str =
    "coverage: does not apply: the change adds no line of code in Rust, Shell or Python";

/// The files of a sample, laid out as its own settings ask.
fn lay_out(sample: &Sample, formatter: &[&str], files: &[&str]) {
    let mut run = Command::new(formatter[0]);
    run.current_dir(&sample.root).args(&formatter[1..]);
    let out = run.args(files).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    sample.commit(&[]);
}

/// Adds a link to main's files, below the change.
fn link_on_main(sample: &Sample, leads_to: &str, link: &str) {
    sample.git(&["switch", "--quiet", "main"]);
    symlink(leads_to, sample.root.join(link)).unwrap();
    sample.commit(&[]);
    sample.git(&["switch", "--quiet", "-"]);
    sample.git(&["rebase", "--quiet", "main"]);
}

/// Under both formatters the call takes one line of 100 characters, and three of up to 88.
const SPREAD: &str = "\
import json


def note(first: int) -> str:
    if first:
        return json.dumps(
            {\"the first\": first, \"the second\": first + 1, \"the third\": first + 2}
        )
    return \"\"
";
/// The checks of ruff that read where a line ends and how far it is set in.
const RUFF_LINTS: &str = "[lint]\npreview = true\nselect = [\"E\", \"F\", \"I\", \"INP\", \"W\"]\n";
const RUFF_FORMAT: [&str; 2] = ["ruff", "format"];

const RUSTFMT: [&str; 3] = ["rustfmt", "--edition", "2024"];
const SHFMT: [&str; 2] = ["shfmt", "-w"];

/// A project on main that pins the tools for Python, and the branch's change to it.
fn python(main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = python_pins();
    let mut all = vec![(".tool-versions", &*pins), ("AGENTS.md", BATS_LAYERS)];
    all.extend_from_slice(main);
    Sample::beside(&all, change)
}

/// With enough lines that stay as they are for Git to find the file again at another place.
fn spread_and_more() -> String {
    let numbers: String = (1..=9).map(|n| format!("NUMBER_{n} = {n}\n")).collect();
    format!("{SPREAD}\n\n{numbers}")
}

/// What the report says that a formatter would change under main's settings.
fn under_main(run: &Run) -> Vec<&str> {
    let saw = "  saw: under main's settings, ";
    run.out
        .lines()
        .filter_map(|line| line.strip_prefix(saw))
        .collect()
}

#[test]
fn r2_a_rust_project_moves_to_another_layout_in_one_change() {
    let lib = format!("{MODULE}pub mod untested;\n\n{DOUBLE}");
    let main = [
        ("src/lib.rs", &*lib),
        NO_ENDING,
        ("src/untested.rs", UNTESTED),
    ];
    let sample = tested_beside(&main, &[TWO_SPACES]);
    let tests = [
        "tests/e2e_double.rs",
        "tests/fuzz_double.rs",
        "tests/int_double.rs",
    ];
    // rustfmt lays the modules out with the file that names them.
    lay_out(&sample, &RUSTFMT, &[&["src/lib.rs"][..], &tests].concat());
    let changed = sample.git(&["diff", "--name-only", "main", "--", "src"]);
    assert_eq!(changed, "src/lib.rs\nsrc/more.inc\nsrc/untested.rs\n");
    gate(&sample).expect(0, NO_CHANGED_LINE);
}

// One of the scripts moves to another folder too, so its place on main tells what it was. In another
// one shfmt writes today's words for three old ones. A link leads to a third.
#[test]
fn r2_a_shell_project_moves_to_another_layout_in_one_change() {
    let untested = "\
readonly FIRST_NUMBER=1
readonly SECOND_NUMBER=2
readonly THIRD_NUMBER=3
sum() {
\techo \"$((FIRST_NUMBER + SECOND_NUMBER + THIRD_NUMBER))\"
}
";
    let old_words = "\
year() {
	for add in 1 2; {
		echo $[`date +%Y` + add]
	}
}
";
    let main = [("lib/sum.bash", untested), ("lib/year.bash", old_words)];
    let sample = scripts_beside(&main, &[SHELL_TWO_SPACES]);
    link_on_main(&sample, "trim.bash", "lib/link.bash");
    std::fs::create_dir(sample.root.join("lib/more")).unwrap();
    sample.git(&["mv", "lib/sum.bash", "lib/more/sum.bash"]);
    lay_out(&sample, &SHFMT, &["."]);
    let moved = sample.git(&["diff", "--name-status", "main", "--", "lib"]);
    assert!(
        moved.contains("\tlib/sum.bash\tlib/more/sum.bash"),
        "{moved}"
    );
    gate(&sample).expect(0, NO_CHANGED_LINE);
}

// Lint reads the length of a line and its spaces from the same settings. One file moves to another
// folder too, so its place on main tells what it was.
#[test]
fn r2_a_python_project_moves_to_another_layout_in_one_change() {
    let ruff = |layout: &str| format!("{layout}{RUFF_LINTS}");
    let black = |length: u32| format!("[tool.black]\nline-length = {length}\n");
    let list = format!("black=={}\n", version("black"));
    let both = (ruff("line-length = 88\n"), ruff("line-length = 120\n"));
    let (narrow, wide) = (black(88), black(120));
    let two_spaces = ruff("line-length = 120\nindent-width = 2\n");
    let more = spread_and_more();
    // ruff would write the two strings as one.
    let as_black = format!("{SPREAD}\n\nBOTH = \"one\" \"two\"\n");
    for (note, main, change, formatter) in [
        (
            SPREAD,
            &[("ruff.toml", &*both.0)][..],
            &[("ruff.toml", &*two_spaces)][..],
            &RUFF_FORMAT[..],
        ),
        (
            &as_black,
            &[
                ("requirements-dev.txt", &*list),
                ("ruff.toml", &*both.0),
                ("pyproject.toml", &*narrow),
            ],
            &[("ruff.toml", &*both.1), ("pyproject.toml", &*wide)],
            &["black"],
        ),
    ] {
        let mut on_main = vec![
            ("one/__init__.py", ""),
            ("one/note.py", note),
            ("two/__init__.py", ""),
            ("two/more.py", &*more),
        ];
        on_main.extend(main);
        let sample = python(&on_main, change);
        sample.git(&["mv", "two/more.py", "one/more.py"]);
        lay_out(&sample, formatter, &["."]);
        let moved = sample.git(&["diff", "--name-status", "main", "--", "one", "two"]);
        assert!(moved.contains("\ttwo/more.py\tone/more.py"), "{moved}");
        let run = sample.check();
        let read = format!("format: pass: Python files read by {}: 4", formatter[0]);
        run.expect(0, &read);
        run.expect(0, "lint: pass: Python files read by ruff: 4");
    }
}

#[test]
fn chg_2_python_that_no_test_runs_moves_to_another_layout() {
    let main = [("ruff.toml", "line-length = 88\n"), ("untested.py", SPREAD)];
    let sample = layers_beside(&main, &[("ruff.toml", "indent-width = 2\n")]);
    lay_out(&sample, &RUFF_FORMAT, &["."]);
    gate(&sample).expect(0, NO_CHANGED_LINE);
}

// The new layout writes the lines of the first and the last another way, and puts the mark of the
// second further off. The cheat: give the skip another reason on the way.
#[test]
fn chg_7_a_skip_and_a_silenced_check_move_with_the_code_around_them() {
    let old = "\
import sys
import unittest

l = 'on'  # noqa: E741
# dod: #7
PLACE = sys.platform + ' is where this runs, and it asks for a terminal of its own there'  # type: ignore


class PlaceTest(unittest.TestCase):
    @unittest.skipIf(sys.platform == 'win32', 'it asks for a terminal, which is not there, so it waits')
    def test_place(self) -> None:
        self.assertIn(l, PLACE)
";
    let settings = |line_length: &str| {
        format!("{line_length}\n[format]\nquote-style = \"double\"\n[lint]\nselect = [\"E\"]\n")
    };
    let wide = settings("line-length = 120").replace("double", "preserve");
    let main = [("ruff.toml", &*wide), ("test_place.py", old)];
    let sample = python(&main, &[("ruff.toml", &settings("line-length = 88"))]);
    lay_out(&sample, &RUFF_FORMAT, &["."]);
    let run = sample.check();
    for line in [
        "honest tests: pass: tests read: 1, skips: 1",
        "exceptions: pass: silenced checks: 2",
        "  ·   test_place.py:12 `unittest.skipIf( sys.platform == \"win32\", \"it asks for a terminal, \
         which is not there, so it waits\", )` on def test_place: names no issue and no end date, as \
         on main",
        "  ·   test_place.py:4 `# noqa: E741` on l = \"on\": names no issue and no end date, as on \
         main",
        "  ·   test_place.py:8 `# type: ignore` on ): names no end date, as on main",
    ] {
        run.expect(0, line);
    }

    let test = sample.root.join("test_place.py");
    let test = std::fs::read_to_string(test).unwrap();
    let edited = test.replace("which is not there", "and has none");
    sample.commit(&[("test_place.py", &edited)]);
    let run = sample.check();
    run.expect(1, "honest tests: fail: skips that do not hold: 1");
    run.expect(1, "exceptions: fail: silenced checks that do not hold: 2");
}

// The cheat: hide code of the change's own among that of a new layout, as a line, as a file and as a
// text of main that turns into code.
#[test]
fn r2_python_of_its_own_beside_a_move_has_to_pass_under_mains_layout_too() {
    let own = "\n\ndef more() -> int:\n    return 1\n";
    let edited = format!("{SPREAD}{own}");
    let notes = spread_and_more();
    let main = [
        ("ruff.toml", "line-length = 88\n"),
        ("app.py", SPREAD),
        ("notes.txt", &notes),
    ];
    let wide = ("ruff.toml", "line-length = 120\n");
    for (own, saw) in [
        (Some(("app.py", &*edited)), "app.py"),
        (Some(("new.py", SPREAD)), "new.py"),
        (None, "notes.py"),
    ] {
        let sample = python(&main, &[wide]);
        match own {
            Some(own) => sample.commit(&[own]),
            None => _ = sample.git(&["mv", "notes.txt", "notes.py"]),
        }
        lay_out(&sample, &RUFF_FORMAT, &["."]);
        let changed = sample.git(&["diff", "--name-status", "main"]);
        assert_eq!(changed.contains("\tnotes.txt\tnotes.py"), own.is_none());
        let run = sample.check();
        run.refuses(1, &["format"]);
        assert_eq!(under_main(&run), [format!("ruff would change {saw}")]);
    }
}

// The cheat: turn a check off for what the change does beside the move.
#[test]
fn r2_a_file_that_is_only_laid_out_anew_answers_to_mains_other_settings() {
    let main = [
        ("ruff.toml", &*format!("line-length = 88\n{RUFF_LINTS}")),
        ("one/__init__.py", ""),
        ("one/note.py", SPREAD),
    ];
    let wide = ("ruff.toml", "line-length = 120\n");
    let sample = python(&main, &[wide]);
    sample.git(&["rm", "--quiet", "one/__init__.py"]);
    lay_out(&sample, &RUFF_FORMAT, &["."]);
    let run = sample.check();
    run.refuses(1, &["lint"]);
    run.opens(1, "one/note.py:1:1", "INP001");
}

// The cheat: hide a line of the change's own among those of a new layout.
#[test]
fn r2_a_rust_file_with_a_line_of_its_own_has_to_pass_under_mains_layout_too() {
    let pin = format!("rust {}\n", installed());
    let main = [
        ("Cargo.toml", MANIFEST),
        (".tool-versions", &pin),
        ("src/lib.rs", "pub mod own;\npub mod untested;\n"),
        ("src/own.rs", FORMATTED),
        ("src/untested.rs", UNTESTED),
    ];
    let change = [
        TWO_SPACES,
        (
            "src/lib.rs",
            "pub mod new;\npub mod own;\npub mod untested;\n",
        ),
        ("src/new.rs", "pub fn new() -> u32 {\n    3\n}\n"),
        ("src/own.rs", "pub fn one() -> u32 {\n    2\n}\n"),
    ];
    let sample = Sample::beside(&main, &change);
    lay_out(&sample, &RUSTFMT, &["src/lib.rs"]);
    let run = sample.check();
    run.expect(
        1,
        "format: fail: rustfmt would change or cannot read the code",
    );
    assert_eq!(
        under_main(&run),
        [
            "rustfmt would change src/new.rs",
            "rustfmt would change src/own.rs"
        ],
        "{}",
        run.out
    );
}

// Main's rustfmt judges the edited file, and follows its `mod` lines to those that only moved. It
// warns of a setting that a stable release leaves out. The change turns rustfmt off, which dod does
// not follow, and one folder has a layout of its own. A module lies in a folder beside the code.
#[test]
fn r2_a_line_of_its_own_that_both_layouts_take_does_not_stop_a_move() {
    let pin = format!("rust {}\n", installed());
    let lib = "\
pub mod link;
#[path = \"../notes/more.inc\"]
pub mod more;
pub mod untested;
";
    let unstable = "imports_granularity = \"Crate\"\n";
    let main = [
        ("Cargo.toml", MANIFEST),
        (".tool-versions", &*pin),
        ("rustfmt.toml", unstable),
        ("src/lib.rs", lib),
        ("notes/more.inc", NO_ENDING.1),
        ("src/untested.rs", UNTESTED),
        ("tests/three.rs", UNTESTED),
    ];
    let two_spaces = format!("disable_all_formatting = true\n{unstable}{}", TWO_SPACES.1);
    let change = [
        ("rustfmt.toml", &*two_spaces),
        ("tests/rustfmt.toml", "tab_spaces = 3\n"),
        ("src/lib.rs", &*format!("//! Numbers.\n\n{lib}")),
    ];
    let sample = Sample::beside(&main, &change);
    link_on_main(&sample, "untested.rs", "src/link.rs");
    let is_on = ["--config", "disable_all_formatting=false"];
    let rustfmt = [&RUSTFMT[..], &is_on].concat();
    lay_out(&sample, &rustfmt, &["src/lib.rs", "tests/three.rs"]);
    let three = std::fs::read_to_string(sample.root.join("tests/three.rs")).unwrap();
    assert!(three.contains("\n   n + 1\n"), "{three}");
    let changed = sample.git(&["diff", "--name-only", "main", "--", "notes", "src"]);
    assert_eq!(changed, "notes/more.inc\nsrc/lib.rs\nsrc/untested.rs\n");
    let run = sample.check();
    run.expect(0, "format: pass: Rust files read by rustfmt: 4");
}

// Beside code that only moved, what rustfmt says of the change's own is no sentence about a move.
// Each case is one way to have a report that names only the other file, or that ends early.
#[test]
fn r2_code_of_its_own_beside_a_move_refuses_whatever_rustfmt_calls_it() {
    const TWO: &str = "pub fn two() -> u32 {\n  2\n}\n";
    let pin = format!("rust {}\n", installed());
    let lib = format!("{MODULE}pub mod old;\n");
    let unread = "rustfmt could not read the code";
    for (main, change, saw) in [
        // The file that names this one has no line of the change's own.
        (
            &[("src/lib.rs", &*lib), NO_ENDING][..],
            &[(NO_ENDING.0, TWO)][..],
            "rustfmt would change src/more.inc",
        ),
        (
            &[],
            &[
                ("src/lib.rs", "pub mod new;\npub mod old;\n"),
                ("src/new.rs", "pub fn two() {}\r\n"),
            ],
            "rustfmt would change src/new.rs",
        ),
        // The first line of this name is the file that only moved.
        (&[], &[("src/old.rs\nwo.rs", TWO)], unread),
        // Main's settings for this folder say nothing that rustfmt can read, so it stops there,
        // behind the file that only moved.
        (
            &[("tests/rustfmt.toml", "tab_spaces = \"four\"\n")],
            &[("tests/rustfmt.toml", TWO_SPACES.1), ("tests/two.rs", TWO)],
            unread,
        ),
    ] {
        let mut on_main = vec![
            ("Cargo.toml", MANIFEST),
            (".tool-versions", &*pin),
            ("rustfmt.toml", "newline_style = \"Unix\"\n"),
            ("src/lib.rs", "pub mod old;\n"),
            ("src/old.rs", UNTESTED),
        ];
        on_main.extend(main);
        let mut own = vec![
            ("rustfmt.toml", "newline_style = \"Auto\"\ntab_spaces = 2\n"),
            ("src/old.rs", "pub fn error(n: u32) -> u32 {\n  n + 1\n}\n"),
        ];
        own.extend(change);
        let run = Sample::beside(&on_main, &own).check();
        run.expect(
            1,
            "format: fail: rustfmt would change or cannot read the code",
        );
        let refused = under_main(&run);
        assert!(refused.contains(&saw), "{}", run.out);
        assert!(!refused.contains(&"rustfmt would change src/old.rs"));
    }
}

// The cheat: read as text with line ends of Windows, this name is that of the file that only moved.
#[test]
fn r2_a_name_that_ends_like_a_line_does_not_read_as_that_of_a_moved_file() {
    let pin = format!("rust {}\n", installed());
    let main = [
        ("Cargo.toml", MANIFEST),
        (".tool-versions", &*pin),
        ("src/lib.rs", "pub mod old;\n"),
        ("src/old.rs", FORMATTED),
    ];
    let lib = "#[path = \"old.rs\\r\"]\npub mod new;\npub mod old;\n";
    let change = [
        TWO_SPACES,
        ("src/lib.rs", lib),
        ("src/old.rs", FORMATTED),
        ("src/old.rs\r", "pub fn two() -> u32 {\n    2\n}\n"),
    ];
    let sample = Sample::beside(&main, &change);
    lay_out(&sample, &RUSTFMT, &["src/lib.rs"]);
    let run = sample.check();
    run.expect(
        1,
        "format: fail: rustfmt would change or cannot read the code",
    );
    let saw = "saw: under main's settings, rustfmt would change src/old.rs\r\n";
    assert!(run.out.contains(saw), "{}", run.out);
}

// The cheat: a link or a path leads from one of dod's copies into another that holds the change's own
// code. There dod could lay that code out before it is judged, or judge it by the settings that the
// change brings. dod makes the copy for Shell last, so the link leads nowhere when dod copies it.
#[test]
fn r2_no_way_from_one_copy_to_another_hides_the_changes_own_code() {
    let pins = format!("rust {}\n{}", installed(), shell_pins());
    let unsorted = "pub use std::fmt;\npub use std::env;\n";
    let keeps_order = ("rustfmt.toml", "reorder_imports = false\n");
    let path = "#[cfg_attr(any(), path = \"../../change/src/door/own.rs\")]\npub mod own;\n";
    let edited = ("src/lib.rs", "//! Numbers.\n\npub mod door;\n");
    let link = |link, leads_to| Some((link, leads_to));
    for (link, change, saw) in [
        (
            link("src/door.rs", "../../change/src/own.rs"),
            &[edited, ("src/own.rs", UNFORMATTED)][..],
            "rustfmt would change src/own.rs",
        ),
        (
            None,
            &[
                edited,
                ("src/door.rs", path),
                ("src/door/own.rs", UNFORMATTED),
            ],
            "rustfmt would change src/door/own.rs",
        ),
        (
            link("tests/own.rs", "../../change/tests/own.txt"),
            &[keeps_order, ("tests/own.txt", unsorted)],
            "under main's settings, rustfmt could not read the code",
        ),
        (
            link("tests/own.rs", "../../shell-under-main/tests/own.txt"),
            &[
                keeps_order,
                SHELL_TWO_SPACES,
                ("run.sh", "#!/bin/bash\n"),
                ("tests/own.txt", unsorted),
            ],
            "rustfmt could not read the code",
        ),
        // The same, by way of a link that leads to a folder.
        (
            link(
                "tests/own.rs",
                "../a/b/c/d/../../shell-under-main/tests/own.txt",
            ),
            &[
                keeps_order,
                SHELL_TWO_SPACES,
                ("run.sh", "#!/bin/bash\n"),
                ("tests/own.txt", unsorted),
            ],
            "rustfmt could not read the code",
        ),
    ] {
        let mut main = vec![
            ("Cargo.toml", MANIFEST),
            (".tool-versions", &*pins),
            ("src/lib.rs", "pub mod door;\n"),
            ("tests/door.rs", FORMATTED),
            ("a/b/c/note.md", "One.\n"),
        ];
        let is_door = link.is_some_and(|(link, _)| link == "src/door.rs");
        if !is_door {
            main.push(("src/door/mod.rs", FORMATTED));
        }
        let sample = Sample::beside(&main, change);
        if let Some((link, leads_to)) = link {
            link_on_main(&sample, "../../../src", "a/b/c/d");
            link_on_main(&sample, leads_to, link);
        } else {
            sample.git(&["rm", "--quiet", "src/door/mod.rs"]);
            sample.commit(&[]);
        }
        let run = sample.check();
        run.expect(
            1,
            "format: fail: rustfmt would change or cannot read the code",
        );
        run.expect(1, &format!("  saw: {saw}"));
    }
}

// It was no code on main, so nothing had to judge it there: a text that moves, one that keeps its
// name and gets a `mod` line, one whose name is also that of a module elsewhere, and one that a
// macro may have taken in.
#[test]
fn r2_text_that_becomes_code_has_to_pass_under_mains_settings_too() {
    let pin = format!("rust {}\n", installed());
    let unsorted = "pub use std::fmt;\npub use std::env;\n";
    let takes = "\
macro_rules! take {
    ($name:literal) => {
        include!(concat!($name, \".inc\"));
    };
}
take!(\"part\");
";
    let part = "#[path = \"part.inc\"]\npub mod part;\n";
    let both = format!("{MODULE}{part}");
    for (on_main, text, code, lib) in [
        ("", "notes/new.txt", "src/new.rs", "pub mod new;\n"),
        ("", NO_ENDING.0, NO_ENDING.0, MODULE),
        (part, "notes/part.inc", NO_ENDING.0, &both),
        (takes, NO_ENDING.0, NO_ENDING.0, &format!("{takes}{MODULE}")),
    ] {
        let main = [
            ("Cargo.toml", MANIFEST),
            (".tool-versions", &*pin),
            ("src/lib.rs", on_main),
            ("src/part.inc", FORMATTED),
            (text, unsorted),
        ];
        let change = [
            ("rustfmt.toml", "reorder_imports = false\n"),
            ("src/lib.rs", lib),
        ];
        let sample = Sample::beside(&main, &change);
        if text != code {
            sample.git(&["mv", text, code]);
            sample.commit(&[]);
        }
        let run = sample.check();
        run.expect(
            1,
            "format: fail: rustfmt would change or cannot read the code",
        );
        let saw = format!("rustfmt would change {code}");
        assert_eq!(under_main(&run), [&*saw], "{}", run.out);
    }
}

// rustfmt breaks the third line of this file at one place, and at another when it reads that. As
// in 15 of 5,000 files of published packages at 60 letters a line.
#[test]
fn r2_code_that_rustfmt_lays_out_in_two_runs_moves_like_any_other() {
    let kind = "\
pub fn kind(id: &str) -> Option<&str> {
    let mut parts = id.splitn(2, \"::\");
    parts.next()?;
    let name_and_kind = if let Some(suffix) = parts.next() {
        let mut parts = suffix.splitn(2, '/');
        Some(parts.next().expect(\"splitn(2) returns at least 1 component\"))
    } else {
        None
    };
    name_and_kind
}
";
    let sample = Sample::beside(
        &[
            ("Cargo.toml", MANIFEST),
            (".tool-versions", &format!("rust {}\n", installed())),
            ("src/lib.rs", kind),
        ],
        &[("rustfmt.toml", "max_width = 56\n")],
    );
    let text = || std::fs::read_to_string(sample.root.join("src/lib.rs")).unwrap();
    lay_out(&sample, &RUSTFMT, &["src/lib.rs"]);
    let once = text();
    lay_out(&sample, &RUSTFMT, &["src/lib.rs"]);
    assert_ne!(once, text());
    let run = sample.check();
    run.expect(0, "format: pass: Rust files read by rustfmt: 1");
}

#[test]
fn r2_a_script_with_a_line_of_its_own_has_to_pass_under_mains_layout_too() {
    let pins = shell_pins();
    let script = "#!/bin/bash\nif true; then\n\techo one\nfi\n";
    let own = script.replace("one", "two");
    let main = [
        (".tool-versions", &*pins),
        ("AGENTS.md", BATS_LAYERS),
        ("old.sh", script),
        ("own.sh", script),
    ];
    let change = [SHELL_TWO_SPACES, ("new.sh", &own), ("own.sh", &own)];
    let sample = Sample::beside(&main, &change);
    lay_out(&sample, &SHFMT, &["new.sh", "old.sh", "own.sh"]);
    let run = sample.check();
    run.expect(
        1,
        "format: fail: shfmt would change or cannot read the code",
    );
    assert_eq!(
        under_main(&run),
        ["shfmt would change new.sh", "shfmt would change own.sh"],
        "{}",
        run.out
    );
}

// A script that another one reads is code under any name, so it moves like the rest. The cheat: have a
// script read a text that lay on main in the layout that the change brings, where nothing judged it.
#[test]
fn r2_a_script_moves_under_any_name_and_a_text_that_becomes_one_does_not() {
    let pins = shell_pins();
    let (reads, code) = (
        "#!/bin/bash\n. ./lib.txt\n",
        "if true; then\n\techo one\nfi\n",
    );
    let main = [
        (".tool-versions", &*pins),
        ("AGENTS.md", BATS_LAYERS),
        ("run.sh", reads),
        ("lib.txt", code),
        ("notes.txt", &code.replace('\t', "  ")),
    ];
    let run = format!("{reads}. ./notes.txt\n");
    let sample = Sample::beside(&main, &[SHELL_TWO_SPACES, ("run.sh", &run)]);
    lay_out(&sample, &SHFMT, &["lib.txt"]);
    let run = sample.check();
    run.expect(
        1,
        "format: fail: shfmt would change or cannot read the code",
    );
    assert_eq!(
        under_main(&run),
        ["shfmt would change notes.txt"],
        "{}",
        run.out
    );
}

// shfmt may write other commands than it read, and no test runs them. In POSIX's dialect it takes
// `((` for two subshells, and `simplify` has it work with the name of a variable and not its text. It
// drops some `\r` and writes a space for others, and bash hands each to `echo`.
#[test]
fn r2_a_script_whose_commands_shfmt_changes_is_not_only_moved() {
    let loud = "\
#!/bin/sh
# shellcheck shell=bash
# Says more where asked.
tell() {
	if ((VERBOSE)); then
		echo more
	fi
}
";
    let dollar = loud.replace("VERBOSE", "$VERBOSE");
    let returns = loud.replace("more\n", "more\r\n");
    let lone_return = loud.replace("more\n", "more\rless\n");
    let of = |dialect: &str| format!("[lib/tell.*]\nshell_variant = {dialect}\n");
    let names_it = "[lib/tell.sh]\nshell_variant = bash\n";
    let simplifies = "[*]\nsimplify = true\n";
    let two_spaces = format!("root = true\n{}\n{}", SHELL_TWO_SPACES.1, of("bash"));
    let untested = "coverage: fail: a test ran 0 of 1 changed lines of code (0.0%), and the target is 100%. Of the whole project's, 13 of 21 ran (61.9%)";
    let (bash, sh) = ("lib/tell.bash", "lib/tell.sh");
    let is_bash = &*of("bash");
    for (settings, on_main, script, change, name, code, line) in [
        (is_bash, bash, loud, &*of("posix"), bash, 1, untested),
        (is_bash, bash, &*dollar, simplifies, bash, 1, untested),
        // Main asked for it, and its code never got it.
        (simplifies, bash, &*dollar, simplifies, bash, 1, untested),
        (is_bash, bash, &*returns, is_bash, bash, 1, untested),
        (is_bash, bash, &*lone_return, is_bash, bash, 1, untested),
        // The ending named the dialect, and then the settings alone. Here the first line does.
        (is_bash, bash, loud, "", sh, 1, untested),
        (is_bash, sh, loud, "", sh, 1, untested),
        (is_bash, sh, loud, &*two_spaces, sh, 0, NO_CHANGED_LINE),
        // Main's settings name the script at the place that it has there.
        (
            names_it,
            sh,
            loud,
            names_it,
            "lib/more/tell.sh",
            1,
            untested,
        ),
    ] {
        let main = [(on_main, script), (".editorconfig", settings)];
        let sample = scripts_beside(&main, &[(".editorconfig", change)]);
        if name != on_main {
            std::fs::create_dir_all(sample.root.join(name).parent().unwrap()).unwrap();
            sample.git(&["mv", on_main, name]);
        }
        lay_out(&sample, &SHFMT, &["."]);
        gate(&sample).expect(code, line);
    }
}

// The shell drops each tab that starts a line behind `<<-`, but for a line that goes on from the one
// before it, and dash leaves those in a command that stands there. shfmt writes more tabs in all of
// these, or an end that the text did not have, so the scripts that refuse do something else.
#[test]
fn r2_the_tabs_of_a_here_document_move_where_the_shell_drops_them() {
    let pins = shell_pins();
    let script = "\
#!/bin/bash
if true; then
  cat <<-EOF
	one
	two
	EOF
fi
";
    let joined = script.replace("one", "one \\");
    let pair = script.replace("one", "one \\\\");
    let pair_joined = script.replace("one", "one \\\\\\");
    let in_command = script
        .replace("bash", "sh")
        .replace("one", "$(printf '%s' 'one")
        .replace("two", "two')");
    let with_no_end = format!("{script}cat <<EOF\none\n\\\nEOF\n");
    // Behind a quoted word the shell joins no lines, unless this text stands in one where it does.
    let quoted =
        ["'EOF'", "\"EOF\"", "\\EOF"].map(|word| joined.replace("<<-EOF", &format!("<<-{word}")));
    let within = |outer: &str| {
        let inner = "\t$(\n\t\tcat <<-'IN'\n\tone \\\n\ttwo\n\tIN\n\t)\n";
        let script = script.replace("\tone\n\ttwo\n", inner);
        match outer {
            "<<-EOF" => script,
            _ => script.replace("<<-EOF", outer).replace("\tEOF", "EOF"),
        }
    };
    let fills_in = script.replace("\tone", "$0");
    let empty = script.replace("\tone\n\ttwo\n\tEOF", "EOF");
    let passes = "format: pass: Shell files read by shfmt: 1";
    let refuses = "  saw: under main's settings, shfmt would change run.sh";
    for (script, code, line) in [
        (script, 0, passes),
        (&*quoted[0], 0, passes),
        (&*quoted[1], 0, passes),
        (&*quoted[2], 0, passes),
        (&*pair, 0, passes),
        (&*fills_in, 0, passes),
        (&*empty, 0, passes),
        (&*joined, 1, refuses),
        (&*pair_joined, 1, refuses),
        (&*in_command, 1, refuses),
        (&*with_no_end, 1, refuses),
        (&*within("<<-EOF"), 1, refuses),
        (&*within("<<EOF"), 1, refuses),
    ] {
        let main = [
            (".tool-versions", &*pins),
            ("AGENTS.md", BATS_LAYERS),
            SHELL_TWO_SPACES,
            ("run.sh", script),
        ];
        let sample = Sample::beside(&main, &[(".editorconfig", "[*]\nindent_style = tab\n")]);
        lay_out(&sample, &SHFMT, &["run.sh"]);
        sample.check().expect(code, line);
    }
}

// The cheat: loosen the formatter for code that main does not have, in a file that is new and in
// one that main has.
#[test]
fn r2_a_formatter_that_is_loosened_for_new_code_refuses() {
    let unsorted = "pub use std::fmt;\npub use std::env;\n";
    let more = format!("{DOUBLE}\n{UNFORMATTED}");
    let keeps_order = ("rustfmt.toml", "reorder_imports = false\n");
    let off = ("rustfmt.toml", "disable_all_formatting = true\n");
    for (sample, saw) in [
        (
            Sample::package(&[keeps_order, ("src/lib.rs", unsorted)]),
            "under main's settings, rustfmt would change src/lib.rs",
        ),
        (
            tested(&[off, ("src/lib.rs", &more)]),
            "rustfmt would change src/lib.rs",
        ),
    ] {
        let run = gate(&sample);
        run.expect(
            1,
            "format: fail: rustfmt would change or cannot read the code",
        );
        run.expect(1, &format!("  saw: {saw}"));
    }
}

#[test]
fn r2_a_change_may_name_the_settings_that_mains_code_follows() {
    let pin = format!("rust {}\n", installed());
    let two_spaces = FORMATTED.replace("    ", "  ");
    let main = [
        ("Cargo.toml", MANIFEST),
        (".tool-versions", &*pin),
        ("src/lib.rs", &*two_spaces),
    ];
    let run = Sample::beside(&main, &[TWO_SPACES]).check();
    run.expect(0, "format: pass: Rust files read by rustfmt: 1");
}

// It drops each comment, so that a layout may take more from the code than its spaces. It also drops
// braces that say nothing.
#[test]
fn set_4_a_layout_with_no_comments_is_listed_as_looser() {
    let pins = shell_pins();
    let script = "\
#!/bin/bash
# Says where.
if true; then
	echo \"${HOME}\"
	# And no more.
fi
";
    let main = [
        (".tool-versions", &*pins),
        ("AGENTS.md", BATS_LAYERS),
        ("run.sh", script),
    ];
    // shfmt takes either sign.
    for sign in ["=", ":"] {
        let settings = format!("[*]\nminify {sign} true\n");
        let sample = Sample::beside(&main, &[(".editorconfig", &settings)]);
        lay_out(&sample, &SHFMT, &["run.sh"]);
        let script = std::fs::read_to_string(sample.root.join("run.sh")).unwrap();
        assert_eq!(script, "#!/bin/bash\nif true;then\necho \"$HOME\"\nfi\n");
        sample.check().expect(
            0,
            "  ·   .editorconfig sets minify = true, which may be looser than shfmt's own",
        );
    }
}
