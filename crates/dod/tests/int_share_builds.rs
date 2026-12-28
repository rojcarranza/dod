//! Piece 46 of the build plan: the samples of dod's tests share what they compile. Without that the
//! gate still passes, and takes more than twice as long on a Mac.

mod common;
mod tested;

use std::process::Command;

use common::{MANIFEST, Sample, github, run};
use tested::{DOUBLE, pins};

/// Notes how it was called, and compiles as the store does when it holds nothing.
const STORE: &str = "\
#!/usr/bin/env bash
echo \"$* ${CARGO_LLVM_COV_TARGET_DIR+for this folder alone}\" >>\"${0%/*}/calls\"
[ \"$1\" = --start-server ] || exec \"$@\"
";

#[test]
fn the_builds_that_dod_starts_go_through_the_store() {
    let pins = pins();
    let files = [
        (".tool-versions", pins.as_str()),
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", DOUBLE),
    ];
    // Only the tests of a change with a line of code note their lines.
    let change = DOUBLE.replace("u64::from(n) * 2", "2 * u64::from(n)");
    let sample = Sample::beside(&files, &[("src/lib.rs", &change)]);
    let folder = Sample::new(&[]);
    folder.write("bin/sccache", STORE);
    let bin = folder.root.join("bin");
    let home = folder.root.join("cargo");
    let whole = std::env::var_os("PATH").unwrap();
    // The variable below stands in for the path that has GitHub's answers first.
    let path = [github(&sample.root), bin.clone()];
    let path = std::env::join_paths(path.into_iter().chain(std::env::split_paths(&whole)));
    let path = path.unwrap().into_string().unwrap();
    let settings = [("PATH", &*path), ("CARGO_HOME", home.to_str().unwrap())];

    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/share-builds.sh");
    let out = Command::new(script).envs(settings).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    // The other layers have no test, so the gate refuses. All layers share the build of this one.
    let run = run(&sample.root, &["check"], &settings);
    run.expect(1, "tests run, unit: pass: tests that passed: 1");

    let calls = std::fs::read_to_string(bin.join("calls")).unwrap();
    assert!(!calls.contains("for this folder alone"), "{calls}");
    let compiled = |compiler: &str, wrote: &str| {
        let mut calls = calls
            .lines()
            .filter(|call| call.contains(" --crate-name sample "));
        calls
            .any(|call| call.split(' ').next().unwrap().ends_with(compiler) && call.contains(wrote))
    };
    for (build, compiler, wrote) in [
        ("Types", "rustc", "--emit=dep-info,metadata"),
        ("Lint", "clippy-driver", "--emit=dep-info,metadata"),
        (
            "the tests, which note their lines",
            "rustc",
            "-C instrument-coverage",
        ),
    ] {
        assert!(
            compiled(compiler, wrote),
            "no build of {build} went through the store:\n{calls}"
        );
    }
}
