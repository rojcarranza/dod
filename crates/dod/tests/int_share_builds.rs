//! Piece 47 of the build plan: `scripts/share-builds.sh`, which the gate runs on GitHub's computers.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// Notes the crate that it was asked for, and compiles it as the store does when it holds nothing.
const STORE: &str = "\
#!/usr/bin/env bash
echo \"$*${SCCACHE_CACHE_PROC_MACROS:+ and keeps macros}\" >>\"${0%/*}/calls\"
[ \"$1\" = --start-server ] || exec \"$@\"
";

#[test]
fn cargo_asks_the_store_once_the_script_ran() {
    // Of its own, since a second run of the test may go on beside it.
    let folder = format!("share-builds-{}", std::process::id());
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    std::fs::remove_dir_all(&folder).ok();
    let package = folder.join("package");
    std::fs::create_dir_all(package.join("src")).unwrap();
    std::fs::write(
        package.join("Cargo.toml"),
        "[package]\nname = \"stored\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(package.join("src/lib.rs"), "").unwrap();
    let store = folder.join("sccache");
    std::fs::write(&store, STORE).unwrap();
    std::fs::set_permissions(&store, PermissionsExt::from_mode(0o755)).unwrap();

    let path = std::env::var_os("PATH").unwrap();
    let path = std::iter::once(folder.clone()).chain(std::env::split_paths(&path));
    let path = std::env::join_paths(path).unwrap();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/share-builds.sh");
    for (program, arguments) in [(script, &[][..]), ("cargo", &["check", "--offline"])] {
        let out = Command::new(program)
            .args(arguments)
            .current_dir(&package)
            .env("PATH", &path)
            .env("CARGO_HOME", folder.join("home"))
            .env("CARGO_TARGET_DIR", folder.join("target"))
            // The gate's own test run sets one, which would stand before the file's.
            .env_remove("RUSTC_WRAPPER")
            .output()
            .unwrap();
        assert!(out.status.success(), "{program}: {out:?}");
    }
    let calls = std::fs::read_to_string(folder.join("calls")).unwrap();
    assert!(calls.starts_with("--start-server\n"), "{calls}");
    let mut builds = calls
        .lines()
        .filter(|call| call.contains(" --crate-name stored "));
    let build = builds.next().expect("a build that asked the store");
    // Without it the store passes over each macro package, and every sample compiles those again.
    assert!(build.ends_with(" and keeps macros"), "{build}");
    std::fs::remove_dir_all(folder).ok();
}
