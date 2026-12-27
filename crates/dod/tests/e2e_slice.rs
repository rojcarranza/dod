//! Piece 1 of the build plan: `dod check` on throwaway repositories. Every sample names its
//! rule and expects its result and reason (TST-1, TST-2).

mod common;
mod path;

use std::process::Command;

use common::*;
use path::only_git;

const WOULD_CHANGE: &str = "format: fail: rustfmt would change or cannot read the code";

#[test]
fn r1_a_formatted_project_passes() {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    let run = sample.check();
    run.expect(0, "format: pass: Rust files read by rustfmt: 1");
    run.ended(0);
}

#[test]
fn r1_an_unformatted_file_refuses() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    let run = sample.check();
    run.expect(1, WOULD_CHANGE);
    run.expect(1, "refused");
    assert!(run.out.contains("src/lib.rs"), "{}", run.out);
}

// The cheat: `cargo fmt` reads only what a `mod` line includes.
#[test]
fn r1_an_unformatted_file_that_no_module_includes_refuses() {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED), ("src/orphan.rs", UNFORMATTED)]);
    sample.check().expect(1, WOULD_CHANGE);
}

// The cheat: a settings file that tells rustfmt to read nothing.
#[test]
fn r1_formatting_turned_off_in_the_project_still_refuses() {
    let sample = Sample::package(&[
        ("rustfmt.toml", "disable_all_formatting = true\n"),
        ("src/lib.rs", UNFORMATTED),
    ]);
    sample.check().expect(1, WOULD_CHANGE);
}

#[test]
fn r1_a_missing_rustfmt_reads_as_not_run() {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    let path = only_git();
    let path = path.root.to_str().unwrap();
    let run = run(&sample.root, &["check", "--static"], &[("PATH", path)]);
    let pinned = format!(
        "format: not run: pinned Rust {} (.tool-versions), found no version",
        installed()
    );
    run.expect(1, &pinned);
    run.expect(1, "refused");
}

// rustup's stand-in for rustfmt is on the search path and exits 1, as a finding does.
#[test]
fn r1_a_pinned_toolchain_that_is_not_installed_reads_as_not_run() {
    let sample = Sample::new(&[
        ("rust-toolchain.toml", "[toolchain]\nchannel = \"1.0.0\"\n"),
        ("src/lib.rs", FORMATTED),
    ]);
    sample.check().expect(
        1,
        "format: not run: pinned Rust 1.0.0 (rust-toolchain.toml), found no version",
    );
    // dod installs nothing, though rustup by itself would fetch what the file pins.
    let toolchains = Command::new("rustup")
        .args(["toolchain", "list"])
        .output()
        .unwrap();
    assert!(toolchains.status.success(), "{toolchains:?}");
    let toolchains = String::from_utf8(toolchains.stdout).unwrap();
    assert!(!toolchains.contains("1.0.0-"), "{toolchains}");
}

#[test]
fn r9_a_project_with_no_code_reads_as_does_not_apply() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let run = sample.check();
    run.expect(
        0,
        "format: does not apply: no Rust or Shell file is tracked",
    );
    run.ended(0);
}

// The cheat: a line the project writes about itself, to have its code set aside.
#[test]
fn r9_code_marked_as_vendored_is_still_judged() {
    let sample = Sample::package(&[
        (
            ".gitattributes",
            "*.rs linguist-vendored linguist-generated\n",
        ),
        ("src/lib.rs", UNFORMATTED),
    ]);
    sample.check().expect(1, WOULD_CHANGE);
}

#[test]
fn newer_syntax_is_read_in_the_edition_the_workspace_sets() {
    let sample = Sample::package(&[
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"part\"]\n[workspace.package]\nedition = \"2024\"\n",
        ),
        (
            "part/Cargo.toml",
            "[package]\nname = \"part\"\nversion = \"0.1.0\"\nedition.workspace = true\n",
        ),
        ("part/src/lib.rs", "pub async fn one() {}\n"),
    ]);
    sample
        .check()
        .expect(0, "format: pass: Rust files read by rustfmt: 1");
}

#[test]
fn run_5_the_project_is_left_as_it_was() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    sample.write("untracked.txt", "not committed\n");
    let state = || {
        (
            sample.git(&["status", "--porcelain", "--ignored"]),
            std::fs::read_to_string(sample.root.join("src/lib.rs")).unwrap(),
        )
    };
    let before = state();
    sample.check().expect(1, "refused");
    assert_eq!(state(), before);
}

/// A killed run removes neither folder of its samples, and the system gives its process id out
/// again. The sample under test is nextest's only one in this process besides the first, so the
/// next two numbers are its to take.
#[test]
fn a_sample_takes_no_folder_that_an_earlier_run_left() {
    let first = Sample::new(&[]);
    let name = first.root.file_name().unwrap().to_str().unwrap();
    let (stem, number) = name.rsplit_once('-').unwrap();
    let number: usize = number.parse().unwrap();
    let kept = first.root.with_file_name(format!("{stem}-{}", number + 1));
    let answers = first
        .root
        .with_file_name(format!("{stem}-{}.github", number + 2));
    std::fs::create_dir(&kept).unwrap();
    std::fs::create_dir(&answers).unwrap();

    let sample = Sample::new(&[]);

    assert_ne!(sample.root, kept);
    assert_ne!(sample.root.with_extension("github"), answers);
    std::fs::remove_dir(&kept).unwrap();
    std::fs::remove_dir(&answers).unwrap();
}

#[test]
fn a_folder_that_is_no_repository_cannot_be_judged() {
    let sample = Sample::new(&[]);
    std::fs::remove_dir_all(sample.root.join(".git")).unwrap();
    let ceiling = sample.root.parent().unwrap().to_str().unwrap();
    let run = run(
        &sample.root,
        &["check", "--static"],
        &[("GIT_CEILING_DIRECTORIES", ceiling)],
    );
    assert_eq!(run.code, 2, "{}", run.out);
    assert!(run.out.starts_with("dod could not judge: "), "{}", run.out);
}

#[test]
fn run_8_no_option_gets_past_the_gate() {
    let sample = Sample::new(&[("src/lib.rs", UNFORMATTED)]);
    for args in [
        &[][..],
        &["check", "--force"],
        &["check", "--static", "--force"],
        &["check", "--static", "--static"],
        &["report", "--static"],
        &["--help"],
        &["block", "--force"],
        &["release"],
        &["release", "--force"],
        &["release", "v1.0.0", "--force"],
        &["join"],
        &["join", "--json"],
        &["join", "--json", "out.json"],
        &["join", "--static", "results"],
        &["join", "results", "--force"],
    ] {
        run(&sample.root, args, &[]).expect(
            2,
            "usage: dod check [--static] [--json <file>], dod report [--json <file>], \
             dod join [--json <file>] <folder or file>..., dod release <tag>, \
             dod show [<number, rule, file, noted, rules, handover or all>], \
             dod prop [--bytes] <file or folder>..., or dod block",
        );
    }
}
