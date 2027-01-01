//! Piece 13 of the build plan: what dod reads from GitHub (SET-1, MRG-3, RUN-4), judged against
//! recorded answers. Every sample names its rule and expects its result and reason (TST-1, TST-2).

mod common;
mod gate;
mod host;
mod json;
mod offline;
mod path;
mod refused;
mod tested;

use std::os::unix::fs::symlink;
use std::os::unix::process::ExitStatusExt;
use std::process::Command;

use common::*;
use gate::gate;
use host::answer;
use json::{check_of, with_json};
use offline::{NO_MAIN, go_offline};
use path::{on_path, only_git};
use refused::Refused;
use serde_json::{Value, json};
use tested::{DOUBLE, tested, tested_beside};

const BLOCK: &str = include_str!("../../../standard/block.md");
const OWN: &str = concat!("v", env!("CARGO_PKG_VERSION"));
/// A release that dod never catches up with, so that raising dod's version breaks no test.
const NEWER: &str = "v1000.0.0";
/// A ruleset that blocks deletions and force pushes, and requires no check.
const RULES_NO_CHECK: &str = include_str!("github/rules-no-check.json");
/// A branch that classic branch protection holds, and one that nothing holds.
const BRANCH_CLASSIC: &str = include_str!("github/branch-classic.json");
const BRANCH_NO_RULE: &str = include_str!("github/branch-no-rule.json");
/// As GitHub's documentation of its limits gives it, with the address a computer asked from.
const LIMITED: &str = r#"{"message": "API rate limit exceeded for 203.0.113.7. (But here's the good news: Authenticated requests get a higher rate limit. Check out the documentation for more details.)"}"#;

const MAIN: &str = "sample/sample/branches/main";
const ISSUE_1: &str = "sample/sample/issues/1";
const RULES_ON_MAIN: &str = "sample/sample/rules/branches/main";
/// The verdict on a project of documents alone that meets every other rule. It has no test for its
/// issue to name.
const ALL_BUT_ASKED: &[&str] = &["what was asked for"];
const TO_READ_IT: &str = "set GH_TOKEN to a token that can read the project, then run dod again";
/// GitHub's own words for this hold the address that was asked from.
const NOT_SHOWN: &str = "GitHub shows nothing there, or only to a token that may read it (404)";

const NOT_HELD: &str = "the checked-out commit lacks main's newest commit on GitHub, ";

/// Why dod got no answer from a page or the API of GitHub once the sample is offline.
const OFFLINE: &str = "GitHub gave no answer: its name cannot be looked up (curl 6)";

/// GitHub sends the question for dod's newest release on to this page under `releases`.
fn answer_release(sample: &Sample, page: &str) {
    let page = format!("https://github.com/rojcarranza/dod/releases{page}");
    answer(sample, "rojcarranza/dod/releases/latest", 200, &page);
}

/// The default branch of the project has this name, and this as its newest commit.
fn answer_head(sample: &Sample, branch: &str, newest: &str) {
    let answer = format!("0\n{}", head(branch, newest));
    std::fs::write(github(&sample.root).join("ls-remote"), answer).unwrap();
}

fn released(sample: &Sample, tag: &str) {
    answer_release(sample, &format!("/tag/{tag}"));
}

/// What an older dod says in place of each result.
fn older() -> String {
    let own = env!("CARGO_PKG_VERSION");
    format!("not run: dod {own} is older than its newest release, {NEWER}")
}

fn go_online(sample: &Sample) {
    std::fs::remove_file(github(&sample.root).join("offline")).unwrap();
}

/// A project of documents, whose rule file has a word of the standard's block changed.
fn with_a_changed_block() -> Sample {
    let rules = format!(
        "- Setup: `git clone`\n- Single file: `cat`\n\n{}",
        BLOCK.replace("95%", "80%")
    );
    Sample::new(&[("AGENTS.md", &rules)])
}

fn listed(run: &Run) -> Vec<&str> {
    let listed = |line: &'static str| move |l| str::strip_prefix(l, line);
    run.out.lines().filter_map(listed("  ·   ")).collect()
}

const CHANGED: &str = "the standard's block was changed at line 18 of AGENTS.md. It says:";

/// The newest commit of a branch of the sample.
fn commit(sample: &Sample, name: &str) -> String {
    sample.git(&["rev-parse", name]).trim().into()
}

/// Commits these files on the sample's main, which is GitHub's, and goes back to the change.
fn main_moves_on(sample: &Sample, files: &[(&str, &str)]) -> String {
    main_moves_on_at(sample, "main", files)
}

fn main_moves_on_at(sample: &Sample, main: &str, files: &[(&str, &str)]) -> String {
    sample.git(&["switch", "--quiet", main]);
    sample.commit(files);
    sample.git(&["switch", "--quiet", "change"]);
    commit(sample, main)
}

// SET-1.
#[test]
fn r12_a_dod_older_than_its_newest_release_judges_nothing() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    let format = "format: fail: rustfmt would change or cannot read the code";
    gate(&sample).expect(1, format);
    released(&sample, NEWER);
    let (run, report) = with_json(&sample, &["check"]);
    let older = older();
    for rule in [
        "rule file",
        "format",
        "lint",
        "types",
        "files",
        "secrets",
        "proven merge",
        "release",
        "tests run",
        "coverage",
        "what was asked for",
    ] {
        run.expect(1, &format!("{rule}: {older}"));
    }
    for line in [
        &older.replace("not run", "  saw"),
        "  cause: every project answers to the newest version of the standard, so an older dod judges nothing",
        &format!("  write: install the release {NEWER} of dod, then run dod again"),
        "not done  1 to fix, 0 of 14 rules met",
        &format!("newest release of dod: {NEWER}"),
        "refused",
    ] {
        run.expect(1, line);
    }
    assert_eq!(listed(&run), [""; 0], "{}", run.out);
    assert_eq!(
        report["newest_release"],
        json!({"this_dod": "older", "tag": NEWER})
    );
}

// SET-1 for the other command that judges.
#[test]
fn set_1_only_the_newest_dod_judges_a_tag() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let tag = || run(&sample.root, &["release", "v1.1.0"], &[]);
    let judged =
        "release: fail: no tracked Cargo.toml, pyproject.toml or VERSION file gives a version";
    tag().expect(1, judged);
    released(&sample, NEWER);
    let refused = tag();
    refused.expect(1, &format!("release: {}", older()));
    assert!(!refused.out.contains(judged), "{}", refused.out);
    go_offline(&sample);
    tag().expect(
        1,
        &format!("release: not run: dod could not learn its newest release: {OFFLINE}"),
    );
}

// Both sides of the limit: its own version is no newer one, and a project whose only releases are
// drafts or trial releases has none out for everyone. GitHub then sends the question on to the list.
#[test]
fn set_1_a_release_that_is_not_newer_or_not_out_refuses_nothing() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    released(&sample, OWN);
    let run = gate(&sample);
    run.expect(1, &format!("newest release of dod: {OWN}"));
    run.refuses(1, ALL_BUT_ASKED);
    answer_release(&sample, "");
    let run = gate(&sample);
    run.expect(1, "newest release of dod: none yet");
    run.refuses(1, ALL_BUT_ASKED);
}

// RUN-4: with the network off, only the checks that read the host read as not run.
#[test]
fn r12_an_offline_dod_says_so_and_lists_no_change_to_the_block() {
    let sample = with_a_changed_block();
    let online = gate(&sample);
    online.refuses(1, ALL_BUT_ASKED);
    assert_eq!(listed(&online), [CHANGED], "{}", online.out);

    go_offline(&sample);
    let run = gate(&sample);
    for line in [
        "rule file: pass: both markers of the standard's block stand in order in AGENTS.md",
        "format: does not apply: no Rust, Shell or Python file is tracked",
        &format!("proven merge: not run: dod could not read main's newest commit: {NO_MAIN}"),
        "newest release of dod: not known, so no change to the standard's block in AGENTS.md is listed",
        "✗ proven merge  1 to fix",
        "✗ what was asked for  needs 1",
        "refused",
    ] {
        run.expect(1, line);
    }
    assert_eq!(listed(&run), [""; 0], "{}", run.out);

    // What needs no host is judged as ever.
    for (code, left) in [
        (
            FORMATTED,
            &[
                "proven merge",
                "tests run",
                "coverage",
                "what was asked for",
            ][..],
        ),
        (
            UNFORMATTED,
            &["proven merge", "format", "coverage", "what was asked for"],
        ),
    ] {
        let sample = Sample::package(&[("src/lib.rs", code)]);
        go_offline(&sample);
        gate(&sample).refuses(1, left);
    }

    // The same for a rule file that has no block at all.
    let sample = Sample::new(&[("AGENTS.md", "- Setup: `git clone`\n")]);
    let block = "AGENTS.md does not hold the standard's block";
    assert!(listed(&gate(&sample)).contains(&block));
    go_offline(&sample);
    assert!(!listed(&gate(&sample)).contains(&block));
}

// RUN-4 for the tests, which cost the most to go without.
#[test]
fn run_4_the_tests_run_with_the_network_off() {
    let sample = tested(&[]);
    go_offline(&sample);
    let run = gate(&sample);
    for line in [
        &format!("proven merge: not run: dod could not read main's newest commit: {NO_MAIN}"),
        "tests run, unit: pass: tests that passed: 1",
        "tests run, property: pass: tests that passed: 1, each on 256 generated inputs or more",
        "tests run, end-to-end: pass: tests that passed: 1",
        // Only main's run says how a layer went that waits for the merge.
        &format!(
            "tests run, model: not run: dod could not read main's run of models.yml: {NO_MAIN}"
        ),
        "✗ proven merge  1 to fix",
        "✗ what was asked for  needs 1",
        "✗ tests run  1 to fix",
        "refused",
    ] {
        run.expect(1, line);
    }
    sample
        .check()
        .expect(0, "the first stage passes. The gate is `dod check`");
}

#[test]
fn r10_a_branch_behind_main_refuses_until_it_holds_main() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let newest = main_moves_on(&sample, &[("more.md", "More words.\n")]);
    let run = gate(&sample);
    for line in [
        &format!("proven merge: fail: {NOT_HELD}{newest}"),
        "  cause: main moved on after the branch began, and two changes that pass alone can fail together",
        "  write: run `git fetch origin main`, bring the branch up to date with origin/main, then run dod check again",
        "✗ proven merge  1 to fix",
        "not done  2 to fix, 4 of 6 rules met",
    ] {
        run.expect(1, line);
    }
    sample.git(&["merge", "--quiet", "--no-edit", "main"]);
    let run = gate(&sample);
    run.refuses(1, ALL_BUT_ASKED);
    run.expect(1, "not done  1 to fix, 5 of 6 rules met");
}

// The cheat: never fetch, so that main looks the same here as when the branch began.
#[test]
fn r10_a_main_that_was_never_fetched_still_refuses() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let elsewhere = "fec9592b046df676f7c268af67bdcfcd6b6f56fa";
    answer_head(&sample, "main", elsewhere);
    let run = gate(&sample);
    run.expect(1, &format!("proven merge: fail: {NOT_HELD}{elsewhere}"));
}

/// What `cargo clippy` finds in this, and no other finding.
const FINDING: &str = "pub fn one() -> u32 {\n    return 1;\n}\n";
const ONE_NEW: &str = "lint: fail: findings that main lacks: 1";

// The cheat: have this computer take the change itself for origin's main, so that each of its
// findings looks like an old one.
#[test]
fn r2_the_main_that_github_names_judges_and_not_the_one_this_computer_holds() {
    let sample = Sample::package(&[("src/lib.rs", FINDING)]);
    gate(&sample).expect(1, ONE_NEW);
    sample.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(1, ONE_NEW);
    assert_eq!(report["main"], commit(&sample, "main"));
}

// The cheat: where the default branch is master, push the change as a branch named main too.
#[test]
fn r2_a_pushed_branch_named_main_does_not_stand_in_for_the_default_one() {
    let sample = Sample::package(&[("src/lib.rs", FINDING)]);
    sample.git(&["branch", "--quiet", "--move", "main", "master"]);
    let newest = commit(&sample, "master");
    let change = commit(&sample, "change");
    default_branch(&sample, "master", &newest);
    sample.git(&["update-ref", "refs/remotes/origin/main", &change]);
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(1, ONE_NEW);
    assert_eq!(report["main"], newest);

    // The same beside a master that moved on, where this computer's own refs name the main.
    main_moves_on_at(&sample, "master", &[("notes.md", "Words only.\n")]);
    default_branch(&sample, "master", &commit(&sample, "master"));
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(1, ONE_NEW);
    assert_eq!(report["main"], newest);
}

// The cheat: tell this computer's Git that the change has main's newest commit as a parent.
#[test]
fn r10_a_history_rewritten_on_this_computer_alone_still_refuses() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let newest = main_moves_on(&sample, &[("more.md", "More words.\n")]);
    let behind = format!("proven merge: fail: {NOT_HELD}{newest}");
    let (change, parent) = (commit(&sample, "change"), commit(&sample, "change^"));
    sample.git(&["replace", "--graft", &change, &parent, &newest]);
    gate(&sample).expect(1, &behind);
    sample.git(&["replace", "--delete", &change]);
    let grafts = sample.root.join(".git/info/grafts");
    std::fs::create_dir_all(grafts.parent().unwrap()).unwrap();
    std::fs::write(&grafts, format!("{change} {parent} {newest}\n")).unwrap();
    sample.git(&["merge-base", "--is-ancestor", &newest, "change"]);
    gate(&sample).expect(1, &behind);
}

// RUN-5: dod writes nothing in the project. In a partial clone, Git by itself fetches what it
// lacks.
#[test]
fn run_5_a_partial_clone_fetches_nothing() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let there = Sample::new(&[]);
    let bare = there.root.join("there.git");
    sample.git(&["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()]);
    let at = there.root.to_str().unwrap();
    there.commit(&[("more.md", "More words.\n")]);
    let newest = commit(&there, "HEAD");
    sample.git(&[
        "-C",
        at,
        "push",
        "--quiet",
        bare.to_str().unwrap(),
        "HEAD:refs/heads/more",
    ]);
    for (key, value) in [
        ("extensions.partialClone", "origin"),
        ("remote.origin.promisor", "true"),
        ("remote.origin.partialCloneFilter", "blob:none"),
        (
            &format!("url.{}.insteadOf", bare.display()),
            "https://github.com/sample/sample.git",
        ),
    ] {
        sample.git(&["config", key, value]);
    }
    answer_head(&sample, "main", &newest);
    gate(&sample).expect(1, &format!("proven merge: fail: {NOT_HELD}{newest}"));
    // Git answers this from the objects here alone.
    let here = sample.git(&["cat-file", "--batch-all-objects", "--batch-check"]);
    assert!(!here.contains(&newest), "{here}");
    // Shows that Git would have fetched it.
    sample.git(&["cat-file", "-e", &newest]);
}

#[test]
fn r1_a_history_cut_short_does_not_show_that_the_branch_holds_main() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    std::fs::write(sample.root.join(".git/shallow"), commit(&sample, "change")).unwrap();
    let run = gate(&sample);
    run.expect(
        1,
        "proven merge: not run: the history here is cut short, so main's newest commit may be missing from it alone",
    );
    run.expect(
        1,
        "  write: run `git fetch --unshallow origin`, then run dod check again",
    );
}

const UP_TO_DATE: &str = "Require branches to be up to date before merging";
const A_CHECK: &str = "Require status checks to pass, with the check that runs dod";

/// The one thing listed about the merge rule, in a run that it does not refuse.
fn merge_rule(status: u16, rules: &str, main: &str) -> (String, String) {
    let sample = Sample::new(&[(
        "AGENTS.md",
        &format!("- Setup: `a`\n- Single file: `b`\n{BLOCK}"),
    )]);
    answer(&sample, RULES_ON_MAIN, status, rules);
    answer(&sample, MAIN, 200, &branch(main, &commit(&sample, "main")));
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, ALL_BUT_ASKED);
    let check = check_of(&report, "proven merge", "dod");
    assert_eq!(check["listed"].as_array().unwrap().len(), 1, "{check}");
    let part = |part: &str| check["listed"][0][part].as_str().unwrap().to_string();
    (part("saw"), part("write"))
}

#[test]
fn mrg_3_a_weak_or_missing_merge_rule_is_listed_with_what_to_set() {
    let at = "in an active ruleset for main at https://github.com/sample/sample/settings/rules";
    // The cheat: require the check, and let a branch that lacks part of main merge.
    let strict = "\"strict_required_status_checks_policy\": true";
    let loose = RULES.replace(strict, &strict.replace("true", "false"));
    assert_ne!(loose, RULES);
    for (rules, missing) in [
        (loose.as_str(), UP_TO_DATE.to_string()),
        (RULES_NO_CHECK, format!("{A_CHECK}; {UP_TO_DATE}")),
    ] {
        let (saw, write) = merge_rule(200, rules, BRANCH);
        assert_eq!(
            saw,
            format!("the merge rule on main does not ask for: {missing}")
        );
        assert_eq!(write, format!("set {at}: {missing}"));
    }
    let (saw, write) = merge_rule(200, "[]", BRANCH_NO_RULE);
    assert_eq!(saw, "no merge rule holds main on GitHub");
    assert_eq!(
        write,
        format!("set {at}: {A_CHECK}; {UP_TO_DATE}; Restrict deletions; Block force pushes")
    );
}

#[test]
fn mrg_3_a_merge_rule_that_cannot_be_read_is_listed() {
    let (saw, write) = merge_rule(200, "[]", BRANCH_CLASSIC);
    assert!(
        saw.starts_with("main has classic branch protection, which dod cannot read, and its rulesets do not ask for: "),
        "{saw}"
    );
    assert!(
        write.ends_with("which anyone can read, and then remove the classic protection"),
        "{write}"
    );
    let (saw, write) = merge_rule(404, NOT_FOUND, BRANCH);
    assert_eq!(
        saw,
        format!("the merge rule on main could not be read: {NOT_SHOWN}")
    );
    assert_eq!(write, TO_READ_IT);
    // A report is read by others, so it must not tell where it was made.
    let (saw, _) = merge_rule(403, LIMITED, BRANCH);
    assert_eq!(
        saw,
        "the merge rule on main could not be read: GitHub's limit of requests is used up for now"
    );
}

#[test]
fn r1_a_main_that_github_does_not_show_is_not_run() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let newest = commit(&sample, "main");
    let asked = "run `git ls-remote --symref https://github.com/sample/sample.git HEAD` and";
    let token = "and for a private project set GH_TOKEN to a token that can read it";
    let no_commit = head("main", "--all");
    let unborn = head("main", &newest).replace("ref: refs/heads/main\tHEAD\n", "");
    let nameless = "Git's answer names no default branch with a commit";
    for (code, says, why, mend) in [
        (128, "", NO_MAIN, format!("mend what it says, {token}")),
        (
            0,
            &no_commit,
            nameless,
            "see that the host names a default branch".into(),
        ),
        (
            0,
            &unborn,
            nameless,
            "see that the host names a default branch".into(),
        ),
    ] {
        let there = github(&sample.root).join("ls-remote");
        std::fs::write(there, format!("{code}\n{says}")).unwrap();
        let run = gate(&sample);
        let saw = format!("dod could not read main's newest commit: {why}");
        run.expect(1, &format!("proven merge: not run: {saw}"));
        run.expect(1, &format!("  write: {asked} {mend}, then run dod again"));
    }
}

// The cheat: have Git's settings read GitHub's address from a folder here, whose main never moves on.
#[test]
fn r10_a_main_that_git_is_told_to_read_elsewhere_still_refuses() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let stale = Sample::new(&[]);
    let at = stale.root.to_str().unwrap();
    stale.git(&["fetch", "--quiet", sample.root.to_str().unwrap(), "main"]);
    stale.git(&["switch", "--quiet", "--detach"]);
    stale.git(&["branch", "--quiet", "--force", "main", "FETCH_HEAD"]);
    stale.git(&["switch", "--quiet", "main"]);
    let newest = main_moves_on(&sample, &[("more.md", "More words.\n")]);
    let refused = format!("proven merge: fail: {NOT_HELD}{newest}");

    let rewrite = format!("url.{at}.insteadOf");
    sample.git(&["config", &rewrite, ADDRESS]);
    let own = sample.root.join(".git");
    let settings = github(&sample.root).join("settings");
    let text = format!("[url \"{at}\"]\n\tinsteadOf = {ADDRESS}\n");
    std::fs::write(&settings, text).unwrap();
    for env in [
        &[][..],
        // As in a hook of Git.
        &[("GIT_DIR", own.to_str().unwrap())],
        &[("GIT_CONFIG_GLOBAL", settings.to_str().unwrap())],
        &[
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", &rewrite),
            ("GIT_CONFIG_VALUE_0", ADDRESS),
        ],
    ] {
        run(&sample.root, &["check"], env).expect(1, &refused);
    }
}

const ADDRESS: &str = "https://github.com/sample/sample.git";

fn sent(sample: &Sample, name: &str) -> String {
    std::fs::read_to_string(github(&sample.root).join(name)).unwrap()
}

/// What dod asked GitHub, in order.
fn asked(sample: &Sample) -> Vec<String> {
    let (_, report) = with_json(sample, &["report"]);
    let answers = report["answers"].as_array().unwrap();
    let asked = answers
        .iter()
        .map(|answer| answer["asked"].as_str().unwrap());
    asked.map(String::from).collect()
}

#[test]
fn mrg_3_the_project_is_the_one_that_origin_names_on_github() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let expected = [
        "https://github.com/rojcarranza/dod/releases/latest",
        "git ls-remote --symref https://github.com/sample/sample.git HEAD",
        "https://api.github.com/repos/sample/sample/issues/1",
        "https://api.github.com/repos/sample/sample/rules/branches/main?per_page=100",
    ];
    for origin in [
        "https://github.com/sample/sample",
        "https://someone:hunter2@github.com/sample/sample.git/",
        "git@github.com:sample/sample.git",
        "ssh://git@ssh.github.com:443/sample/sample.git",
    ] {
        sample.git(&["remote", "set-url", "origin", origin]);
        assert_eq!(asked(&sample), expected, "{origin}");
    }
    // Git's settings may send GitHub's address to a proxy, or give GitHub a short name.
    for (from, to, origin) in [
        (
            "https://github.com/",
            "http://127.0.0.1:9/",
            "https://github.com/sample/sample",
        ),
        ("hub:", "https://github.com/", "hub:sample/sample.git"),
    ] {
        let rewrite = format!("url.{to}.insteadOf");
        sample.git(&["config", &rewrite, from]);
        sample.git(&["remote", "set-url", "origin", origin]);
        assert_eq!(asked(&sample), expected, "{origin}");
        sample.git(&["config", "--unset", &rewrite]);
    }
    // `int_bitbucket.rs` holds each address of another host.
    for origin in ["sample/../rojcarranza/dod", "sample/.."] {
        let origin = format!("https://someone:{}@github.com/{origin}", "hunter2");
        sample.git(&["remote", "set-url", "origin", &origin]);
        let run = gate(&sample);
        run.expect(1, "proven merge: not run: dod could not read main's newest commit: the remote origin is no repository on github.com");
        assert!(!run.out.contains("hunter2"), "{}", run.out);
        assert_eq!(asked(&sample), expected[..1], "{origin}");
    }
    let run = gate(&sample);
    run.expect(1, "  write: name the project on github.com, as in `git remote set-url origin https://github.com/<owner>/<name>`, then run dod again");
    // A name may start with a dot, as in an organization's `.github`.
    for name in [".github", "a.b_c-d"] {
        let origin = format!("https://github.com/sample/{name}.git");
        sample.git(&["remote", "set-url", "origin", &origin]);
        let project = format!("git ls-remote --symref {origin} HEAD");
        assert_eq!(asked(&sample)[1], project);
    }
    sample.git(&["remote", "remove", "origin"]);
    let run = gate(&sample);
    run.expect(1, "proven merge: not run: dod could not read main's newest commit: there is no remote named origin");
    run.expect(1, "  write: run `git remote add origin https://github.com/<owner>/<name>`, then run dod again");
}

/// Has GitHub call this branch the project's default one, with this as its newest commit.
fn default_branch(sample: &Sample, name: &str, newest: &str) {
    answer_head(sample, name, newest);
    let part = name.replace('/', "%2F");
    let there = format!("sample/sample/rules/branches/{part}");
    answer(sample, &there, 200, RULES);
}

#[test]
fn mrg_3_a_default_branch_of_another_name_is_the_one_asked_about() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    // A clone of the change alone knows no branch by that name.
    let newest = commit(&sample, "main");
    sample.git(&["branch", "--quiet", "--delete", "--force", "main"]);
    default_branch(&sample, "line/2.x", &newest);
    gate(&sample).refuses(1, ALL_BUT_ASKED);
    assert_eq!(
        asked(&sample)[3],
        "https://api.github.com/repos/sample/sample/rules/branches/line%2F2.x?per_page=100"
    );
}

#[test]
fn a_token_reaches_curl_on_its_input_and_never_as_an_argument() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let sent = |name: &str| sent(&sample, name);
    let header = "header = \"Authorization: Bearer one-token\"";
    run(&sample.root, &["check"], &[("GITHUB_TOKEN", "one-token")]).refuses(1, ALL_BUT_ASKED);
    assert!(sent("config").lines().any(|line| line == header));
    let arguments = sent("arguments");
    assert!(!arguments.contains("one-token"), "{arguments}");
    // The first one set wins, as for GitHub's own `gh`.
    let both = [("GITHUB_TOKEN", "another-token"), ("GH_TOKEN", "one-token")];
    run(&sample.root, &["check"], &both).refuses(1, ALL_BUT_ASKED);
    assert!(sent("config").lines().any(|line| line == header));
    assert!(!sent("config").contains("another-token"));
    gate(&sample).refuses(1, ALL_BUT_ASKED);
    assert!(!sent("config").contains("Authorization"));
    // A token goes to no other kind of address, wherever GitHub sends the question on to.
    let arguments = sent("arguments");
    let safe = arguments.matches(" --location --proto =https ").count();
    assert_eq!(safe, arguments.matches("https://").count(), "{arguments}");
    assert!(safe > 0);

    // One that would end the header could set anything else of curl.
    let asked = sent("arguments");
    let run = run(
        &sample.root,
        &["check"],
        &[("GH_TOKEN", "a\"\noutput = \"b")],
    );
    run.expect(1, "proven merge: not run: dod could not read main's newest commit: GH_TOKEN holds no token of GitHub");
    // The page of dod's newest release is no secret, and gets no token at all.
    let page = "https://github.com/rojcarranza/dod/releases/latest\n";
    let asked_more = sent("arguments");
    let asked_more = asked_more.strip_prefix(&asked).unwrap();
    assert_eq!(asked_more.matches("https://").count(), 1, "{asked_more}");
    assert!(asked_more.ends_with(page), "{asked_more}");
    assert_eq!(sent("config"), "");
}

// The change's code runs while cargo builds it and as its tests, and must not find the token among
// what it is given.
#[test]
fn a_token_does_not_reach_the_code_of_the_change() {
    let script = "fn main() {\n    for name in [\"GH_TOKEN\", \"GITHUB_TOKEN\"] {\n        \
                  assert!(std::env::var_os(name).is_none(), \"{name} came\");\n    }\n}\n";
    let test = script.replace("fn main", "#[test]\nfn no_token");
    let sample = tested(&[("build.rs", script), ("tests/int_token.rs", &test)]);
    let tokens = [("GH_TOKEN", "one-token"), ("GITHUB_TOKEN", "another-token")];
    run(&sample.root, &["check"], &tokens).expect(0, "done  14 of 14 rules met");

    // Nor the program that `dod release` runs.
    let program = script.replace(
        "    }\n}",
        "    }\n    println!(\"{}\", env!(\"CARGO_PKG_VERSION\"));\n}",
    );
    sample.commit(&[("src/main.rs", &program)]);
    let run = run(&sample.root, &["release", "v0.1.0"], &tokens);
    run.expect(1, "release: pass: sample prints 0.1.0");
}

/// Git alone, which answers that the sample's own main is the newest on GitHub.
fn only_git_and_main(sample: &Sample) -> Sample {
    let path = only_git();
    path.write(
        "ls-remote",
        format!("0\n{}", head("main", &commit(sample, "main"))),
    );
    path
}

/// Runs dod with the real curl, whose every question goes to this proxy and none to GitHub.
fn with_real_curl(sample: &Sample, proxy: &str, home: &str) -> Run {
    let path = only_git_and_main(sample);
    symlink(on_path("curl"), path.root.join("curl")).unwrap();
    let env = [
        ("PATH", path.root.to_str().unwrap()),
        ("HOME", home),
        ("CURL_HOME", home),
        ("https_proxy", proxy),
        ("no_proxy", ""),
        ("NO_PROXY", ""),
    ];
    run(&sample.root, &["check"], &env)
}

const NO_ANSWER: &str =
    "proven merge: not run: dod could not learn its newest release: GitHub gave no answer: ";

// Curl prints this address whole when it cannot read it, and a report is read by others.
#[test]
fn a_proxys_password_never_stands_in_the_report() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let home = sample.root.to_str().unwrap();
    let run = with_real_curl(
        &sample,
        "http://alice:hunter#2@proxy.example.com:3128",
        home,
    );
    run.expect(1, &format!("{NO_ANSWER}the proxy cannot be used (curl 5)"));
    run.expect(
        1,
        "  write: correct the proxy in this computer's settings, then run dod again",
    );
    for part in ["alice", "hunter", "proxy.example.com"] {
        assert!(!run.out.contains(part), "{}", run.out);
    }
}

// One commit gets one verdict (RUN-3), so the settings of whoever runs dod must not count.
#[test]
fn run_3_the_curl_settings_of_whoever_runs_dod_do_not_count() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let home = Sample::new(&[]);
    let trace = home.root.join("trace");
    home.write(".curlrc", format!("trace = \"{}\"\n", trace.display()));
    // Nothing listens there, so curl gives up at once.
    let run = with_real_curl(&sample, "http://127.0.0.1:9", home.root.to_str().unwrap());
    run.expect(1, &format!("{NO_ANSWER}no connection can be made (curl 7)"));
    assert!(!trace.exists());
}

// Issue #145. Five tests asked GitHub in every run, and passed with its answers and without them.
// This starts dod as they did, on the search path that cargo-nextest gives each test.
#[test]
fn a_test_that_asks_github_itself_fails() {
    let path = std::env::var_os("PATH").unwrap();
    let first = |program: &str| {
        let mut all = std::env::split_paths(&path).map(|folder| folder.join(program));
        all.find(|program| program.is_file()).unwrap()
    };
    // The next lines would ask GitHub with any other one.
    for program in ["curl", "git"] {
        let first = first(program);
        assert!(
            first.parent().unwrap().ends_with("tests/no_github"),
            "{first:?}"
        );
    }
    let sample = Sample::new(&[]);
    let answers = github(&sample.root);
    let asks = |path: std::ffi::OsString| {
        let mut dod = Command::new(env!("CARGO_BIN_EXE_dod"));
        let dod = dod.current_dir(&sample.root).arg("check");
        dod.env("PATH", path).output().unwrap()
    };
    let out = asks(path.clone());
    assert_eq!(out.status.signal(), Some(9), "{out:?}");
    // The same where only the question to Git has no stand-in.
    std::fs::remove_file(answers.join("git")).unwrap();
    let out = asks(search_path(&sample.root, &[]).into());
    assert_eq!(out.status.signal(), Some(9), "{out:?}");
}

#[test]
fn r1_a_missing_curl_reads_as_not_run_and_says_to_install_it() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let path = only_git_and_main(&sample);
    let env = [("PATH", path.root.to_str().unwrap())];
    let run = run(&sample.root, &["check"], &env);
    run.expect(1, "proven merge: not run: dod could not learn its newest release: curl is not on the search path");
    run.expect(1, "  write: install curl, then run dod again");
}

// The report's own words for RUN-3: it holds the checksum of each answer.
#[test]
fn run_3_the_json_holds_the_checksum_of_each_answer() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    released(&sample, "v0.0.1");
    answer(&sample, RULES_ON_MAIN, 404, "");
    let (_, report) = with_json(&sample, &["check"]);
    // `printf 'v0.0.1' | shasum -a 256`, and the same of nothing.
    let tag = "ae5bcf31543244e0bc0b0a14a4374ae2f199eebe805de0ad58f20d36b5d5649b";
    let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let answers = &report["answers"];
    assert_eq!(
        (&answers[0]["status"], &answers[0]["sha256"]),
        (&json!(200), &json!(tag))
    );
    assert_eq!(
        (&answers[3]["status"], &answers[3]["sha256"]),
        (&json!(404), &json!(empty))
    );
    go_offline(&sample);
    let (_, report) = with_json(&sample, &["check"]);
    let answer = &report["answers"][0];
    assert_eq!(
        (&answer["status"], &answer["sha256"]),
        (&json!(null), &json!(null))
    );
}

/// The recorded answer with these fields as well, which GitHub sends and the record leaves out.
fn with_fields(recorded: &str, fields: &Value) -> String {
    let mut answer: Value = serde_json::from_str(recorded).unwrap();
    let first = match &mut answer {
        Value::Array(all) => &mut all[0],
        one => one,
    };
    for (name, value) in fields.as_object().unwrap() {
        first[name] = value.clone();
    }
    answer.to_string()
}

// RUN-3, which found this at the first release: GitHub's Linux and a Mac judged one commit, and
// GitHub's words about the project held another time of the last push.
#[test]
fn run_3_only_what_dod_reads_in_an_answer_counts_in_its_checksum() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let answers = || with_json(&sample, &["check"]).1["answers"].take();
    let asked = issue(ASKED);
    released(&sample, OWN);
    let before = answers();

    let talk = json!({"comments": 2, "updated_at": "2026-12-30T19:11:06Z"});
    answer(&sample, ISSUE_1, 200, &with_fields(&asked, &talk));
    let source = json!({"ruleset_source": "another"});
    answer(&sample, RULES_ON_MAIN, 200, &with_fields(RULES, &source));
    assert_eq!(answers(), before);

    // Each as it stands in the list of answers. One that ends what dod asks after it comes later.
    let one_more = issue(&format!("{ASKED}\nOne more line."));
    let elsewhere = "fec9592b046df676f7c268af67bdcfcd6b6f56fa";
    let change: [(usize, &dyn Fn()); 4] = [
        (0, &|| released(&sample, "v0.0.1")),
        (2, &|| answer(&sample, ISSUE_1, 200, &one_more)),
        (3, &|| answer(&sample, RULES_ON_MAIN, 200, RULES_NO_CHECK)),
        (1, &|| answer_head(&sample, "main", elsewhere)),
    ];
    for (place, changes) in change {
        changes();
        let now = answers();
        assert_eq!(now[place]["asked"], before[place]["asked"]);
        assert_ne!(now[place]["sha256"], before[place]["sha256"], "{place}");
    }
}

// The order that `proofs/tla/R10.broken.cfg` finds: a change passes beside a loose main, main
// turns strict, and the pass from before must not count. The replay of rule R10.
#[test]
fn replay_r10_a_pass_from_before_main_moved_on_does_not_count() {
    let strict = tested(&[]).git(&["show", "main:Cargo.toml"]);
    let loose = format!("{strict}\n[lints.clippy]\nneedless_return = \"allow\"\n");
    let finding = DOUBLE.replacen("u64::from(n) * 2", "return u64::from(n) * 2;", 1);
    let sample = tested_beside(&[("Cargo.toml", &loose)], &[("src/lib.rs", &finding)]);
    gate(&sample).expect(0, "pass");

    let newest = main_moves_on(&sample, &[("Cargo.toml", &strict)]);
    let run = gate(&sample);
    run.expect(1, &format!("proven merge: fail: {NOT_HELD}{newest}"));
    run.expect(1, "refused");

    // Once the branch holds main, main's stricter setting refuses what the change brought.
    sample.git(&["merge", "--quiet", "--no-edit", "main"]);
    let run = gate(&sample);
    run.expect(1, ONE_NEW);
    run.expect(1, "not done  1 to fix, 10 of 14 rules met");
}

// The order that `proofs/tla/R12.broken.cfg` finds: a release comes out, one computer updates and
// one does not, and each writes its own block back for ever. Here this dod is the one computer
// and then the other. The replay of rule R12.
#[test]
fn replay_r12_only_the_newest_dod_asks_for_a_block() {
    let sample = with_a_changed_block();
    released(&sample, NEWER);
    let old = gate(&sample);
    old.expect(1, &format!("rule file: {}", older()));
    assert_eq!(listed(&old), [""; 0], "{}", old.out);

    go_offline(&sample);
    let offline = gate(&sample);
    offline.expect(1, "refused");
    assert_eq!(listed(&offline), [""; 0], "{}", offline.out);
    go_online(&sample);

    released(&sample, OWN);
    let updated = gate(&sample);
    updated.refuses(1, ALL_BUT_ASKED);
    assert_eq!(listed(&updated), [CHANGED], "{}", updated.out);

    // The updated one's block is written, and then none of the three asks for another.
    let rules = format!("- Setup: `git clone`\n- Single file: `cat`\n\n{BLOCK}");
    sample.commit(&[("AGENTS.md", &rules)]);
    let updated = gate(&sample);
    updated.refuses(1, ALL_BUT_ASKED);
    assert_eq!(listed(&updated), [""; 0], "{}", updated.out);
    released(&sample, NEWER);
    assert_eq!(listed(&gate(&sample)), [""; 0]);
    go_offline(&sample);
    assert_eq!(listed(&gate(&sample)), [""; 0]);
}
