//! Piece 47 of the build plan: `scripts/rustc-from-store.sh`, which stands between cargo and rustc
//! on GitHub's computers, and `scripts/share-builds.sh`, which puts it there.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scripts/rustc-from-store.sh"
);

/// A folder with the package `one` of a registry.
fn registry(name: &str, code: &str) -> (PathBuf, PathBuf) {
    // Of its own, since a second run of the test may go on beside it.
    let root = format!("share-builds-{name}-{}", std::process::id());
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(root);
    let source = root.join("registry/src/index/one-1.0.0/src/lib.rs");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, code).unwrap();
    (root, source)
}

/// Compiles the package in a folder of its own, as cargo asks for it.
fn build(
    root: &Path,
    project: &str,
    rustc: &str,
    more: &[&str],
    set: &[(&str, &str)],
) -> (PathBuf, Output) {
    let folder = root.join(project).join("target/debug/build/one/4eef/out");
    std::fs::create_dir_all(&folder).unwrap();
    let out = Command::new(SCRIPT)
        .env("STORE", SCRIPT)
        .env("OUT_DIR", &folder)
        .envs(set.iter().copied())
        .args([rustc, "--crate-name", "one", "--edition=2024"])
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
    let (root, source) = registry("once", "pub fn one() {}\n");
    let (first, out) = build(&root, "first", "rustc", &[], &[]);
    assert!(out.status.success(), "{out:?}");

    // No package of a registry changes, so this shows which builds still read it.
    std::fs::write(&source, "no code").unwrap();
    let (second, out) = build(&root, "second", "rustc", &[], &[]);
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

    let coverage = ["-C", "instrument-coverage"];
    let bootstrap = [("RUSTC_BOOTSTRAP", "1")];
    for (more, set) in [(&coverage[..], &[][..]), (&[], &bootstrap)] {
        let (_, out) = build(&root, "third", "rustc", more, set);
        assert!(!out.status.success(), "{more:?} {set:?}: {out:?}");
    }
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

/// Before it compiles for the project `first`, has the project `second` compile the same.
const SLOW: &str = "\
#!/usr/bin/env bash
if [[ $OUT_DIR = */first/* ]]; then
	OUT_DIR=${OUT_DIR/first/second} \"$STORE\" \"$0\" \"${@/first/second}\" || exit
fi
exec rustc \"$@\"
";

// A package may hold the folder that it was built in. rustc takes no package that was built against
// another copy than the one it finds, so two builds at once may not each keep their own.
#[test]
fn two_builds_at_once_end_with_the_same_copy() {
    let code = "pub const BUILT_IN: &str = env!(\"OUT_DIR\");\n";
    let (root, _) = registry("race", code);
    let slow = root.join("slow");
    std::fs::write(&slow, SLOW).unwrap();
    std::fs::set_permissions(&slow, PermissionsExt::from_mode(0o755)).unwrap();
    let second = root.join("second/target/debug/build/one/4eef/out");
    std::fs::create_dir_all(&second).unwrap();
    let (first, out) = build(&root, "first", slow.to_str().unwrap(), &[], &[]);
    assert!(out.status.success(), "{out:?}");
    let [first, second] =
        [first, second].map(|folder| std::fs::read(folder.join("libone-4eef.rmeta")).unwrap());
    assert!(first == second, "each kept its own copy");
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn after_share_builds_every_cargo_of_the_account_takes_what_another_compiled() {
    let (home, source) = registry("cargo", "pub fn one() {}\n");
    let package = source.parent().unwrap().parent().unwrap();
    let manifest = |name: &str, more: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nedition = \"2024\"\n{more}")
    };
    std::fs::write(package.join("Cargo.toml"), manifest("one", "")).unwrap();
    let script = package.join("build.rs");
    std::fs::write(&script, "fn main() {}\n").unwrap();
    let of_the_account = |program: &str| {
        let mut command = Command::new(program);
        // The gate that runs this test sets its own, and these come before cargo's file.
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if ["CARGO", "RUSTC", "RUSTFLAGS"]
                .iter()
                .any(|set| text.starts_with(set))
            {
                command.env_remove(&name);
            }
        }
        command.env("CARGO_HOME", &home);
        command
    };
    let share = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/share-builds.sh");
    let out = of_the_account(share).output().unwrap();
    assert!(out.status.success(), "{out:?}");

    for project in ["first", "second"] {
        let root = home.join(project);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "pub use one::one;\n").unwrap();
        let needs = format!("[dependencies]\none = {{ path = {package:?} }}\n[workspace]\n");
        std::fs::write(root.join("Cargo.toml"), manifest(project, &needs)).unwrap();
        let out = of_the_account("cargo")
            .args(["build", "--offline"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{project}: {out:?}");
        // So the second project builds only with what the first one compiled.
        for file in [&source, &script] {
            std::fs::write(file, "no code").unwrap();
        }
    }
    std::fs::remove_dir_all(home).ok();
}
