//! The throwaway repositories the end-to-end samples run dod on, each with a main and a branch.
//! The sources are written here, since a file kept unformatted in dod's tree would fail dod's
//! own gate.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const FORMATTED: &str = "pub fn one() -> u32 {\n    1\n}\n";
pub const UNFORMATTED: &str = "pub fn one()->u32{1}\n";
pub const MANIFEST: &str =
    "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";

/// Answers GitHub gave on Dec 26, 2026. Of a branch and a release, only the parts about people
/// and pages are cut, and of a project and an issue only the parts that name it are kept.
pub const PROJECT: &str = include_str!("../github/project.json");
pub const RULES: &str = include_str!("../github/rules.json");
pub const BRANCH: &str = include_str!("../github/branch.json");
pub const ISSUE: &str = include_str!("../github/issue.json");
pub const NOT_FOUND: &str = include_str!("../github/not-found.json");

/// What the issue asks that a sample's change names. `tested` has a test of this name.
pub const ASKED: &str = "\
Numbers have to be doubled.

- [ ] It doubles two. Test: `doubles_two`
";

/// One command for each test layer, as a rule file names them.
pub const LAYERS: &str = "\
## Test layers

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `cargo nextest run --lib --bins` | gate |
| integration | `cargo nextest run --test 'int_*'` | gate |
| property | `cargo nextest run --test 'prop_*'` | gate |
| end-to-end | `cargo nextest run --test 'e2e_*'` | gate |
| model | `tlc models/Sync.cfg` | after merge: models.yml |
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
    /// merge rule lacks nothing and dod has no release yet, unless a sample names another answer.
    ///
    /// main holds `main`, and the branch adds `change` in a commit of its own that names the issue
    /// with `ASKED`. main pins the betterleaks on this computer too, in a file that neither of them
    /// writes. A sample that brings no rule file gets one on main that names its layers and nothing
    /// else.
    pub fn beside(main: &[(&str, &str)], change: &[(&str, &str)]) -> Self {
        let is_free = |file: &&str| !main.iter().chain(change).any(|(name, _)| name == file);
        let file = ["mise.toml", ".mise.toml"].into_iter().find(is_free);
        let pin = format!("[tools]\nbetterleaks = \"{}\"\n", scanner());
        let mut pinned = vec![(file.expect("a free pin file"), pin.as_str())];
        pinned.extend_from_slice(main);
        Self::unpinned(&pinned, change)
    }

    /// The same with no pin but those it is given.
    pub fn unpinned(main: &[(&str, &str)], change: &[(&str, &str)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("dod-sample-{}-{next}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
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

/// The folder of the answers GitHub gives a project, with the stand-in for curl that reads them.
pub fn github(root: &Path) -> PathBuf {
    let folder = root.with_extension("github");
    if !folder.exists() {
        std::fs::create_dir(&folder).unwrap();
        let curl = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/github/curl");
        std::os::unix::fs::symlink(curl, folder.join("curl")).unwrap();
        for (path, status, body) in [
            ("not-found", 404, NOT_FOUND),
            ("rojcarranza_dod_releases", 200, "[\n\n]\n"),
            ("sample_sample", 200, PROJECT),
            ("sample_sample_rules_branches_main", 200, RULES),
            ("sample_sample_issues_1", 200, &issue(ASKED)),
        ] {
            std::fs::write(folder.join(path), format!("{status}\n{body}")).unwrap();
        }
    }
    folder
}

/// GitHub's main is the sample's own as it is now, unless the sample names another answer.
fn answer_main(root: &Path, github: &Path) {
    let out = Command::new("git")
        .current_dir(root)
        .args(["rev-parse", "--verify", "--quiet", "refs/heads/main"])
        .output()
        .unwrap();
    if out.status.success() {
        let newest = String::from_utf8(out.stdout).unwrap();
        let answer = format!("200\n{}", branch(BRANCH, newest.trim()));
        std::fs::write(github.join("sample_sample_branches_main.own"), answer).unwrap();
    }
}

/// A recorded answer about a branch, with another commit as its newest.
pub fn branch(recorded: &str, newest: &str) -> String {
    let mut answer: serde_json::Value = serde_json::from_str(recorded).unwrap();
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
        code: out.status.code().unwrap(),
        out: text,
    }
}

/// dod as a sample starts it, where nothing of whoever runs the tests reaches it.
pub fn dod(at: &Path, args: &[&str]) -> Command {
    let github = github(at);
    answer_main(at, &github);
    let path = std::env::var_os("PATH").unwrap();
    let path = std::env::join_paths(
        [github.clone()]
            .into_iter()
            .chain(std::env::split_paths(&path)),
    );
    let mut dod = Command::new(env!("CARGO_BIN_EXE_dod"));
    dod.current_dir(at)
        .args(args)
        .env("PATH", path.unwrap())
        // dod keeps its last report there, and a sample's is not for whoever runs the tests.
        .env("XDG_CACHE_HOME", github.join("cache"))
        // Whoever runs the tests may have a token, and a sample names its own.
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN")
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
