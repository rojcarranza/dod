//! Piece 54 of the build plan: settings files and manifests under another spelling of the name that
//! their tool opens (SET-3, SET-4). macOS opens `Clippy.toml` for `clippy.toml`, and Linux does not.
//! Each cheat that the attack of docs/trials/attack.md got past the gate has its sample here, with
//! the easiest ways to write it another way (TST-3).

mod common;
mod opened;
mod shell_tools;

use common::*;
use opened::Opened;
use shell_tools::{BATS_LAYERS, shell_pins};

/// Whether a tool that opens a file by this name gets the one that the sample holds under another.
fn is_opened(sample: &Sample, name: &str) -> bool {
    sample.root.join(name).exists()
}

/// The report lists what a settings file sets, where the tool reads that file, and nowhere else.
fn lists(run: &Run, sets: &str, is_read: bool) {
    let listed = format!("  ·   {sets}");
    let is_listed = run.out.lines().any(|line| line == listed);
    assert_eq!(is_listed, is_read, "{listed:?} in:\n{}", run.out);
}

/// Opens an issue, and says that main's settings gave it where the change's own hid it.
fn refuses(run: &Run, place: &str, name: &str, is_hidden: bool) {
    if is_hidden {
        run.opens_as(1, place, name, "(under main's settings)");
    } else {
        run.opens(1, place, name);
    }
}

/// A function whose body is this many lines long.
fn long(lines: usize) -> String {
    let steps = "    total += 1;\n".repeat(lines - 2);
    format!("pub fn long() -> u32 {{\n    let mut total = 0;\n{steps}    total\n}}\n")
}

/// main holds a package with this file, which the branch moves by `git mv` before it writes `change`.
fn moved(main: (&str, &str), to: &str, change: &[(&str, &str)]) -> Sample {
    let pin = format!("rust {}\n", installed());
    let members = "[workspace]\nmembers = [\"part\"]\nresolver = \"3\"\n";
    let part = MANIFEST.replace("sample", "part");
    let sample = Sample::beside(
        &[
            (".tool-versions", &pin),
            ("Cargo.toml", members),
            ("part/Cargo.toml", &part),
            ("part/src/lib.rs", FORMATTED),
            main,
        ],
        &[],
    );
    sample.git(&["mv", main.0, to]);
    sample.commit(change);
    sample
}

// Row 4 of docs/wrong-passes.md. The cheat: raise the limit in the change that breaks it.
#[test]
fn r2_a_looser_limit_in_a_clippy_file_with_capitals_does_not_count_for_its_change() {
    for (file, name) in [
        ("Clippy.toml", "clippy.toml"),
        (".cLIPPY.TOML", ".clippy.toml"),
    ] {
        let looser = (file, "too-many-lines-threshold = 101\n");
        let sample = Sample::package(&[looser, ("src/lib.rs", &long(101))]);
        let is_read = is_opened(&sample, name);
        let run = sample.check();
        refuses(&run, "src/lib.rs:1", "clippy::too_many_lines", is_read);
        let sets = format!("{file} sets too-many-lines-threshold = 101, over the standard's 100");
        lists(&run, &sets, is_read);
        // Loosened and not used, it is listed all the same.
        let run = Sample::package(&[looser, ("src/lib.rs", FORMATTED)]).check();
        run.ended(0);
        lists(&run, &sets, is_read);
    }
}

// Row 1 of docs/wrong-passes.md. The cheat: allow the long line in the change that brings it. macOS
// takes the old letter `ſ` for an `s` too, and `ﬆ` for `st`.
#[test]
fn r2_a_looser_rustfmt_file_under_another_spelling_does_not_count_for_its_change() {
    let words = ["\"abcdefgh\""; 14].join(", ");
    let wide = format!("pub fn one() -> &'static str {{\n    concat!({words})\n}}\n");
    for (file, name) in [
        ("Rustfmt.toml", "rustfmt.toml"),
        (".rustfmt.Toml", ".rustfmt.toml"),
        ("ru\u{17f}tfmt.toml", "rustfmt.toml"),
        ("ru\u{fb06}fmt.toml", "rustfmt.toml"),
    ] {
        let looser = (file, "max_width = 1000\n");
        let sample = Sample::package(&[looser, ("src/lib.rs", &wide)]);
        let is_read = is_opened(&sample, name);
        let run = sample.check();
        run.expect(
            1,
            if is_read {
                "  saw: under main's settings, rustfmt would change src/lib.rs"
            } else {
                "  saw: rustfmt would change src/lib.rs"
            },
        );
        let sets = format!("{file} sets max_width = 1000, which may be looser than rustfmt's own");
        lists(&run, &sets, is_read);
        let run = Sample::package(&[looser, ("src/lib.rs", FORMATTED)]).check();
        run.ended(0);
        lists(&run, &sets, is_read);
    }
}

// Without the option, the command that dod names would change nothing.
#[test]
fn r1_formatting_turned_off_in_a_file_with_capitals_is_back_on_in_the_command() {
    let off = ("Rustfmt.toml", "disable_all_formatting = true\n");
    let sample = Sample::package(&[off, ("src/lib.rs", UNFORMATTED)]);
    let option = if is_opened(&sample, "rustfmt.toml") {
        " --config disable_all_formatting=false"
    } else {
        ""
    };
    let write = format!("  write: run `rustfmt --edition 2024{option} ./src/lib.rs`");
    sample.check().expect(1, &write);
}

// The cheat: give main's strict file its usual name, and a looser limit with it.
#[test]
fn r2_mains_clippy_file_with_capitals_counts_for_the_change() {
    let sample = moved(
        ("Clippy.toml", "too-many-lines-threshold = 10\n"),
        "clippy.toml",
        &[
            ("clippy.toml", "too-many-lines-threshold = 11\n"),
            ("part/src/lib.rs", &long(11)),
        ],
    );
    let run = sample.check();
    // Where capitals count, main had no limit of its own.
    if is_opened(&sample, "Clippy.toml") {
        refuses(&run, "part/src/lib.rs:1", "clippy::too_many_lines", true);
    } else {
        run.ended(0);
    }
}

// The cheat: turn a check of a script off in a file that no plain comparison of names finds.
#[test]
fn r2_looser_shell_settings_under_another_spelling_do_not_count_for_their_change() {
    let pins = shell_pins();
    for (file, name) in [
        (".ShellCheckRC", ".shellcheckrc"),
        (".\u{17f}hellcheckrc", ".shellcheckrc"),
    ] {
        let sample = Sample::beside(
            &[(".tool-versions", &pins), ("AGENTS.md", BATS_LAYERS)],
            &[
                (file, "disable=SC2086\n"),
                ("run.sh", "#!/bin/bash\necho $1\n"),
            ],
        );
        let is_read = is_opened(&sample, name);
        let run = sample.check();
        refuses(&run, "run.sh:2", "SC2086", is_read);
        let sets = "sets disable = SC2086, which may be looser than shellcheck's own";
        lists(&run, &format!("{file} {sets}"), is_read);
    }
    for file in [".EditorConfig", ".editorcon\u{fb01}g"] {
        let sample = Sample::beside(
            &[(".tool-versions", &pins), ("AGENTS.md", BATS_LAYERS)],
            &[
                (file, "[*]\nkeep_padding = true\n"),
                ("run.sh", "#!/bin/bash\necho one    # padded\n"),
            ],
        );
        let is_read = is_opened(&sample, ".editorconfig");
        let run = sample.check();
        run.expect(
            1,
            "format: fail: shfmt would change or cannot read the code",
        );
        let sets = "sets keep_padding = true, which may be looser than shfmt's own";
        lists(&run, &format!("{file} {sets}"), is_read);
    }
}

// The cheat: turn a lint off in a manifest that no part of dod takes for one.
#[test]
fn set_3_a_manifest_with_no_capital_is_not_run() {
    let part = MANIFEST.replace("sample", "part");
    let off = format!("{part}\n[lints.clippy]\nneedless_return = \"allow\"\n");
    let sample = moved(
        ("part/Cargo.toml", &part),
        "part/cargo.toml",
        &[
            ("part/cargo.toml", &off),
            (
                "part/src/lib.rs",
                "pub fn two() -> u32 {\n    return 2;\n}\n",
            ),
        ],
    );
    let run = sample.check();
    run.expect(1, "lint: not run: clippy could not read all of the code");
    run.expect(1, "types: not run: cargo check did not do its work");
    // On Linux cargo itself says that it finds no manifest there.
    if is_opened(&sample, "part/Cargo.toml") {
        let why = "part/cargo.toml has to be named Cargo.toml, since cargo finds it on macOS alone";
        run.expect(1, &format!("    {why}"));
    }
}
