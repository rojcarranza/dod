//! Piece 47 of the build plan: `scripts/rustc-from-store.sh`, which stands between cargo and rustc
//! on GitHub's computers.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scripts/rustc-from-store.sh"
);

/// Compiles the package `one` of a registry in a folder of its own, as cargo asks for it.
fn build(root: &Path, project: &str, more: &[&str]) -> (PathBuf, Output) {
    let folder = root.join(project).join("target/debug/build/one/4eef/out");
    std::fs::create_dir_all(&folder).unwrap();
    let out = Command::new(SCRIPT)
        .args(["rustc", "--crate-name", "one", "--edition=2024"])
        .arg(root.join("registry/src/index/one-1.0.0/src/lib.rs"))
        .args(["--error-format=json", "--json=artifacts"])
        .args(["--crate-type", "lib", "--emit=dep-info,metadata"])
        .args(["-C", "metadata=5ca1", "-C", "extra-filename=-4eef"])
        .arg("--out-dir")
        .arg(&folder)
        .args(more)
        .output()
        .unwrap();
    (folder, out)
}

#[test]
fn a_package_of_a_registry_is_compiled_once_and_again_only_for_another_call() {
    // Of its own, since a second run of the test may go on beside it.
    let root = format!("share-builds-{}", std::process::id());
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(root);
    let source = root.join("registry/src/index/one-1.0.0/src/lib.rs");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "pub fn one() {}\n").unwrap();
    let (first, out) = build(&root, "first", &[]);
    assert!(out.status.success(), "{out:?}");

    // No package of a registry changes, so this shows which builds still read it.
    std::fs::write(&source, "no code").unwrap();
    let (second, out) = build(&root, "second", &[]);
    assert!(out.status.success(), "{out:?}");
    let read = |folder: &Path, file| std::fs::read(folder.join(file)).unwrap();
    assert_eq!(
        read(&second, "libone-4eef.rmeta"),
        read(&first, "libone-4eef.rmeta")
    );
    // cargo waits for the names of the files, and reads the list of what they came from.
    let list = String::from_utf8(read(&second, "one-4eef.d")).unwrap();
    let printed = String::from_utf8(out.stderr).unwrap();
    for text in [&list, &printed] {
        assert!(text.contains(second.to_str().unwrap()), "{text}");
        assert!(!text.contains(first.to_str().unwrap()), "{text}");
    }

    // Tests note the lines that they reach, and lints do not.
    let (_, out) = build(&root, "third", &["-C", "instrument-coverage"]);
    assert!(!out.status.success(), "{out:?}");
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn a_call_that_compiles_no_package_of_a_registry_goes_to_rustc() {
    let asked = |program: &str, arguments: &[&str]| {
        let out = Command::new(program).args(arguments).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        out.stdout
    };
    assert_eq!(
        asked(SCRIPT, &["rustc", "--version"]),
        asked("rustc", &["--version"])
    );
}
