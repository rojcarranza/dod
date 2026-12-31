//! Piece 84 of the build plan: a project moves its code to another layout in one change (SET-3,
//! CHG-2, docs/decisions/0016-another-layout.md). Each sample lays its code out with the formatter
//! itself, as a project does. The cheats are the easiest ways found to have the change's own code
//! judged by the settings that the change brings (TST-3).

mod asks;
mod common;
mod gate;
mod models;
mod scripts;
mod shell_tools;
mod tested;

use std::process::Command;

use common::*;
use gate::gate;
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
const NO_CHANGED_LINE: &str =
    "coverage: does not apply: the change adds no line of code in Rust or Shell";

/// The files of a sample, laid out as its own settings ask.
fn lay_out(sample: &Sample, formatter: &[&str], files: &[&str]) {
    let mut run = Command::new(formatter[0]);
    run.current_dir(&sample.root).args(&formatter[1..]);
    let out = run.args(files).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    sample.commit(&[]);
}

const RUSTFMT: [&str; 3] = ["rustfmt", "--edition", "2024"];
const SHFMT: [&str; 2] = ["shfmt", "-w"];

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
    let lib = format!("pub mod untested;\n\n{DOUBLE}");
    let main = [("src/lib.rs", &*lib), ("src/untested.rs", UNTESTED)];
    let sample = tested_beside(&main, &[TWO_SPACES]);
    let tests = [
        "tests/e2e_double.rs",
        "tests/fuzz_double.rs",
        "tests/int_double.rs",
    ];
    // rustfmt lays the module out with the file that names it.
    lay_out(&sample, &RUSTFMT, &[&["src/lib.rs"][..], &tests].concat());
    let changed = sample.git(&["diff", "--name-only", "main", "--", "src"]);
    assert_eq!(changed, "src/lib.rs\nsrc/untested.rs\n");
    gate(&sample).expect(0, NO_CHANGED_LINE);
}

// One of the scripts moves to another folder too, so its place on main tells what it was.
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
    let sample = scripts_beside(&[("lib/sum.bash", untested)], &[SHELL_TWO_SPACES]);
    std::fs::create_dir(sample.root.join("lib/more")).unwrap();
    sample.git(&["mv", "lib/sum.bash", "lib/more/sum.bash"]);
    let scripts = sample.git(&["ls-files", "*.sh", "*.bash", "*.bats"]);
    lay_out(&sample, &SHFMT, &scripts.lines().collect::<Vec<_>>());
    let moved = sample.git(&["diff", "--name-status", "main", "--", "lib"]);
    assert!(
        moved.contains("\tlib/sum.bash\tlib/more/sum.bash"),
        "{moved}"
    );
    gate(&sample).expect(0, NO_CHANGED_LINE);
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

// Main's rustfmt judges the edited file, and follows its `mod` line to the one that only moved.
#[test]
fn r2_a_line_of_its_own_that_both_layouts_take_does_not_stop_a_move() {
    let pin = format!("rust {}\n", installed());
    let main = [
        ("Cargo.toml", MANIFEST),
        (".tool-versions", &*pin),
        ("src/lib.rs", "pub mod untested;\n"),
        ("src/untested.rs", UNTESTED),
    ];
    let edited = ("src/lib.rs", "//! Numbers.\n\npub mod untested;\n");
    let sample = Sample::beside(&main, &[TWO_SPACES, edited]);
    lay_out(&sample, &RUSTFMT, &["src/lib.rs"]);
    let changed = sample.git(&["diff", "--name-only", "main", "--", "src"]);
    assert_eq!(changed, "src/lib.rs\nsrc/untested.rs\n");
    let run = sample.check();
    run.expect(0, "format: pass: Rust files read by rustfmt: 2");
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

// It drops each comment, so that a layout may take more from the code than its spaces.
#[test]
fn set_4_a_layout_with_no_comments_is_listed_as_looser() {
    let pins = shell_pins();
    let main = [
        (".tool-versions", &*pins),
        ("AGENTS.md", BATS_LAYERS),
        ("run.sh", "#!/bin/bash\n# Says one.\necho one\n"),
    ];
    let sample = Sample::beside(&main, &[(".editorconfig", "[*]\nminify = true\n")]);
    lay_out(&sample, &SHFMT, &["run.sh"]);
    let script = std::fs::read_to_string(sample.root.join("run.sh")).unwrap();
    assert_eq!(script, "#!/bin/bash\necho one\n");
    sample.check().expect(
        0,
        "  ·   .editorconfig sets minify = true, which may be looser than shfmt's own",
    );
}
