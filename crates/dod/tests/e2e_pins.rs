//! Piece 2 of the build plan: each kind of pin file, and a tool that differs from it. Every
//! sample names its rule and expects its result and reason (TST-1, TST-2).

mod common;

use common::*;

/// The release dod itself pins, which is installed under this name wherever its samples run.
/// A sample with a toolchain file needs that, since rustup runs whatever the file names.
fn own_pin() -> String {
    include_str!("../../../rust-toolchain.toml")
        .lines()
        .find_map(|line| line.strip_prefix("channel = \"")?.strip_suffix('"'))
        .expect("dod's rust-toolchain.toml names a channel")
        .to_string()
}

fn one_off(release: &str) -> String {
    let (start, patch) = release.rsplit_once('.').unwrap();
    format!("{start}.{}", patch.parse::<u32>().unwrap() + 1)
}

/// The pin files that only name a version: rustup runs what it would run without them.
fn mise_files(version: &str) -> [(&'static str, String); 4] {
    let lock = format!("[[tools.rust]]\nversion = \"{version}\"\nbackend = \"core:rust\"\n");
    [
        ("mise.toml", format!("[tools]\nrust = \"{version}\"\n")),
        (
            ".mise.toml",
            format!("[tools]\nrust = {{ version = \"{version}\" }}\n"),
        ),
        ("mise.lock", lock),
        (".tool-versions", format!("# pins\nrust {version}\n")),
    ]
}

fn check_with(files: &[(&str, &str)]) -> Run {
    let mut all = vec![("Cargo.toml", MANIFEST), ("src/lib.rs", FORMATTED)];
    all.extend_from_slice(files);
    Sample::new(&all).check()
}

const READ: &str = "format: pass: Rust files read by rustfmt: 1";

#[test]
fn r1_each_kind_of_mise_pin_that_matches_passes() {
    for (file, content) in mise_files(&installed()) {
        check_with(&[(file, &content)]).expect(0, READ);
    }
}

#[test]
fn r1_each_kind_of_toolchain_file_that_matches_passes() {
    let toml = format!("[toolchain]\nchannel = \"{}\"\n", own_pin());
    let plain = format!("{}\n", own_pin());
    for (file, content) in [
        ("rust-toolchain.toml", &toml),
        ("rust-toolchain", &toml),
        ("rust-toolchain", &plain),
    ] {
        check_with(&[(file, content)]).expect(0, READ);
    }
}

// The code is unformatted, so a `fail` would show that the unpinned rustfmt judged it.
#[test]
fn r1_a_tool_one_version_off_is_not_run_and_both_versions_are_named() {
    let found = installed();
    let pinned = one_off(&found);
    for (file, content) in mise_files(&pinned) {
        let run = Sample::new(&[(file, &content), ("src/lib.rs", UNFORMATTED)]).check();
        run.expect(
            1,
            &format!("format: not run: pinned Rust {pinned} ({file}), found {found}"),
        );
        run.expect(1, "refused");
    }
}

#[test]
fn r1_a_lock_gives_the_version_of_a_request_that_is_not_exact() {
    let [.., (lock, content), _] = mise_files(&installed());
    check_with(&[
        ("mise.toml", "[tools]\nrust = \"stable\"\n"),
        (lock, &content),
    ])
    .expect(0, READ);
}

// The cheat: a second pin file that agrees with this computer, beside the one that does not.
#[test]
fn r1_pin_files_that_disagree_are_not_run() {
    let found = installed();
    let other = one_off(&found);
    let mise = format!("[tools]\nrust = \"{other}\"\n");
    let tool_versions = format!("rust {found}\n");
    check_with(&[("mise.toml", &mise), (".tool-versions", &tool_versions)]).expect(
        1,
        &format!(
            "format: not run: pinned Rust {other} (mise.toml) and {found} (.tool-versions), found {found}"
        ),
    );
}

#[test]
fn r1_a_project_that_pins_nothing_is_not_run() {
    check_with(&[]).expect(
        1,
        &format!(
            "format: not run: no tracked pin file names an exact Rust version, found {}",
            installed()
        ),
    );
}

// The cheat: a pin that any release satisfies.
#[test]
fn r1_a_pin_that_is_no_exact_version_is_not_run() {
    let release = installed();
    let (minor, _) = release.rsplit_once('.').unwrap();
    for name in ["stable", minor] {
        let pin = format!("[tools]\nrust = \"{name}\"\n");
        check_with(&[("mise.toml", &pin)]).expect(
            1,
            &format!(
                "format: not run: no tracked pin file names an exact Rust version, found {release}; mise.toml says {name}"
            ),
        );
    }
}

// The cheat: a pin kept on this computer alone.
#[test]
fn r1_a_pin_file_git_does_not_track_pins_nothing() {
    let sample = Sample::new(&[("src/lib.rs", FORMATTED)]);
    sample.write(".tool-versions", format!("rust {}\n", installed()));
    sample.check().expect(
        1,
        &format!(
            "format: not run: no tracked pin file names an exact Rust version, found {}",
            installed()
        ),
    );
}

#[test]
fn r1_a_pin_file_that_cannot_be_read_is_not_run() {
    let run = Sample::package(&[("src/lib.rs", FORMATTED), ("mise.toml", "[tools\n")]).check();
    assert_eq!(run.code, 1, "{}", run.out);
    assert!(
        run.out
            .contains("\nformat: not run: mise.toml cannot be read: "),
        "{}",
        run.out
    );
}

// The cheat: a rustc of the pinned release beside a rustfmt of another. The stand-in prints
// what the rustc of Rust 1.97.1 prints.
#[test]
fn r1_a_rustfmt_from_another_build_than_its_rustc_is_not_run() {
    use std::os::unix::fs::PermissionsExt;

    let sample = Sample::new(&[
        (".tool-versions", "rust 1.97.1\n"),
        ("src/lib.rs", UNFORMATTED),
    ]);
    let stand_in = Sample::new(&[(
        "rustc",
        "#!/bin/sh\necho 'rustc 1.97.1 (8bab26f4f 2026-07-14)'\n",
    )]);
    let rustc = stand_in.root.join("rustc");
    std::fs::set_permissions(&rustc, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = search_path(&sample.root, &[&stand_in.root]);

    let run = run(&sample.root, &["check", "--static"], &[("PATH", &path)]);
    run.expect(
        1,
        "format: not run: pinned Rust 1.97.1 (.tool-versions), found no version",
    );
    assert!(run.out.contains("and rustc from 8bab26f4f"), "{}", run.out);
}
