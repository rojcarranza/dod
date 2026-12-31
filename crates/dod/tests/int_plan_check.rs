//! Piece 44 of the build plan: what dod needs from its plan check scripts, whether they are the
//! skill's own text or fetch it (decision 0011). A change to the scripts may bring no test, so
//! these have to hold on both, and to run the lines of the ones that fetch.
//!
//! Piece 75: the case scripts of `proofs/cases/`, which the proof check runs side by side.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{File, Permissions};
use std::ops::Deref;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const SCRIPTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts");
const CASES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../proofs/cases");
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
/// Stands in for rustup: it notes the folder it was called in and what it was asked.
const NOTES: &str = "\
#!/bin/sh
echo \"$(pwd -P): $*\" >>\"$(dirname \"$0\")/calls\"
";

/// Stands in for cargo: it notes the folder that it was given for its programs, and says what cargo
/// says of a replay that passed.
const REPLAYED: &str = "\
#!/bin/sh
cd \"$CARGO_TARGET_DIR\" && pwd -P >>\"$(dirname \"$0\")/calls\"
echo '1 passed'
";
/// How long a case script may take. The first ones wait here while cargo compiles, on a busy computer.
const PATIENCE: Duration = Duration::from_secs(120);

/// The folder of one test. It goes with the test.
struct Folder(PathBuf);

impl Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// An empty Git repository. `name` keeps those of tests that run at the same time apart.
fn repository(name: &str) -> Folder {
    // Two runs of the tests may share the folder of cargo.
    let name = format!("plan-check-{name}-{}", std::process::id());
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(&root).unwrap();
    let git = Command::new("git")
        .args(["init", "--quiet", "--initial-branch=main"])
        .current_dir(&root)
        .status();
    assert!(git.unwrap().success());
    Folder(root)
}

/// The script, started there. Bash runs it and not its own `sh`, since dod counts the lines of a
/// script only when Bash does.
fn script(name: &str, root: &Path) -> Command {
    let mut bash = Command::new("bash");
    bash.arg(format!("{SCRIPTS}/{name}")).current_dir(root);
    // The workflow names the commit it judges here, which this repository does not have.
    bash.env_remove("NEW_PROJECT_PLAN");
    // Where none is kept, it fetches its text from raw.githubusercontent.com, which takes nothing from
    // the requests that GitHub allows in an hour. So it gets past the curl that fails a test.
    let path = std::env::var_os("PATH").unwrap();
    let past = std::env::split_paths(&path).filter(|folder| !folder.ends_with("tests/no_github"));
    bash.env("PATH", std::env::join_paths(past).unwrap());
    bash
}

/// The search path with these programs of `root/bin` in front.
fn with_programs(root: &Path, programs: &[(&str, &str)]) -> OsString {
    let bin = root.join("bin");
    std::fs::create_dir(&bin).unwrap();
    for (name, text) in programs {
        std::fs::write(bin.join(name), text).unwrap();
        std::fs::set_permissions(bin.join(name), Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::var_os("PATH").unwrap();
    let path = [bin].into_iter().chain(std::env::split_paths(&path));
    std::env::join_paths(path).unwrap()
}

/// The rules with a case script: the ones that answer a file of cases, or the ones that replay an order.
fn rules(answer_cases: bool) -> Vec<String> {
    let files = std::fs::read_dir(CASES).unwrap();
    let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    names
        .filter_map(|name| Some(name.strip_suffix(".sh")?.to_string()))
        .filter(|rule| rule.starts_with('R'))
        .filter(|rule| Path::new(&format!("{CASES}/{rule}.txt")).exists() == answer_cases)
        .collect()
}

/// The case script of a rule, started where the proof check starts it.
fn case_script(rule: &str) -> Command {
    let mut bash = Command::new("bash");
    bash.arg(format!("proofs/cases/{rule}.sh"));
    bash.current_dir(format!("{CASES}/../.."));
    // The gate that runs this test has settings for its own builds, and the proof check has none.
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        let is_set = |start: &&str| text.starts_with(start);
        if text != "CARGO_HOME" && ["CARGO", "RUSTC", "RUSTFLAGS"].iter().any(is_set) {
            bash.env_remove(&name);
        }
    }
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
    let path = with_programs(&root, &[("curl", SWAP)]);
    for name in ["plan-first.sh", "proofs.sh"] {
        let mut command = script(name, &root);
        command.env("PATH", &path);
        command.env("NEW_PROJECT_TOOLS", root.join("kept"));
        let (_, printed) = run(&mut command);
        assert!(!printed.contains("the swapped script ran"), "{printed}");
    }
}

// A bug this guards: the proof check runs its rules side by side, and on a computer without dod's own
// Rust each of them had rustup install it at once, so every rule was refused.
#[test]
fn the_setup_installs_the_rust_of_the_project_before_a_proof_needs_it() {
    let root = repository("setup");
    let there = [
        "cargo-nextest",
        "cargo-llvm-cov",
        "cargo-semver-checks",
        "betterleaks",
    ];
    let mut programs = vec![("rustup", NOTES), ("curl", "#!/bin/sh\nexit 1\n")];
    programs.extend(there.map(|name| (name, "#!/bin/sh\n")));
    let path = with_programs(&root, &programs);
    let bin = root.join("bin");
    std::fs::write(bin.join("tla2tools.jar"), "").unwrap();
    let mut setup = script("../proofs/setup.sh", &root);
    let (passed, printed) = run(setup.arg(&bin).env("PATH", &path));
    assert!(passed, "{printed}");
    let calls = std::fs::read_to_string(bin.join("calls")).unwrap();
    let here = root.canonicalize().unwrap();
    let install = format!("{}: toolchain install", here.display());
    assert!(calls.starts_with(&install), "{calls}");
}

// A bug this guards: all case scripts had cargo put their program in one place, where cargo on macOS
// replaces it at each call. The proof check runs them side by side, so it refused a rule whose proof
// holds, or never ended.
#[test]
fn case_scripts_that_run_side_by_side_answer_every_case() {
    let rules = rules(true);
    assert!(rules.len() > 1, "{rules:?}");
    // With the bug a round went well now and then, and never this many in a row.
    for round in 1..=5 {
        let (done, ended) = mpsc::channel();
        let mut open = BTreeMap::new();
        for rule in &rules {
            let mut script = case_script(rule);
            script.stdin(File::open(format!("{CASES}/{rule}.txt")).unwrap());
            script.stdout(Stdio::piped()).stderr(Stdio::piped());
            let script = script.process_group(0).spawn().unwrap();
            open.insert(rule, script.id());
            let (rule, done) = (rule.clone(), done.clone());
            std::thread::spawn(move || done.send((rule, script.wait_with_output().unwrap())));
        }
        let outs = std::iter::from_fn(|| ended.recv_timeout(PATIENCE).ok());
        let outs: BTreeMap<String, Output> = outs.take(rules.len()).collect();
        open.retain(|rule, _| !outs.contains_key(*rule));
        // What never ended would outlive the test. When all ended, kill is given no group.
        let groups = open.values().map(|group| format!("-{group}"));
        let mut end = Command::new("kill");
        end.args(["-KILL", "--"]).args(groups);
        assert!(end.output().is_ok());
        assert!(open.is_empty(), "round {round}: {open:?} never ended");
        for (rule, out) in outs {
            let cases = std::fs::read_to_string(format!("{CASES}/{rule}.txt")).unwrap();
            let (how, said) = (out.status, String::from_utf8_lossy(&out.stderr));
            assert!(how.success(), "round {round}: {rule}: {how}: {said}");
            let answers = String::from_utf8_lossy(&out.stdout);
            let (answers, cases) = (answers.lines().count(), cases.lines().count());
            assert_eq!(answers, cases, "round {round}: {rule}: {said}");
        }
    }
}

// The same bug, for the scripts whose program is dod itself.
#[test]
fn each_replay_has_a_folder_for_dod_that_no_other_run_uses() {
    let root = repository("replays");
    let path = with_programs(&root, &[("cargo", REPLAYED)]);
    let rules = rules(false);
    assert!(rules.len() > 1, "{rules:?}");
    for rule in rules.iter().chain(&rules) {
        let (passed, printed) = run(case_script(rule).env("PATH", &path));
        assert!(passed, "{rule}: {printed}");
    }
    let calls = std::fs::read_to_string(root.join("bin/calls")).unwrap();
    let folders: BTreeSet<&str> = calls.lines().collect();
    assert_eq!(folders.len(), 2 * rules.len(), "{calls}");
    let left: Vec<_> = folders.iter().filter(|at| Path::new(at).exists()).collect();
    assert!(left.is_empty(), "{left:?}");
}

// The cheat: a replay whose test was renamed or dropped. Cargo ends well when a name matches none.
#[test]
fn a_replay_whose_test_is_gone_is_refused() {
    let root = repository("gone");
    let none = "#!/bin/sh\necho 'test result: ok. 0 passed; 0 failed; 0 ignored'\n";
    let path = with_programs(&root, &[("cargo", none)]);
    for rule in rules(false) {
        let (passed, printed) = run(case_script(&rule).env("PATH", &path));
        assert!(!passed, "{rule}: {printed}");
        assert!(
            printed.contains("no test replays the order"),
            "{rule}: {printed}"
        );
    }
}
