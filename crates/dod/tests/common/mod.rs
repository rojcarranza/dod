//! The throwaway repositories the end-to-end samples run dod on, each with a main and a branch.
//! The sources are written here, since a file kept unformatted in dod's tree would fail dod's
//! own gate.

use std::fs::Permissions;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

#[path = "../stand_in/mod.rs"]
mod stands_in;

pub use stands_in::stand_in;

pub const FORMATTED: &str = "pub fn one() -> u32 {\n    1\n}\n";
pub const UNFORMATTED: &str = "pub fn one()->u32{1}\n";
/// No registry may take it, so it needs neither a smoke nor a contract test until it has a program.
pub const MANIFEST: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\
                            edition = \"2024\"\npublish = false\n";

/// Answers GitHub gave on Dec 26, 2026. Of a branch, a release, a run and an artifact, only the
/// parts about people and pages are cut, and of an issue only the parts that name it are kept.
pub const RULES: &str = include_str!("../github/rules.json");
pub const BRANCH: &str = include_str!("../github/branch.json");
pub const ISSUE: &str = include_str!("../github/issue.json");
pub const NOT_FOUND: &str = include_str!("../github/not-found.json");
/// What Git answered of a project on GitHub on Jan 1, 2027.
const HEAD: &str = include_str!("../github/ls-remote.txt");
pub const RUNS: &str = include_str!("../github/runs.json");
pub const ARTIFACTS: &str = include_str!("../github/artifacts.json");
/// The JUnit report of a model that passed, packed by the code of `actions/upload-artifact`.
pub const ARTIFACT: &[u8] = include_bytes!("../github/artifact.zip");

/// What the issue asks that a sample's change names. `tested` has a test of this name.
pub const ASKED: &str = "\
Numbers have to be doubled.

- [ ] It doubles two. Test: `doubles_two`
";

/// One command for each test layer, as a rule file names them. A row that the project does not need
/// is no fault.
pub const LAYERS: &str = "\
## Test layers

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `cargo nextest run --lib --bins` | gate |
| integration | `cargo nextest run --test 'int_*'` | gate |
| property | `cargo nextest run --test 'prop_*'` | gate |
| end-to-end | `cargo nextest run --test 'e2e_*'` | gate |
| model | `tlc models` | after merge: models.yml |
| fuzz | `cargo nextest run --test 'fuzz_*'` | gate |
| smoke | `cargo nextest run --test 'smoke_*'` | gate |
| contract | `cargo semver-checks` | gate |
| contract | `cargo nextest run --test 'contract_*'` | gate |
";

/// The pin that the samples need a `tla2tools.jar` on the search path for.
pub const TLA2TOOLS: &str = "\
[tools.\"http:tla2tools\"]
version = \"1.7.4\"
url = \"https://github.com/tlaplus/tlaplus/releases/download/v{{version}}/tla2tools.jar\"
checksum = \"sha256:936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88\"
";

pub struct Sample {
    pub root: PathBuf,
}

impl Sample {
    /// main holds a readme, and the branch adds `files` in a commit of its own.
    pub fn new(files: &[(&str, &str)]) -> Self {
        Self::beside(&[("README.md", "# Sample\n")], files)
    }

    /// A package that pins the Rust on this computer, in a file only mise reads, so that the pin
    /// matches wherever the samples run. `files` may hold another manifest or pin.
    pub fn package(files: &[(&str, &str)]) -> Self {
        let pin = format!("rust {}\n", installed());
        let mut all = vec![("Cargo.toml", MANIFEST), (".tool-versions", pin.as_str())];
        all.extend_from_slice(files);
        Self::new(&all)
    }

    /// The project is on GitHub as `sample/sample`, where the sample's own main is the newest, its
    /// merge rule lacks nothing, its models passed on it and dod has no release yet, unless a sample
    /// names another answer.
    ///
    /// main holds `main`, and the branch adds `change` in a commit of its own that names the issue
    /// with `ASKED`. main pins the betterleaks and the java on this computer and TLC too, in a file
    /// that neither of them writes. A sample that brings no rule file gets one on main that names
    /// its layers and nothing else.
    pub fn beside(main: &[(&str, &str)], change: &[(&str, &str)]) -> Self {
        let is_free = |file: &&str| !main.iter().chain(change).any(|(name, _)| name == file);
        let file = ["mise.toml", ".mise.toml"].into_iter().find(is_free);
        let pin = format!(
            "[tools]\nbetterleaks = \"{}\"\njava = \"{}\"\n{TLA2TOOLS}",
            scanner(),
            java()
        );
        let mut pinned = vec![(file.expect("a free pin file"), pin.as_str())];
        pinned.extend_from_slice(main);
        Self::unpinned(&pinned, change)
    }

    /// The same with no pin but those it is given.
    pub fn unpinned(main: &[(&str, &str)], change: &[(&str, &str)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let mut roots = std::iter::repeat_with(|| {
            let next = NEXT.fetch_add(1, Ordering::Relaxed);
            std::env::temp_dir().join(format!("dod-sample-{}-{next}", std::process::id()))
        });
        // A killed run leaves a sample's folders behind, and its process id comes round again. No line
        // here runs only then, or two runs on one commit would tell two numbers of lines (RUN-3).
        let is_made = |root: &PathBuf| {
            let made = std::fs::create_dir(root).map_err(|why| why.kind());
            let is_known = matches!(made, Ok(()) | Err(ErrorKind::AlreadyExists));
            assert!(is_known, "{root:?}: {made:?}");
            made.is_ok()
        };
        // `github` would take the old answers for this sample's.
        let is_new = |root: &PathBuf| !root.with_extension("github").exists() && is_made(root);
        let root = roots.find(is_new).unwrap();
        let sample = Self { root };
        sample.git(&["init", "--quiet", "--initial-branch=main"]);
        sample.git(&[
            "remote",
            "add",
            "origin",
            "https://github.com/sample/sample.git",
        ]);
        let own = main
            .iter()
            .chain(change)
            .any(|(path, _)| *path == "AGENTS.md");
        if !own {
            sample.write("AGENTS.md", LAYERS);
        }
        sample.commit(main);
        sample.git(&["switch", "--quiet", "-c", "change"]);
        sample.commit_as("sample\n\nCloses #1\n", change);
        sample
    }

    /// A file that starts with `#!` may be started, as in a project whose scripts run.
    pub fn write(&self, path: &str, content: impl AsRef<[u8]>) {
        let path = self.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &content).unwrap();
        if content.as_ref().starts_with(b"#!") {
            std::fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
        }
    }

    pub fn commit(&self, files: &[(&str, &str)]) {
        self.commit_as("sample", files);
    }

    pub fn commit_as(&self, message: &str, files: &[(&str, &str)]) {
        for (path, content) in files {
            self.write(path, content);
        }
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
    }

    pub fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(&self.root)
            .args([
                "-c",
                "user.name=Sample",
                "-c",
                "user.email=sample@example.com",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    /// The first stage. It refuses on every rule but Proven merge, which asks GitHub, and the tests
    /// of the layers after it.
    pub fn check(&self) -> Run {
        run(&self.root, &["check", "--static"], &[])
    }
}

impl Drop for Sample {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
        std::fs::remove_dir_all(self.root.with_extension("github")).ok();
    }
}

/// The folder of the answers GitHub gives a project, with the stand-ins for curl and git that read them.
pub fn github(root: &Path) -> PathBuf {
    let folder = root.with_extension("github");
    // A test may have made the folder already, for files of its own.
    if !folder.join("curl").exists() {
        std::fs::create_dir_all(&folder).unwrap();
        for program in ["curl", "git"] {
            stand_in(&folder, program);
        }
        for (path, status, body) in [
            ("not-found", 404, NOT_FOUND),
            (
                "rojcarranza_dod_releases_latest",
                200,
                "https://github.com/rojcarranza/dod/releases",
            ),
            ("sample_sample_rules_branches_main", 200, RULES),
            ("sample_sample_issues_1", 200, &issue(ASKED)),
        ] {
            std::fs::write(folder.join(path), format!("{status}\n{body}")).unwrap();
        }
        answer_artifacts(&folder, &[("model", ARTIFACT)]);
    }
    folder
}

/// The newest run in `RUNS` kept these artifacts, each by its name and packed so.
pub fn answer_artifacts(github: &Path, kept: &[(&str, &[u8])]) {
    let mut answer: Value = serde_json::from_str(ARTIFACTS).unwrap();
    let recorded = answer["artifacts"][0].take();
    let mut artifacts = Vec::new();
    for (more, (name, zip)) in kept.iter().enumerate() {
        let mut artifact = recorded.clone();
        let id = recorded["id"].as_u64().unwrap() + more as u64;
        artifact["id"] = id.into();
        artifact["name"] = (*name).into();
        artifacts.push(artifact);
        let path = github.join(format!("{ACTIONS}artifacts_{id}_zip"));
        std::fs::write(path, [b"200\n", *zip].concat()).unwrap();
    }
    answer["total_count"] = artifacts.len().into();
    answer["artifacts"] = artifacts.into();
    std::fs::write(github.join(KEPT), format!("200\n{answer}")).unwrap();
}

/// What the answers about the sample's workflows start with.
pub const ACTIONS: &str = "sample_sample_actions_";
/// The answer about the artifacts of the newest run in `RUNS`.
pub const KEPT: &str = "sample_sample_actions_runs_51923753295_artifacts";

/// GitHub's main is the sample's own as it is now, and so is the commit of the newest run of its
/// models, unless the sample names another answer.
fn answer_main(root: &Path, github: &Path) {
    let out = Command::new("git")
        .current_dir(root)
        .args(["rev-parse", "--verify", "--quiet", "refs/heads/main"])
        .output()
        .unwrap();
    if out.status.success() {
        let newest = String::from_utf8(out.stdout).unwrap();
        let head = format!("0\n{}", head("main", newest.trim()));
        std::fs::write(github.join("ls-remote.own"), head).unwrap();
        for (path, answer) in [
            (
                "sample_sample_branches_main.own".into(),
                branch(BRANCH, newest.trim()),
            ),
            (
                format!("{ACTIONS}workflows_models.yml_runs.own"),
                runs(newest.trim()).to_string(),
            ),
        ] {
            std::fs::write(github.join(path), format!("200\n{answer}")).unwrap();
        }
    }
}

/// The recorded runs of a workflow on main, with another commit for the newest.
pub fn runs(commit: &str) -> Value {
    let mut answer: Value = serde_json::from_str(RUNS).unwrap();
    answer["workflow_runs"][0]["head_sha"] = commit.into();
    answer
}

/// What Git answers of a project on GitHub, for a default branch of this name with this as its newest
/// commit.
pub fn head(branch: &str, newest: &str) -> String {
    let recorded = HEAD.split_whitespace().nth(3).unwrap();
    let head = HEAD.replace("heads/main", &format!("heads/{branch}"));
    head.replace(recorded, newest)
}

/// A recorded answer about a branch, with another commit as its newest.
pub fn branch(recorded: &str, newest: &str) -> String {
    let mut answer: Value = serde_json::from_str(recorded).unwrap();
    answer["commit"]["sha"] = newest.into();
    answer.to_string()
}

/// The recorded issue, with another text.
pub fn issue(text: &str) -> String {
    let mut answer: serde_json::Value = serde_json::from_str(ISSUE).unwrap();
    answer["body"] = text.into();
    answer.to_string()
}

pub struct Run {
    pub code: i32,
    pub out: String,
}

impl Run {
    pub fn ended(&self, code: i32) {
        assert_eq!(self.code, code, "{}", self.out);
    }

    pub fn expect(&self, code: i32, line: &str) {
        self.ended(code);
        assert!(
            self.out.lines().any(|l| l == line),
            "no line {line:?} in:\n{}",
            self.out
        );
    }
}

pub fn run(at: &Path, args: &[&str], env: &[(&str, &str)]) -> Run {
    let out = dod(at, args).envs(env.iter().copied()).output().unwrap();
    let mut text = String::from_utf8(out.stdout).unwrap();
    text.push_str(&String::from_utf8(out.stderr).unwrap());
    Run {
        code: out
            .status
            .code()
            .expect("a signal ended dod, as tests/no_github does where a test asks GitHub itself"),
        out: text,
    }
}

/// This computer's search path, with the stand-ins for curl and git first and then these folders. A
/// test that sets another path for dod has to take the stand-ins along.
pub fn search_path(root: &Path, folders: &[&Path]) -> String {
    let path = std::env::var_os("PATH").unwrap();
    let own = folders.iter().map(|folder| folder.to_path_buf());
    let own = std::iter::once(github(root)).chain(own);
    let path = std::env::join_paths(own.chain(std::env::split_paths(&path)));
    path.unwrap().into_string().unwrap()
}

/// dod as a sample starts it, where nothing of whoever runs the tests reaches it.
pub fn dod(at: &Path, args: &[&str]) -> Command {
    let github = github(at);
    answer_main(at, &github);
    // Asked for while the test runs, since a replay in `proofs/cases/` has a dod of its own. The path
    // known when the test was compiled may lead to an older dod, or to a folder that is gone.
    let mut dod = Command::new(std::env::var_os("CARGO_BIN_EXE_dod").unwrap());
    dod.current_dir(at)
        .args(args)
        .env("PATH", search_path(at, &[]))
        // dod keeps its last report there, and a sample's is not for whoever runs the tests.
        .env("XDG_CACHE_HOME", github.join("cache"))
        // Whoever runs the tests may have a token, and a sample names its own.
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN")
        // The tests may run in a run of GitHub Actions, and a sample is part of none.
        .env_remove("GITHUB_SERVER_URL")
        .env_remove("GITHUB_REPOSITORY")
        .env_remove("GITHUB_RUN_ID")
        // A shell of Linux on Windows sets this one, and dod adds to what stands there.
        .env_remove("WSLENV")
        // Cargo sets this for its tests, and it overrides a project's toolchain file.
        .env_remove("RUSTUP_TOOLCHAIN");
    dod
}

/// The release of the betterleaks here, such as `2.0.3`.
pub fn scanner() -> String {
    let out = Command::new("betterleaks").arg("--version").output();
    let out = out.expect("the samples need betterleaks on the search path");
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// The release of the rustc that a project with no toolchain file gets here.
pub fn installed() -> String {
    let out = Command::new("rustc")
        .current_dir(std::env::temp_dir())
        .arg("--version")
        .env_remove("RUSTUP_TOOLCHAIN")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let printed = String::from_utf8(out.stdout).unwrap();
    printed.split_whitespace().nth(1).unwrap().to_string()
}

/// The version of the java here, such as `21.0.12`, with the zeros that it leaves out.
pub fn java() -> String {
    let out = Command::new("java").arg("-version").output();
    let out = out.expect("the samples need java on the search path");
    assert!(out.status.success(), "{out:?}");
    let printed = String::from_utf8(out.stderr).unwrap();
    let version = printed.split('"').nth(1).unwrap();
    let numbers = version.split('.').count();
    format!("{version}{}", ".0".repeat(3_usize.saturating_sub(numbers)))
}
