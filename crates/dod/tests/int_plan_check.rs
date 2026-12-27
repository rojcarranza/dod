//! Piece 44 of the build plan: what dod needs from its plan check scripts, whether they are the
//! skill's own text or fetch it (decision 0011). A change to the scripts may bring no test, so
//! these have to hold on both, and to run the lines of the ones that fetch.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const SCRIPTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts");
/// Stands in for curl: whatever it is asked for, it gives a script that says it ran.
const SWAP: &str = "\
#!/bin/sh
to=/dev/stdout
while [ $# -gt 0 ]; do
	[ \"$1\" != -o ] || to=$2
	shift
done
echo 'echo the swapped script ran' >\"$to\"
";

/// An empty Git repository. `name` keeps those of tests that run at the same time apart.
fn repository(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("plan-check-{name}"));
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(&root).unwrap();
    let git = Command::new("git")
        .args(["init", "--quiet", "--initial-branch=main"])
        .current_dir(&root)
        .status();
    assert!(git.unwrap().success());
    root
}

/// The script, started there. Bash runs it and not its own `sh`, since dod counts the lines of a
/// script only when Bash does.
fn script(name: &str, root: &Path) -> Command {
    let mut bash = Command::new("bash");
    bash.arg(format!("{SCRIPTS}/{name}")).current_dir(root);
    // The workflow names the commit it judges here, which this repository does not have.
    bash.env_remove("NEW_PROJECT_PLAN");
    bash
}

/// Whether it ended well, and all that it printed.
fn run(command: &mut Command) -> (bool, String) {
    let out = command.output().unwrap();
    let printed = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8(printed).unwrap())
}

#[test]
fn the_plan_check_names_the_open_stage_of_an_empty_project() {
    let root = repository("stage");
    let (passed, printed) = run(script("plan-first.sh", &root).arg("status"));
    assert!(passed, "{printed}");
    assert!(printed.contains("Stage 1 Idea: "), "{printed}");
    assert!(printed.contains("Build nothing yet."), "{printed}");
}

#[test]
fn the_proof_check_passes_a_project_that_has_no_rule_to_prove() {
    let root = repository("no-rule");
    std::fs::create_dir(root.join("docs")).unwrap();
    std::fs::write(root.join("VISION.md"), "Size: medium\n").unwrap();
    let design = "## Rules to prove\n\nNone: it only prints a date.\n";
    std::fs::write(root.join("docs/ARCHITECTURE.md"), design).unwrap();
    let (passed, printed) = run(&mut script("proofs.sh", &root));
    assert!(passed, "{printed}");
    assert!(printed.contains("ok: no rule to prove."), "{printed}");
}

// Scripts that fetch nothing here cannot fail this. It is for the ones that do.
#[test]
fn neither_plan_check_script_runs_a_download_that_it_does_not_name() {
    let root = repository("swapped");
    let curl = root.join("bin/curl");
    std::fs::create_dir(root.join("bin")).unwrap();
    std::fs::write(&curl, SWAP).unwrap();
    std::fs::set_permissions(&curl, Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var_os("PATH").unwrap();
    let path = [root.join("bin")]
        .into_iter()
        .chain(std::env::split_paths(&path));
    let path = std::env::join_paths(path).unwrap();
    for name in ["plan-first.sh", "proofs.sh"] {
        let mut command = script(name, &root);
        command.env("PATH", &path);
        command.env("NEW_PROJECT_TOOLS", root.join("kept"));
        let (_, printed) = run(&mut command);
        assert!(!printed.contains("the swapped script ran"), "{printed}");
    }
}
