//! Issue #126: a Mac of the owner judges a change to dod before its merge, and GitHub's Mac judges
//! main. The scripts are the real ones, between a clone and an origin of the test. The steps of the
//! workflows are run as they stand in their files. The programs that would ask GitHub, install a
//! tool or name this computer are stood in for.

mod workflow;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use toml::Table;
use workflow::{Folder, start, step};

const CHECK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/mac-check.sh");
const WAIT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scripts/own-mac-result.sh"
);
const ALONE: &str = include_str!("../../../scripts/documents-alone.sh");
const SHARE: &str = include_str!("../../../scripts/share-builds.sh");
const GATE: &str = include_str!("../../../.github/workflows/gate.yml");
const MAIN: &str = include_str!("../../../.github/workflows/main.yml");
const RELEASE: &str = include_str!("../../../.github/workflows/release.yml");
const MAC_RESULTS: &str = include_str!("../../../.github/workflows/mac-results.yml");
const NEXTEST: &str = include_str!("../../../.config/nextest.toml");
/// Two results that dod wrote.
const PASSED: &str = include_str!("comments/passed.json");
const REFUSED: &str = include_str!("comments/test-fails.json");
const RUNS: &str = include_str!("github/runs.json");
const PULL_REQUEST: &str = include_str!("github/pull-request.json");

const LIST: &str = "https://github.com/rojcarranza/dod/releases";

/// Stands in for rustup, and for cargo under its name.
const RUSTUP: &str = r#"#!/usr/bin/env bash
set -eu
echo "${0##*/} $*" >>"$ROOT/ran"
case "${0##*/} $1" in
"cargo build")
	cp "$CARGO_HOME/config.toml" "$ROOT/config.toml"
	mkdir -p target/debug
	cp "$ROOT/dod" target/debug/dod
	;;
esac
"#;

const MISE: &str = r#"#!/usr/bin/env bash
set -eu
echo "mise $1" >>"$ROOT/ran"
[ "$1" = exec ] || exit 0
shift 2
exec "$@"
"#;

/// Finds what the commit holds as its own result.
const DOD: &str = r#"#!/usr/bin/env bash
set -eu
[ "$1 $2" = "check --json" ]
judge=new
[[ $0 != */last/dod ]] || judge=last
echo "$judge dod" >>"$ROOT/ran"
env >"$ROOT/env"
cp "$judge.json" "$3"
exit "$(cat "$judge.code")"
"#;

const CURL: &str = r#"#!/usr/bin/env bash
set -eu
url=${!#}
while [ "$1" != -o ]; do shift; done
case $url in
*/releases/latest) cat "$ROOT/latest" ;;
*/mise-v*-macos-*) cp "$ROOT/mise" "$2" && echo "$url" >"$ROOT/fetched" ;;
*/download/v0.1.0/dod-Darwin-arm64.tar.gz) tar -czf "$2" -C "$ROOT" dod ;;
*) exit 22 ;;
esac
"#;

/// Answers `gh api` from the files in `api`, and notes what is deleted.
const GH: &str = r#"#!/usr/bin/env bash
set -eu
[ "$1" = api ] || exit 0
shift
method=GET filter=.
while [ $# -gt 0 ]; do
	case $1 in
	--silent | --paginate) ;;
	--method) method=$2 && shift ;;
	--jq) filter=$2 && shift ;;
	*) path=$1 ;;
	esac
	shift
done
if [ "$method" = DELETE ]; then
	echo "$path" >>"$HOME/deleted"
else
	jq -r "$filter" "$HOME/api/${path//[\/?]/_}.json"
fi
"#;

/// A clone of dod with its origin, on a computer that says it is a Mac.
struct Mac(Folder);

impl Mac {
    fn new(name: &str) -> Self {
        let folder = Folder::new(name, "uname", "");
        let mac = Self(folder);
        let root = mac.root().display().to_string();
        for (name, text) in [
            (
                "uname",
                "#!/bin/sh\ncase $1 in -s) cat \"$ROOT/system\" ;; *) echo arm64 ;; esac\n",
            ),
            ("rustup", RUSTUP),
            ("curl", CURL),
            ("shasum", "#!/bin/sh\ncat >/dev/null\n"),
            // That of macOS puts its folder where no variable leads it.
            (
                "mktemp",
                "#!/bin/sh\nexec /usr/bin/mktemp -d \"$ROOT/tmp/XXXXXX\"\n",
            ),
            ("id", "#!/bin/sh\necho robin\n"),
            ("hostname", "#!/bin/sh\necho robins-mac\n"),
            (
                "scutil",
                "#!/bin/sh\ncase $2 in ComputerName) echo \"Robin's Mac Pro\" ;; *) echo Robins-Mac-Pro ;; esac\n",
            ),
            ("../mise", MISE),
            ("../dod", DOD),
        ] {
            // The script empties the environment, so each one holds the folder itself.
            let (first, rest) = text.split_once('\n').unwrap();
            let text = format!("{first}\nROOT='{root}'\n{rest}");
            mac.0.program(name, &text);
        }
        mac.write("system", "Darwin\n");
        mac.write("latest", LIST);
        std::fs::create_dir(mac.root().join("tmp")).unwrap();
        mac.write(
            ".gitconfig",
            &format!(
                "[user]\nname = Octo Cat\nemail = octocat@example.com\n[init]\ndefaultBranch = main\n\
                 [url \"{root}/origin\"]\ninsteadOf = https://github.com/rojcarranza/dod\n"
            ),
        );
        mac.git(&["init", "--quiet", "--bare", "../origin.git"]);
        mac.git(&["init", "--quiet"]);
        let origin = "https://github.com/rojcarranza/dod.git";
        mac.git(&["remote", "add", "origin", origin]);
        mac.write("clone/scripts/share-builds.sh", SHARE);
        mac.0.program("../clone/scripts/share-builds.sh", SHARE);
        mac.write("clone/scripts/documents-alone.sh", ALONE);
        mac.0.program("../clone/scripts/documents-alone.sh", ALONE);
        mac.commit(PASSED, "0");
        mac.git(&["push", "--quiet", "origin", "main"]);
        mac.git(&["checkout", "--quiet", "-b", "change"]);
        mac
    }

    fn root(&self) -> &Path {
        &self.0.0
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.root().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.root().join(name)).unwrap_or_default()
    }

    fn git(&self, args: &[&str]) -> String {
        let clone = self.root().join("clone");
        std::fs::create_dir_all(&clone).unwrap();
        let mut git = Command::new("git");
        git.args(args).current_dir(clone).env("HOME", self.root());
        let out = git.output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().into()
    }

    /// A commit of which each judge finds this result, with this exit code.
    fn commit(&self, result: &str, code: &str) -> String {
        // Two with one parent and one message, made in the same second, would be one commit to Git.
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let message = format!("change {}", MADE.fetch_add(1, Ordering::Relaxed));
        for judge in ["new", "last"] {
            self.write(&format!("clone/{judge}.json"), result);
            self.write(&format!("clone/{judge}.code"), code);
        }
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", &message]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn pushed(&self, result: &str, code: &str) -> String {
        let commit = self.commit(result, code);
        self.git(&["push", "--quiet", "origin", "HEAD:refs/heads/change"]);
        commit
    }

    fn run(&self, script: &str, args: &[&str]) -> Output {
        let args = args.iter().map(|arg| format!(" '{arg}'"));
        let line = format!("cd clone && exec '{script}'{}", args.collect::<String>());
        // The script turns the settings of the account off, so this leads it to the origin of the test.
        let url = format!("url.{}/origin.insteadOf", self.root().display());
        let set = [
            ("GH_TOKEN", "a-sign-in"),
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", &url),
            ("GIT_CONFIG_VALUE_0", "https://github.com/rojcarranza/dod"),
        ];
        start(&line, self.root(), &set)
    }

    /// The names of the results that reached origin.
    fn sent(&self) -> String {
        let format = "--format=%(refname:lstrip=2)";
        self.git(&[
            "--git-dir=../origin.git",
            "for-each-ref",
            format,
            "refs/heads/mac-result",
        ])
    }

    /// A file of the result of a commit, as origin has it.
    fn result(&self, commit: &str, file: &str) -> String {
        let file = format!("mac-result/{commit}:{file}");
        self.git(&["--git-dir=../origin.git", "show", &file])
    }
}

fn told(out: &Output) -> String {
    String::from_utf8([&out.stdout[..], &out.stderr].concat()).unwrap()
}

fn ended(out: &Output, code: i32, says: &str) {
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert!(told(out).contains(says), "no {says:?} in {}", told(out));
}

fn files(folder: PathBuf) -> usize {
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}

#[test]
fn own_mac_what_dod_found_is_sent_as_the_branch_of_the_commit() {
    let mac = Mac::new("own-mac-sent");
    let passes = mac.pushed(PASSED, "0");
    ended(&mac.run(CHECK, &[&passes]), 0, "dod passed");
    assert_eq!(mac.sent(), format!("mac-result/{passes}"));
    assert_eq!(mac.result(&passes, "new.json"), PASSED.trim());
    assert_eq!(
        mac.result(&passes, ""),
        format!("tree mac-result/{passes}:\n\nnew.json")
    );
    assert!(mac.read("ran").ends_with("mise exec\nnew dod\n"));

    // The commit's code runs in a home of its own, with no sign-in, and all of it goes at the end.
    let env = mac.read("env");
    let tmp = format!(
        "{}/tmp/",
        std::fs::canonicalize(mac.root()).unwrap().display()
    );
    for name in ["HOME", "CARGO_HOME", "RUSTUP_HOME", "TMPDIR"] {
        let mut lines = env.lines();
        let own = lines.any(|line| line.starts_with(&format!("{name}={tmp}")));
        assert!(own, "{name} in {env}");
    }
    assert!(!env.contains("a-sign-in"), "{env}");
    assert_eq!(files(mac.root().join("tmp")), 0);

    // dod's last release judges too, once there is one. A refusal is sent as well.
    mac.write("latest", &format!("{LIST}/tag/v0.1.0"));
    let refused = mac.commit(REFUSED, "1");
    mac.write("clone/new.json", PASSED);
    mac.write("clone/new.code", "0");
    mac.git(&["commit", "--quiet", "--all", "-m", "one judge refuses"]);
    let refused_by_one = mac.git(&["rev-parse", "HEAD"]);
    mac.git(&["push", "--quiet", "origin", "HEAD:refs/heads/change"]);
    ended(&mac.run(CHECK, &[&refused_by_one]), 1, "dod refused");
    assert_eq!(mac.result(&refused_by_one, "new.json"), PASSED.trim());
    assert_eq!(mac.result(&refused_by_one, "last.json"), REFUSED.trim());
    assert!(!mac.sent().contains(&refused), "{}", mac.sent());

    // A second run of one commit takes the place of the first, with no push that is forced.
    ended(&mac.run(CHECK, &[&passes]), 0, "dod passed");
    let branch = format!("mac-result/{passes}");
    let count = ["--git-dir=../origin.git", "rev-list", "--count", &branch];
    assert_eq!(mac.git(&count), "2");
    assert_eq!(mac.result(&passes, "last.json"), PASSED.trim());
}

// Issue #137: each kind of Mac has a build of mise of its own. The checksums are those that mise
// publishes for the release, in its SHASUMS256.txt.
#[test]
fn own_mac_each_kind_of_mac_holds_its_build_of_mise_to_the_published_checksum() {
    let mac = Mac::new("own-mac-builds");
    let commit = mac.pushed(PASSED, "0");
    let summed = mac.root().join("summed");
    let shasum = format!("#!/bin/sh\ncat >'{}'\n", summed.display());
    mac.0.program("shasum", &shasum);
    for (machine, build, sum) in [
        (
            "arm64",
            "arm64",
            "5c0511fd41caaf74e774a1dc87d6058ea179b0e1002a361902c54a3d9acec7d1",
        ),
        (
            "x86_64",
            "x64",
            "9017264b433617d345d56618fee7c6b1200076326e0fd903026e88a6e8685da8",
        ),
    ] {
        let uname = format!("#!/bin/sh\ncase $1 in -s) echo Darwin ;; *) echo {machine} ;; esac\n");
        mac.0.program("uname", &uname);
        ended(&mac.run(CHECK, &[&commit]), 0, "dod passed");
        let fetched = mac.read("fetched");
        let file = format!("/v2026.12.22/mise-v2026.12.22-macos-{build}");
        assert!(fetched.trim().ends_with(&file), "{fetched}");
        assert!(mac.read("summed").starts_with(sum), "{machine}");
    }
}

#[test]
fn own_mac_a_commit_that_may_not_run_here_is_refused_before_any_of_its_code_runs() {
    let mac = Mac::new("own-mac-refused");
    let good = mac.pushed(PASSED, "0");
    // A stranger's pull request, which every clone of this account fetches as if it were a branch.
    let fork = mac.commit(PASSED, "0");
    mac.git(&["push", "--quiet", "origin", "HEAD:refs/pull/5/head"]);
    let pulls = "+refs/pull/*/head:refs/remotes/origin/pr/*";
    mac.git(&["config", "--global", "remote.origin.fetch", pulls]);
    mac.git(&["fetch", "--quiet", "origin"]);
    assert_eq!(mac.git(&["rev-parse", "origin/pr/5"]), fork);
    let refuses = |args: &[&str], why: &str| {
        ended(&mac.run(CHECK, args), 2, why);
        assert_eq!(mac.read("ran"), "", "{why}");
        assert_eq!(mac.sent(), "", "{why}");
        assert_eq!(files(mac.root().join("tmp")), 0, "{why}");
    };
    refuses(&[&fork], "is on no branch of rojcarranza/dod");
    refuses(&[], "name one commit");
    refuses(&["no-such-branch"], "there is no commit no-such-branch");
    mac.write("system", "Linux\n");
    refuses(&[&good], "this is not a Mac");
    mac.write("system", "Darwin\n");
    mac.git(&[
        "config",
        "remote.origin.url",
        "https://github.com/octocat/dod.git",
    ]);
    refuses(
        &[&good],
        "origin is https://github.com/octocat/dod, and not",
    );
    mac.git(&[
        "config",
        "remote.origin.url",
        "https://github.com/rojcarranza/dod.git",
    ]);
    mac.write("latest", "https://github.com/login");
    refuses(
        &[&good],
        "GitHub does not say which release of dod is the last",
    );
    mac.write("latest", LIST);
    // Another program under the name of mise.
    mac.0
        .program("shasum", "#!/bin/sh\ncat >/dev/null\nexit 1\n");
    refuses(
        &[&good],
        "the mise that was downloaded has another checksum",
    );

    mac.git(&["checkout", "--quiet", "main"]);
    mac.commit(PASSED, "0");
    mac.git(&["push", "--quiet", "origin", "main"]);
    refuses(&[&good], "lacks main's newest commit");
}

#[test]
fn own_mac_a_commit_that_the_clone_lacks_is_judged_and_none_of_its_hooks_runs() {
    let mac = Mac::new("own-mac-hooks");
    // The account runs the hooks that a repository brings, and this commit brings one.
    let hook = "../clone/hooks/post-checkout";
    let hooked = mac.root().join("hooked");
    let text = format!("#!/bin/sh\necho hooked >>'{}'\n", hooked.display());
    std::fs::create_dir(mac.root().join("clone/hooks")).unwrap();
    mac.0.program(hook, &text);
    let commit = mac.pushed(PASSED, "0");
    // Another computer pushed it.
    mac.git(&["checkout", "--quiet", "main"]);
    mac.git(&["branch", "--quiet", "-D", "change"]);
    mac.git(&["update-ref", "-d", "refs/remotes/origin/change"]);
    mac.git(&["reflog", "expire", "--expire=now", "--all"]);
    mac.git(&["gc", "--quiet", "--prune=now"]);
    assert_eq!(mac.git(&["rev-list", "--all", "--count"]), "1");
    mac.git(&["config", "--global", "core.hooksPath", "hooks"]);
    ended(&mac.run(CHECK, &[&commit]), 0, "dod passed");
    assert_eq!(mac.sent(), format!("mac-result/{commit}"));
    assert!(!hooked.exists());
}

#[test]
fn own_mac_a_result_that_names_the_computer_the_account_or_a_home_folder_is_not_sent() {
    let mac = Mac::new("own-mac-names");
    let home = format!("{}/notes", mac.root().display());
    for name in [
        "as robin did",
        "on ROBINS-MAC.",
        "Robin's Mac Pro",
        "robins-mac-pro.local",
        "/Users/someone/dod",
        &home,
    ] {
        let mut result: Value = serde_json::from_str(REFUSED).unwrap();
        result["issues"][0]["saw"] = name.into();
        let commit = mac.pushed(&result.to_string(), "1");
        let out = mac.run(CHECK, &[&commit]);
        ended(&out, 2, "so nothing was sent");
        assert!(told(&out).contains(name), "{}", told(&out));
        assert_eq!(mac.sent(), "", "{name}");
    }
    // A word that only holds one of the names is none.
    let mut result: Value = serde_json::from_str(REFUSED).unwrap();
    result["issues"][0]["saw"] = "robinson/dod".into();
    let commit = mac.pushed(&result.to_string(), "1");
    ended(&mac.run(CHECK, &[&commit]), 1, "dod refused");
}

#[test]
fn own_mac_four_tests_run_at_once_and_each_build_runs_four_jobs() {
    let mac = Mac::new("own-mac-jobs");
    let commit = mac.pushed(PASSED, "0");
    ended(&mac.run(CHECK, &[&commit]), 0, "dod passed");
    let builds: Table = mac.read("config.toml").parse().unwrap();
    assert_eq!(builds["build"]["jobs"].as_integer(), Some(4), "{builds}");
    // dod starts a test layer with none of cargo-nextest's variables, so only its file reaches it.
    let tests: Table = NEXTEST.parse().unwrap();
    let groups = tests["test-groups"].as_table().unwrap();
    let overrides = &tests["profile"]["default"]["overrides"];
    let grouped = overrides
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one.get("test-group").is_some());
    let grouped: Vec<_> = grouped.collect();
    // The first override that names a group for a test is the one that counts.
    let [every_test] = grouped[..] else {
        panic!("{overrides}");
    };
    assert_eq!(
        every_test["platform"].as_str(),
        Some("cfg(target_os = \"macos\")")
    );
    assert_eq!(every_test["filter"].as_str(), Some("all()"));
    let group = every_test["test-group"].as_str().unwrap();
    assert_eq!(groups[group]["max-threads"].as_integer(), Some(4));
}

// With 1 the script would say that dod refused the commit and that its result was sent.
#[test]
fn own_mac_a_step_that_fails_ends_with_the_code_for_nothing_sent() {
    let mac = Mac::new("own-mac-fails");
    let commit = mac.pushed(REFUSED, "1");
    // After dod judged the commit, and before anything is sent.
    mac.0.program("scutil", "#!/bin/sh\nexit 1\n");
    ended(&mac.run(CHECK, &[&commit]), 2, "nothing was sent");
    assert!(mac.read("ran").ends_with("new dod\n"));
    assert_eq!(mac.sent(), "");
    assert_eq!(files(mac.root().join("tmp")), 0);
}

/// Sends a result as another computer would, with one file too many.
fn send(commit: &str) -> String {
    format!(
        "git checkout --quiet --orphan \"result-$$\"
git rm -rfq --cached .
echo no >notes.md
git add -f new.json notes.md
git commit --quiet -m result
git push --quiet origin HEAD:refs/heads/mac-result/{commit}
git checkout --quiet --force change
"
    )
}

#[test]
fn own_mac_the_gate_takes_the_result_of_its_commit_alone_and_waits_no_longer_than_told() {
    let mac = Mac::new("own-mac-waits");
    let older = mac.pushed(PASSED, "0");
    let commit = mac.pushed(REFUSED, "1");
    let results = mac.root().join("results");
    let folder = results.to_str().unwrap();
    let never = "#!/bin/sh\necho slept\nexit 1\n";
    mac.0.program("sleep", never);

    // An older commit's result is there, and says nothing of this one.
    let out = start(&format!("cd clone\n{}", send(&older)), mac.root(), &[]);
    assert!(out.status.success(), "{out:?}");
    let out = mac.run(WAIT, &[&commit, folder, "0"]);
    ended(&out, 0, "No result came from the own Mac.");
    assert!(!told(&out).contains("slept"), "{}", told(&out));
    assert_eq!(files(results.clone()), 0);

    // It comes while the gate waits.
    mac.0
        .program("sleep", &format!("#!/bin/sh\nset -e\n{}", send(&commit)));
    let out = mac.run(WAIT, &[&commit, folder, "300"]);
    ended(&out, 0, "The own Mac gave a result of the new dod.");
    assert_eq!(mac.read("results/new/own-mac/result.json"), REFUSED);
    assert_eq!(files(results.join("new/own-mac")), 1);
    assert_eq!(files(results.clone()), 1);
    // dod reads from the same clone whether the commit holds main.
    assert_eq!(mac.git(&["rev-parse", "--is-shallow-repository"]), "false");

    // Linux refused, so the step of the gate waits for nothing, and takes what is there.
    std::fs::remove_dir_all(&results).unwrap();
    let scripts = Path::new(WAIT).parent().unwrap().display();
    let wait = step(GATE, "- name: Wait for the own Mac").replace("scripts/", "../scripts/");
    std::os::unix::fs::symlink(scripts.to_string(), mac.root().join("scripts")).unwrap();
    let set = [("HEAD_SHA", &*commit), ("MINUTES", "0")];
    let out = start(&format!("cd clone\n{wait}"), mac.root(), &set);
    ended(&out, 0, "The own Mac gave a result of the new dod.");
    assert_eq!(mac.read("results/new/own-mac/result.json"), REFUSED);

    // No result of a commit that lacks main can pass, so nothing is left to wait for.
    mac.0.program("sleep", never);
    let next = mac.pushed(PASSED, "0");
    mac.git(&["checkout", "--quiet", "main"]);
    mac.commit(PASSED, "0");
    mac.git(&["push", "--quiet", "origin", "main"]);
    let out = mac.run(WAIT, &[&next, folder, "300"]);
    ended(&out, 0, "main moved on");
    assert_eq!(files(results), 1);
}

#[test]
fn own_mac_githubs_mac_judges_the_change_of_a_fork_alone() {
    let script = step(GATE, "- id: last");
    for (head, systems) in [
        ("sample/sample", "systems=[\"linux\"]"),
        ("octocat/sample", "systems=[\"linux\", \"macos\"]"),
    ] {
        let folder = Folder::new("own-mac-fork", "gh", GH);
        let set = [("GH_REPO", "sample/sample"), ("HEAD_REPO", head)];
        let out = start(&script, &folder.0, &set);
        assert!(out.status.success(), "{out:?}");
        let output = std::fs::read_to_string(folder.0.join("output")).unwrap();
        assert!(output.lines().any(|line| line == systems), "{output}");
    }
}

#[test]
fn own_mac_the_samples_on_githubs_mac_get_the_pinned_rust() {
    // What rustup says in a project that pins a release, on a Mac whose default is another one.
    let rustup = r#"#!/bin/sh
case $* in
"show active-toolchain") echo "1.100.1-aarch64-apple-darwin (overridden by '/dod/rust-toolchain.toml')" ;;
"default "*) echo "$2" >"$RUNNER_TEMP/default" ;;
esac
"#;
    let folder = Folder::new("own-mac-rust", "rustup", rustup);
    let out = start(
        &step(MAIN, "- name: Install the pinned Rust"),
        &folder.0,
        &[],
    );
    assert!(out.status.success(), "{out:?}");
    let default = std::fs::read_to_string(folder.0.join("default")).unwrap();
    assert_eq!(default, "1.100.1-aarch64-apple-darwin\n");
}

/// Has `gh api` answer for this path of the project.
fn answer(folder: &Folder, path: &str, with: &Value) {
    let name = format!("repos/sample/sample/{path}").replace(['/', '?'], "_");
    std::fs::create_dir_all(folder.0.join("api")).unwrap();
    std::fs::write(folder.0.join("api").join(name + ".json"), with.to_string()).unwrap();
}

#[test]
fn own_mac_a_release_waits_for_githubs_mac_to_pass_its_commit() {
    let script = step(RELEASE, "- name: Ask what GitHub's Mac found");
    let folder = Folder::new("own-mac-release", "gh", GH);
    let commit = "b795bc2247c933d69f3cdc601cb6b1efc97b89ae";
    let recorded: Value = serde_json::from_str(RUNS).unwrap();
    let path = format!("actions/workflows/main.yml/runs?branch=main&event=push&head_sha={commit}");
    let set = [("GH_REPO", "sample/sample"), ("GITHUB_SHA", commit)];
    let ask = |edit: fn(&mut Value)| {
        let mut runs = recorded.clone();
        edit(&mut runs["workflow_runs"]);
        answer(&folder, &path, &runs);
        start(&script, &folder.0, &set)
    };
    ended(&ask(|_| {}), 0, "");
    // The newest run comes first, and the one below it passed.
    ended(
        &ask(|runs| runs[0]["conclusion"] = "failure".into()),
        1,
        "is: failure.",
    );
    let waits = ask(|runs| {
        runs[0]["conclusion"] = Value::Null;
        runs[0]["status"] = "in_progress".into();
    });
    ended(&waits, 1, "is: in_progress.");
    ended(&ask(|runs| *runs = json!([])), 1, "is: missing.");
    // GitHub does not answer.
    std::fs::remove_dir_all(folder.0.join("api")).unwrap();
    assert!(!start(&script, &folder.0, &set).status.success());
}

#[test]
fn own_mac_only_the_results_that_no_gate_reads_again_are_deleted() {
    let script = step(MAC_RESULTS, "- name: Delete the results");
    let folder = Folder::new("own-mac-tidy", "gh", GH);
    let open: Value = serde_json::from_str(PULL_REQUEST).unwrap();
    let mut open = if open.is_array() {
        open[0].clone()
    } else {
        open
    };
    open["state"] = "open".into();
    open["merged_at"] = Value::Null;
    let mut merged = open.clone();
    merged["state"] = "closed".into();
    merged["merged_at"] = "2026-12-26T09:06:07Z".into();
    let sha = |digit: &str| digit.repeat(40);
    let pulls = [
        ("a", json!([merged])),
        ("b", json!([open])),
        ("d", json!([])),
        ("e", json!([merged, open])),
    ];
    // Of the commit c no branch is left.
    let refs = ["a", "b", "c", "d", "e"]
        .map(|digit| json!({"ref": format!("refs/heads/mac-result/{}", sha(digit))}));
    answer(&folder, "git/matching-refs/heads/mac-result/", &json!(refs));
    for (digit, pulls) in &pulls {
        answer(&folder, &format!("commits/{}/pulls", sha(digit)), pulls);
    }
    let set = [("REPO", "repos/sample/sample")];
    let deleted = || std::fs::read_to_string(folder.0.join("deleted")).unwrap_or_default();

    // GitHub does not say which commits are the newest, so any result may still be read.
    let out = start(&script, &folder.0, &set);
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(deleted(), "");

    let branches = pulls.map(|(digit, _)| json!({"commit": {"sha": sha(digit)}}));
    answer(&folder, "branches?per_page=100", &json!(branches));
    let out = start(&script, &folder.0, &set);
    assert!(out.status.success(), "{out:?}");
    let gone = ["a", "c"].map(|digit| {
        format!(
            "repos/sample/sample/git/refs/heads/mac-result/{}\n",
            sha(digit)
        )
    });
    assert_eq!(deleted(), gone.concat());
}

/// One thing that a change does to a path.
#[derive(Clone, Copy)]
enum Does {
    /// The path holds this file of this mode from then on.
    Puts(&'static str, &'static str),
    Deletes(&'static str),
    Moves(&'static str, &'static str),
}

use Does::{Deletes, Moves, Puts};

const PLAIN: &str = "100644";
const PROGRAM: &str = "100755";
const LINK: &str = "120000";
const MODULE: &str = "160000";

/// What main holds beside the scripts, each with its mode.
const HELD: [(&str, &str); 13] = [
    (PLAIN, "README.md"),
    (PLAIN, "CHANGELOG.md"),
    (PLAIN, "VISION.md"),
    (PLAIN, "SECURITY.md"),
    (PLAIN, "AGENTS.md"),
    (PLAIN, "CLAUDE.md"),
    (PLAIN, "docs/a.md"),
    (PLAIN, "docs/deep/b.md"),
    (PROGRAM, "docs/run.md"),
    (LINK, "docs/link.md"),
    (PLAIN, "standard/block.md"),
    (PLAIN, "skill/dod/SKILL.md"),
    (PLAIN, "crates/dod/src/main.rs"),
];

/// Each with whether decision 0017 calls it a change to documents.
const DONE: [(Does, bool); 31] = [
    (Puts(PLAIN, "README.md"), true),
    (Puts(PLAIN, "CHANGELOG.md"), true),
    (Puts(PLAIN, "VISION.md"), true),
    (Puts(PLAIN, "SECURITY.md"), true),
    (Deletes("SECURITY.md"), true),
    (Puts(PLAIN, "docs/a.md"), true),
    (Puts(PLAIN, "docs/new.md"), true),
    (Puts(PLAIN, "docs/new/er/c.md"), true),
    (Puts(PLAIN, "docs/with a space\nand a line.md"), true),
    (Deletes("docs/deep/b.md"), true),
    (Moves("docs/a.md", "docs/moved.md"), true),
    (Puts(PLAIN, "AGENTS.md"), false),
    (Puts(PLAIN, "CLAUDE.md"), false),
    (Puts(PLAIN, "standard/block.md"), false),
    (Puts(PLAIN, "skill/dod/SKILL.md"), false),
    (Puts(PLAIN, "crates/dod/src/main.rs"), false),
    (Puts(PLAIN, "crates/dod/tests/notes.md"), false),
    (Puts(PLAIN, "notes.md"), false),
    (Puts(PLAIN, "docs/data.json"), false),
    (Puts(PLAIN, "docs/shouts.MD"), false),
    (Puts(PLAIN, "docsx/a.md"), false),
    (Puts(PLAIN, "crates/docs/a.md"), false),
    (Puts(PLAIN, "docs/run.md"), false),
    (Puts(PROGRAM, "docs/a.md"), false),
    (Puts(LINK, "docs/a.md"), false),
    (Puts(PLAIN, "docs/link.md"), false),
    (Deletes("docs/link.md"), false),
    (Puts(LINK, "docs/new-link.md"), false),
    (Puts(MODULE, "docs/module.md"), false),
    (Moves("crates/dod/src/main.rs", "docs/main.md"), false),
    (Moves("docs/a.md", "a.md"), false),
];

impl Does {
    fn paths(self) -> Vec<&'static str> {
        match self {
            Puts(_, path) | Deletes(path) => vec![path],
            Moves(from, to) => vec![from, to],
        }
    }
}

impl Mac {
    /// A clone whose main holds `HELD`, with a result of both judges that is a whole pass on Linux.
    fn with_documents(name: &str) -> Self {
        let mac = Self::new(name);
        mac.git(&["checkout", "--quiet", "main"]);
        for (mode, path) in HELD {
            mac.put(mode, path, path);
        }
        mac.git(&["commit", "--quiet", "-m", "what main holds"]);
        mac.git(&["push", "--quiet", "origin", "main"]);
        mac
    }

    fn put(&self, mode: &str, path: &str, text: &str) {
        let object = match mode {
            MODULE => self.git(&["rev-parse", "HEAD"]),
            _ => {
                self.write("blob", text);
                self.git(&["hash-object", "-w", "../blob"])
            }
        };
        let entry = format!("{mode},{object},{path}");
        self.git(&["update-index", "--add", "--cacheinfo", &entry]);
    }

    /// A commit on main that does all of these.
    fn doing(&self, all: &[Does]) -> String {
        self.git(&["read-tree", "main"]);
        for does in all {
            match *does {
                Puts(mode, path) => self.put(mode, path, "what the change writes\n"),
                Deletes(path) => {
                    self.git(&["update-index", "--force-remove", path]);
                }
                Moves(from, to) => {
                    self.git(&["update-index", "--force-remove", from]);
                    self.put(PLAIN, to, from);
                }
            }
        }
        let tree = self.git(&["write-tree"]);
        self.git(&["commit-tree", &tree, "-p", "main", "-m", "a change"])
    }

    /// The result that each judge leaves of a whole pass of `commit` on Linux, changed by `with`.
    fn results(&self, commit: &str, judges: &[&str], with: impl Fn(&mut Value)) {
        std::fs::remove_dir_all(self.root().join("results")).ok();
        let mut result: Value = serde_json::from_str(PASSED).unwrap();
        result["commit"] = commit.into();
        result["main"] = self.git(&["rev-parse", "main"]).into();
        result["system"] = "linux-x86_64".into();
        result["stages"] = "all".into();
        result["verdict"] = "done".into();
        result["uncommitted"] = false.into();
        with(&mut result);
        for judge in judges {
            let file = format!("results/{judge}/{judge}-linux/result.json");
            self.write(&file, &result.to_string());
        }
    }

    /// What `scripts/documents-alone.sh` says, and the comment that it left.
    fn alone(&self, commit: &str, release: &str) -> (bool, String, String) {
        std::fs::remove_file(self.root().join("comment.md")).ok();
        let script = "scripts/documents-alone.sh";
        let out = self.run(script, &[commit, "../results", release, "../comment.md"]);
        let code = out.status.code();
        assert!(matches!(code, Some(0 | 1)), "{out:?}");
        (code == Some(0), told(&out), self.read("comment.md"))
    }
}

// Rule R11 and decision 0017, on every change of one of `DONE`, and of two where one is to documents.
#[test]
fn own_mac_only_a_change_to_documents_alone_needs_no_result_of_it() {
    let mac = Mac::with_documents("own-mac-documents");
    let mut cases: Vec<Vec<(Does, bool)>> = DONE.iter().map(|done| vec![*done]).collect();
    for (at, first) in DONE.iter().enumerate() {
        for second in &DONE[at + 1..] {
            let taken = first.0.paths();
            let has_document = first.1 || second.1;
            if has_document && !second.0.paths().iter().any(|path| taken.contains(path)) {
                cases.push(vec![*first, *second]);
            }
        }
    }
    assert!(cases.len() > 250, "{}", cases.len());
    for case in cases {
        let all: Vec<Does> = case.iter().map(|(does, _)| *does).collect();
        let commit = mac.doing(&all);
        mac.results(&commit, &["new", "last"], |_| {});
        let (passes, says, comment) = mac.alone(&commit, "v0.1.0");
        let paths: Vec<_> = all.iter().map(|does| does.paths()).collect();
        let expected = case.iter().all(|(_, is_document)| *is_document);
        assert_eq!(passes, expected, "{paths:?}: {says}");
        assert_eq!(!comment.is_empty(), expected, "{paths:?}: {comment}");
    }
}

#[test]
fn own_mac_documents_wait_for_it_unless_both_judges_passed_them_beside_mains_newest() {
    let mac = Mac::with_documents("own-mac-unsure");
    let commit = mac.doing(&[Puts(PLAIN, "docs/a.md")]);
    let waits = |release: &str, why: &str| {
        let (passes, says, comment) = mac.alone(&commit, release);
        assert!(!passes, "{why}: {says}");
        assert!(says.contains(why), "no {why:?} in {says}");
        assert_eq!(comment, "", "{why}");
    };

    // The comment names Linux as the one system, and says why.
    mac.results(&commit, &["new", "last"], |_| {});
    let (passes, says, comment) = mac.alone(&commit, "v0.1.0");
    assert!(passes, "{says}");
    let mut lines = comment.lines();
    assert_eq!(lines.next(), Some("<!-- dod -->"));
    let heading = "### ✅ Passed on Linux: the change touches documents alone";
    assert_eq!(lines.next(), Some(heading));
    assert!(comment.contains("Both of dod's judges passed it on Linux. No Mac judged it"));
    mac.results(&commit, &["new"], |_| {});
    let (passes, says, comment) = mac.alone(&commit, "none");
    assert!(passes, "{says}");
    assert!(comment.contains("dod has no release yet"), "{comment}");

    waits("v0.1.0", "not one result of the last dod");
    waits("", "which release of dod is the last");
    for (key, value) in [
        ("commit", json!("0".repeat(40))),
        ("main", json!(commit.clone())),
        ("uncommitted", json!(true)),
        ("stages", json!("static")),
        ("system", json!("macos-aarch64")),
        ("verdict", json!("not done")),
    ] {
        mac.results(&commit, &["new"], |result| result[key] = value.clone());
        waits("none", "is no whole pass of this commit on Linux");
    }
    // Lines that only `dod join` judges.
    mac.results(&commit, &["new"], |result| {
        result["checks"][0]["lines"] = json!({"files": [], "whole": []});
    });
    waits("none", "is no whole pass of this commit on Linux");
    mac.results(&commit, &["new"], |_| {});
    mac.write("results/new/other/result.json", "{}");
    waits("none", "not one result of the new dod");

    mac.results(&commit, &["new"], |_| {});
    let empty = mac.doing(&[]);
    let (passes, says, _) = mac.alone(&empty, "none");
    assert!(!passes && says.contains("it changes no file"), "{says}");
    mac.git(&["checkout", "--quiet", "--force", "main"]);
    mac.commit(PASSED, "0");
    mac.git(&["push", "--quiet", "origin", "main"]);
    waits("none", "does not hold main's newest commit");
    mac.git(&["remote", "set-url", "origin", "../nowhere.git"]);
    waits(
        "none",
        "GitHub does not say which commit of main is the newest",
    );
}

// The order that `proofs/tla/R11.documents.cfg` finds: the Mac is left out for a change that holds more
// than documents. The step of the gate is run as it stands in the workflow.
#[test]
fn replay_r11_a_change_with_another_file_gets_no_pass_without_the_own_mac() {
    let mac = Mac::with_documents("own-mac-replay");
    let script = step(GATE, "- name: Take documents alone without the own Mac");
    let took = |commit: &str| {
        mac.results(commit, &["new"], |_| {});
        for file in ["output", "report.md", "summary.md"] {
            std::fs::remove_file(mac.root().join(file)).ok();
        }
        let root = mac.root().display().to_string();
        let set = [("HEAD_SHA", commit), ("RELEASE", "none")];
        // The runner's folder for temporary files is the one above the clone.
        let out = start(&format!("cd clone\n{script}"), mac.root(), &set);
        assert!(out.status.success(), "{root}: {out:?}");
        (
            mac.read("output"),
            mac.read("report.md"),
            mac.read("summary.md"),
        )
    };
    let documents = mac.doing(&[Puts(PLAIN, "docs/a.md")]);
    let (output, report, summary) = took(&documents);
    assert_eq!(output, "alone=true\n");
    assert!(report.contains("Passed on Linux"), "{report}");
    assert_eq!(summary, report);
    let with_code = mac.doing(&[
        Puts(PLAIN, "docs/a.md"),
        Puts(PLAIN, "crates/dod/src/main.rs"),
    ]);
    assert_eq!(took(&with_code), Default::default());

    // The step that takes them runs only once Linux passed the change, and only where it did not, the
    // gate waits for the Mac and asks `dod join`.
    for (name, condition) in [
        (
            "Take documents alone without the own Mac",
            "if: env.OWN_MAC && needs.check.result == 'success'",
        ),
        (
            "Wait for the own Mac",
            "if: env.OWN_MAC && !steps.documents.outputs.alone",
        ),
        (
            "Judge the change over every system",
            "if: ${{ !cancelled() && !steps.documents.outputs.alone }}",
        ),
    ] {
        let (_, own) = GATE.split_once(&format!("- name: {name}\n")).unwrap();
        let (head, _) = own.split_once("run: |").unwrap();
        assert!(head.lines().any(|line| line.trim() == condition), "{head}");
    }
}
