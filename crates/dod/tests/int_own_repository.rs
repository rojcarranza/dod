//! What a project's tests and build scripts see of its repository and of dod's build folders. A
//! change that is right in its checkout is not refused for the copy that dod runs it in, and nothing
//! that a test has Git do in that copy reaches the project (RUN-5), as the issue of Dec 31, 2026
//! asks: <https://github.com/rojcarranza/dod/issues/157>.

mod asks;
mod common;
mod gate;
mod models;
mod scripts;
mod shell_tools;
mod tested;

use std::collections::BTreeMap;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use common::*;
use gate::gate;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;
use scripts::{IN_INTEGRATION, IN_PROPERTY, scripts_beside};
use tested::{DOUBLE, pins, tested};

/// Has Git in the project's root answer for itself.
const ASKS_GIT: &str = r#"use std::process::Command;

fn git(args: &[&str]) -> String {
    let out = Command::new("git").args(args).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn git_tracks_this_file() {
    assert_eq!(git(&["ls-files", "tests/int_git.rs"]), "tests/int_git.rs\n");
}

#[test]
fn a_text_has_the_line_endings_of_linux() {
    let said = git(&["check-attr", "eol", "lines.txt"]);
    assert_eq!(said, "lines.txt: eol: lf\n");
}
"#;

/// Builds two packages of one name, each in a folder of its own, and one where cargo puts it by
/// itself. The sources of all are older than the first build.
const BUILDS: &str = r#"use std::path::{Path, PathBuf};
use std::process::Command;

fn package(says: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(says);
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let manifest =
        "[package]\nname = \"small\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[workspace]\n";
    std::fs::write(root.join("Cargo.toml"), manifest).unwrap();
    let main = format!("fn main() {{\n    print!(\"{says}\");\n}}\n");
    std::fs::write(root.join("src/main.rs"), main).unwrap();
    root
}

fn built(root: &Path, args: &[&str], target: &Path) -> String {
    let mut cargo = Command::new("cargo");
    cargo
        .current_dir(root)
        .args(["build", "--quiet", "--offline"]);
    let out = cargo.args(args).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let out = Command::new(target.join("debug/small")).output().unwrap();
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn each_package_is_built_where_it_was_asked() {
    let packages = ["one", "two", "three"].map(package);
    for (root, says) in packages.iter().zip(["one", "two"]) {
        let target = root.with_extension("target");
        let to = format!("--target-dir={}", target.display());
        assert_eq!(built(root, &[&to], &target), says);
    }
    let root = &packages[2];
    assert_eq!(built(root, &[], &root.join("target")), "three");
}
"#;

#[test]
fn a_test_that_asks_git_or_builds_a_package_passes_as_in_the_checkout() {
    let sample = tested(&[
        (".gitattributes", "*.txt eol=lf\n"),
        ("tests/int_git.rs", ASKS_GIT),
        ("tests/int_builds.rs", BUILDS),
    ]);
    gate(&sample).expect(0, "tests run, integration: pass: tests that passed: 4");
}

/// Runs the script that `SCRIPT` names, in the project's root.
const RUNS_A_SCRIPT: &str = r#"use std::process::Command;

#[test]
fn runs_a_script() {
    let script = std::env::var_os("SCRIPT").unwrap();
    let out = Command::new("bash").arg("-e").arg(script).output().unwrap();
    assert!(out.status.success(), "{out:?}");
}
"#;

/// A sample with a unit test and one that runs a script, which stands beside it.
struct Scripted {
    sample: Sample,
    script: PathBuf,
}

impl Scripted {
    fn new(script: &str) -> Self {
        let pins = pins();
        let main = [
            (".tool-versions", pins.as_str()),
            ("Cargo.toml", MANIFEST),
            ("src/lib.rs", DOUBLE),
            ("tests/int_script.rs", RUNS_A_SCRIPT),
        ];
        let sample = Sample::beside(&main, &[]);
        let beside = github(&sample.root);
        std::fs::write(beside.join("script"), script).unwrap();
        Self {
            script: beside.join("script"),
            sample,
        }
    }

    /// What stands beside the project, and goes with it.
    fn beside(&self, name: &str) -> PathBuf {
        self.script.with_file_name(name)
    }

    /// The sample needs more layers than it has, so dod refuses it after the script ran.
    fn check(&self, root: &Path, env: &[(&str, &Path)]) {
        let scratch = self.beside("home");
        std::fs::create_dir_all(&scratch).unwrap();
        let mut dod = dod(root, &["check"]);
        dod.env("PATH", search_path(&self.sample.root, &[]))
            .env("SCRIPT", &self.script)
            .env("BESIDE", self.beside(""))
            .env("GIT_CONFIG_GLOBAL", scratch.join("gitconfig"))
            .envs(env.iter().copied());
        let out = dod.output().unwrap();
        let printed = String::from_utf8(out.stdout).unwrap();
        let passed = "tests run, integration: pass: tests that passed: 1";
        assert!(printed.lines().any(|line| line == passed), "{printed}");
    }
}

/// What a project may ask Git about its own repository. Cargo writes a `Cargo.lock` into the copy, so
/// this leaves out files that Git does not track.
const QUESTIONS: &str = "\
{
	git rev-parse HEAD --is-shallow-repository
	git symbolic-ref HEAD || echo detached
	git for-each-ref
	git log --format=%H
	git describe --tags
	git ls-files --stage
	git check-attr --all lines.txt
	git status --porcelain --untracked-files=no
	git diff
	git diff --cached
	git show HEAD:src/lib.rs
} >\"$BESIDE/answers\"
";

/// The checkouts whose repository looks another way on the disk.
#[test]
fn git_answers_a_test_as_in_the_checkout() {
    let scripted = Scripted::new(QUESTIONS);
    let sample = &scripted.sample;
    sample.commit(&[(".gitattributes", "*.txt eol=lf\n"), ("lines.txt", "")]);
    sample.git(&["tag", "v1"]);
    sample.commit(&[("notes.md", "one\n")]);
    // So a clone of the last two commits holds main's newest, and lacks the ones before it.
    sample.git(&["branch", "--quiet", "--force", "main", "HEAD~1"]);
    sample.git(&["update-ref", "refs/remotes/origin/main", "main"]);

    let at = |name: &str| scripted.beside(name);
    let [linked, borrows, behind_link, shallow] =
        ["linked", "borrows", "behind-link", "shallow"].map(at);
    let path = |path: &Path| path.to_str().unwrap().to_string();
    sample.git(&["worktree", "add", "--quiet", "--detach", &path(&linked)]);
    let from = path(&sample.root);
    for (to, how) in [
        (&borrows, &["--shared"][..]),
        (&behind_link, &[]),
        (&shallow, &["--no-local", "--depth=2", "--no-single-branch"]),
    ] {
        sample.git(&[&["clone", "--quiet"], how, &[&from, &path(to)]].concat());
    }
    let objects = behind_link.join(".git/objects");
    std::fs::rename(&objects, at("objects")).unwrap();
    symlink(at("objects"), objects).unwrap();

    for root in [&sample.root, &linked, &borrows, &behind_link, &shallow] {
        std::fs::write(root.join("notes.md"), "one\ntwo\n").unwrap();
        std::fs::write(root.join("staged.md"), "new\n").unwrap();
        let ask = |program: &str, args: &[&Path]| {
            let mut asked = Command::new(program);
            asked.current_dir(root).args(args);
            let out = asked.env("BESIDE", at("")).output().unwrap();
            assert!(out.status.success(), "{root:?}: {out:?}");
        };
        ask("git", &["add".as_ref(), "staged.md".as_ref()]);
        ask("bash", &["-e".as_ref(), &scripted.script]);
        let answers = || std::fs::read_to_string(at("answers")).unwrap();
        let in_the_checkout = answers();
        assert!(
            in_the_checkout.contains("\nA  staged.md\n"),
            "{in_the_checkout}"
        );
        std::fs::remove_file(at("answers")).unwrap();
        scripted.check(root, &[]);
        assert_eq!(answers(), in_the_checkout, "{root:?}");
        let is_cut = in_the_checkout.lines().nth(1) == Some("true");
        assert_eq!(is_cut, root == &shallow, "{root:?}");
    }
}

/// Notes the commit that it is built from, as one that stamps it into a program would ask for it.
const STAMPS: &str = r#"use std::io::Write;
use std::process::Command;

fn main() {
    let out = Command::new("git").args(["rev-parse", "HEAD"]).output();
    let out = out.expect("git starts");
    assert!(out.status.success(), "the commit is unknown");
    let notes = std::env::var_os("STAMPS").expect("the notes have a place");
    let mut notes = std::fs::File::options()
        .create(true)
        .append(true)
        .open(notes)
        .expect("the notes open");
    notes.write_all(&out.stdout).expect("the notes are kept");
}
"#;

#[test]
fn a_build_script_that_asks_git_builds_on_both_sides() {
    let pins = pins();
    let main = [
        (".tool-versions", pins.as_str()),
        ("Cargo.toml", MANIFEST),
        ("build.rs", STAMPS),
        ("clippy.toml", "too-many-arguments-threshold = 6\n"),
        ("src/lib.rs", FORMATTED),
    ];
    // Other settings than main's have dod build the change a second time, under main's.
    let change = [("clippy.toml", "too-many-arguments-threshold = 7\n")];
    let sample = Sample::beside(&main, &change);
    let stamps = github(&sample.root).join("stamps");
    let env = [("STAMPS", stamps.to_str().unwrap())];
    let run = run(&sample.root, &["check", "--static"], &env);
    assert!(run.out.contains("\nlint: pass: "), "{}", run.out);
    let mut built_from: Vec<String> = std::fs::read_to_string(&stamps)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    built_from.sort();
    built_from.dedup();
    let mut sides =
        ["main", "change"].map(|side| sample.git(&["rev-parse", side]).trim().to_string());
    sides.sort();
    assert_eq!(built_from, sides);
}

/// Builds only where Git says that the library has an edit.
const NEEDS_AN_EDIT: &str = r#"use std::process::Command;

fn main() {
    let out = Command::new("git").args(["diff", "--name-only"]).output();
    let edited = out.expect("git starts").stdout;
    assert_eq!(edited, b"src/lib.rs\n");
}
"#;

#[test]
fn a_build_script_of_a_new_package_sees_an_edit_that_is_not_committed() {
    let sample = Sample::package(&[("build.rs", NEEDS_AN_EDIT), ("src/lib.rs", FORMATTED)]);
    sample.write("src/lib.rs", UNFORMATTED);
    let run = sample.check();
    assert!(run.out.contains("\nlint: pass: "), "{}", run.out);
    assert!(run.out.contains("\ntypes: pass: "), "{}", run.out);
}

/// Git sets these for a hook, such as one that runs the gate before a commit.
fn of_a_hook(root: &Path) -> [(&'static str, PathBuf); 2] {
    let repository = root.join(".git");
    [
        ("GIT_INDEX_FILE", repository.join("index")),
        ("GIT_DIR", repository),
    ]
}

#[test]
fn a_hook_that_starts_dod_leads_no_shell_test_to_the_project() {
    let in_bats = "\
@test \"git reads the repository that the test stands in\" {
	[ \"$(git rev-parse --absolute-git-dir)\" = \"$PWD/.git\" ]
}
";
    let in_prop = "\
#!/usr/bin/env bash
[ \"$(git rev-parse --absolute-git-dir)\" = \"$PWD/.git\" ]
";
    let sample = scripts_beside(&[(IN_INTEGRATION, in_bats), (IN_PROPERTY, in_prop)], &[]);
    let hook = of_a_hook(&sample.root);
    let hook = hook
        .each_ref()
        .map(|(name, at)| (*name, at.to_str().unwrap()));
    let run = run(&sample.root, &["check"], &hook);
    for line in [
        "tests run, integration: pass: tests that passed: 1",
        "tests run, property: pass: tests that passed: 1, each on 256 generated inputs or more",
    ] {
        run.expect(0, line);
    }
}

/// A command of Git that writes, in the ways that a test may give it. The remote is named, and also
/// the address that the repository gives for it.
fn writes() -> impl Strategy<Value = String> {
    let any_of = |of: &'static [&'static str]| prop::sample::select(of);
    let refs = || any_of(&["HEAD", "main", "change", "v1", "origin/main", "HEAD~1"]);
    let names = || {
        any_of(&[
            "refs/heads/main",
            "refs/heads/change",
            "refs/tags/v1",
            "HEAD",
        ])
    };
    let files = || any_of(&[".", "src/lib.rs", "notes.md", "new.txt"]);
    let to = || any_of(&["origin", "\"$(git config remote.origin.url)\"", "."]);
    prop_oneof![
        files().prop_map(|file| format!("echo more >>notes.md; git add --all {file}")),
        files().prop_map(|file| format!("git rm -r --quiet --force {file}")),
        files().prop_map(|file| format!("git checkout --force HEAD -- {file}")),
        any_of(&["--all", "--amend --all", "--allow-empty"])
            .prop_map(|how| format!("git commit --quiet --message=more {how}")),
        refs().prop_map(|to| format!("git reset --quiet --hard {to}")),
        refs().prop_map(|to| format!("git checkout --quiet --force {to}")),
        refs().prop_map(|to| format!("git merge --quiet --no-edit {to}")),
        refs().prop_map(|to| format!("git rebase --quiet {to}")),
        (refs(), any_of(&["branch", "tag"]))
            .prop_map(|(to, kind)| format!("git {kind} --force main {to}")),
        any_of(&[
            "branch -D main",
            "branch -D change",
            "tag -d v1",
            "branch -m main other"
        ])
        .prop_map(|how| format!("git {how}")),
        (names(), refs()).prop_map(|(name, to)| format!("git update-ref {name} {to}")),
        names().prop_map(|name| format!("git update-ref -d {name}")),
        (
            to(),
            any_of(&[
                "--mirror",
                "--all --force",
                "--delete main change",
                "--tags"
            ])
        )
            .prop_map(|(to, how)| format!("git push --quiet {how} {to}")),
        to().prop_map(|from| format!(
            "git fetch --quiet --prune {from} '+refs/heads/*:refs/heads/*'"
        )),
        any_of(&[
            "config core.bare true",
            "config user.name other",
            "remote add other https://example.com/other.git",
            "stash --quiet --include-untracked",
            "clean --quiet --force -d -x",
            "worktree add --quiet --force inner main",
            "worktree prune --expire=now",
            "notes add --force --message=more",
            "replace --force HEAD main",
            "read-tree --empty",
            "update-index --refresh",
            "status",
            "init --quiet",
        ])
        .prop_map(|how| format!("git {how}")),
        any_of(&[
            "gc --quiet --prune=now",
            "repack -a -d --quiet",
            "prune --expire=now",
            "prune-packed --quiet",
            "pack-refs --all",
            "reflog expire --expire=now --all",
            "commit-graph write --reachable",
            "multi-pack-index write",
        ])
        .prop_map(|how| format!("git {how}")),
    ]
}

/// Each file below a folder: its rights, when it was written and what it holds.
fn held(folder: &Path) -> BTreeMap<PathBuf, (u32, i64, i64, Vec<u8>)> {
    let mut held = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let about = path.symlink_metadata().unwrap();
        let content = if about.is_dir() {
            held.extend(self::held(&path));
            Vec::new()
        } else {
            std::fs::read(&path).unwrap()
        };
        let is = (about.mode(), about.mtime(), about.mtime_nsec(), content);
        held.insert(path, is);
    }
    held
}

/// How many times a test's Git writes, each time in a copy as dod made it.
const CASES: usize = 256;

// RUN-5. The seed is proptest's fixed one, so each run tries the same commands.
#[test]
fn run_5_nothing_that_a_test_has_git_do_changes_the_project() {
    let mut runner = TestRunner::deterministic();
    let mut script = String::from(
        "export GIT_AUTHOR_NAME=a GIT_AUTHOR_EMAIL=a@example.com\n\
         export GIT_COMMITTER_NAME=a GIT_COMMITTER_EMAIL=a@example.com\n\
         as_made=$PWD\n\
         # A second name of a file of the project would be one in the copy.\n\
         [ -z \"$(find \"$PROJECT/.git\" -type f -links +1)\" ]\n",
    );
    for case in 0..CASES {
        let commands = prop::collection::vec(writes(), 1..5).new_tree(&mut runner);
        let commands = commands.unwrap().current().join("\n");
        script.push_str(&format!(
            "cp -R \"$as_made\" \"$BESIDE/case\"\ncd \"$BESIDE/case\"\nset +e\n{commands}\nset -e\n\
             cd \"$as_made\"\nrm -rf \"$BESIDE/case\"\necho {case} >>\"$BESIDE/ran\"\n"
        ));
    }
    let scripted = Scripted::new(&script);
    let sample = &scripted.sample;
    sample.commit(&[("notes.md", "one\n")]);
    sample.git(&["tag", "v1"]);
    sample.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    let before = held(&sample.root);
    let [index, repository] = &of_a_hook(&sample.root);
    let env = [
        (index.0, index.1.as_path()),
        (repository.0, &repository.1),
        ("PROJECT", &sample.root),
    ];
    scripted.check(&sample.root, &env);
    let ran = std::fs::read_to_string(scripted.beside("ran")).unwrap();
    assert_eq!(ran.lines().count(), CASES);
    let after = held(&sample.root);
    let changed = |(path, is): &(&PathBuf, _)| before.get(*path) != Some(*is);
    let changed: Vec<_> = after.iter().filter(changed).map(|(path, _)| path).collect();
    assert!(changed.is_empty(), "{changed:?}");
    assert_eq!(after.len(), before.len(), "the project lost a file");
}
