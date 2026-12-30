//! RPT-5 and the build plan's row 74: the steps by which a workflow writes the comment and keeps one
//! of them on a pull request. They are run as they stand in the two workflow files, with GitHub's
//! own `gh` stood in for by a script that keeps the comments in a file.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

/// The one that a project copies.
const STANDARD: &str = include_str!("../../../standard/gate.yml");
const OWN: &str = include_str!("../../../.github/workflows/gate.yml");

const BOT: &str = "github-actions[bot]";
const PASSED: &str = include_str!("comments/passed.md");
const NOT_FINISHED: &str = include_str!("comments/mac-never-started.md");
const BEHIND: &str = include_str!("comments/behind-main.md");
const TEST_FAILS: &str = include_str!("comments/test-fails.md");
/// How a comment of dod began before it was written for a person.
const OLD: &str = "<!-- dod -->\n<pre>\ndone  14 of 14 rules met\n</pre>\n";

/// Answers as `gh api` does for the calls of the step, and notes each that changes a comment.
const GH: &str = r#"#!/usr/bin/env bash
set -eu
[ "$1" = api ]
shift
method='' body='' filter='' path=''
while [ $# -gt 0 ]; do
	case $1 in
	--silent | --paginate) ;;
	--method) method=$2 && shift ;;
	--jq) filter=$2 && shift ;;
	--field)
		[[ $2 = body=@* ]]
		body=${2#body=@}
		: "${method:=POST}"
		shift
		;;
	*) path=$1 ;;
	esac
	shift
done
kept=$HOME/comments.json
change() { jq "$@" "$kept" >"$kept.new" && mv "$kept.new" "$kept"; }
id=${path##*/}
case ${method:-GET} in
GET)
	[ "$path" = repos/sample/sample/issues/7/comments ]
	jq -r "$filter" "$kept"
	exit
	;;
POST)
	[ "$path" = repos/sample/sample/issues/7/comments ]
	id=$(jq 'map(.id) | max // 0 | . + 1' "$kept")
	change --argjson id "$id" --rawfile body "$body" '. + [{id: $id, user: {login: "github-actions[bot]"}, body: $body}]'
	;;
PATCH)
	[ "$path" = "repos/sample/sample/issues/comments/$id" ]
	change --argjson id "$id" --rawfile body "$body" 'map(if .id == $id then .body = $body else . end)'
	;;
DELETE)
	[ "$path" = "repos/sample/sample/issues/comments/$id" ]
	change --argjson id "$id" 'map(select(.id != $id))'
	;;
esac
echo "$method $id" >>"$HOME/calls"
"#;

/// The script of the step whose text holds `mark`, without the spaces that YAML puts before it.
fn step(workflow: &str, mark: &str) -> String {
    let start = workflow.find(mark).expect("the step");
    let (_, script) = workflow[start..].split_once("run: |\n").unwrap();
    let spaces = script.len() - script.trim_start_matches(' ').len();
    let own = script
        .lines()
        .take_while(|line| line.is_empty() || line.len() - line.trim_start().len() >= spaces);
    let own: Vec<&str> = own.map(|line| line.get(spaces..).unwrap_or("")).collect();
    own.join("\n").trim_end().to_string() + "\n"
}

/// The last step of the job that keeps the comment.
fn keep(workflow: &str) -> String {
    step(workflow, "          COMMENTS: ")
}

/// An empty folder for one test, with a program in `bin`. It goes with the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, program: &str, text: &str) -> Self {
        // Two runs of the tests may share the folder of cargo.
        let name = format!("comment-{name}-{}", std::process::id());
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let program = root.join("bin").join(program);
        std::fs::write(&program, text).unwrap();
        std::fs::set_permissions(program, Permissions::from_mode(0o755)).unwrap();
        Self(root)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Runs the script as GitHub runs a step.
fn start(script: &str, root: &Path) {
    let path = std::env::var("PATH").unwrap();
    let out = Command::new("bash")
        .args([
            "--noprofile",
            "--norc",
            "-e",
            "-o",
            "pipefail",
            "-c",
            script,
        ])
        .current_dir(root)
        .env("PATH", format!("{}/bin:{path}", root.display()))
        .env("HOME", root)
        .env("RUNNER_TEMP", root)
        .env("GITHUB_STEP_SUMMARY", root.join("summary.md"))
        .env("GITHUB_SERVER_URL", "https://github.com")
        .env("GITHUB_REPOSITORY", "sample/sample")
        .env("GITHUB_RUN_ID", "77")
        .env("COMMENTS", "repos/sample/sample/issues/7/comments")
        .env("COMMENT", "repos/sample/sample/issues/comments")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

fn by(login: &str, id: u64, body: &str) -> Value {
    json!({"id": id, "user": {"login": login}, "body": body})
}

#[test]
fn rpt_5_a_pull_request_keeps_one_comment_and_a_new_one_says_that_the_answer_changed() {
    let script = keep(STANDARD);
    assert_eq!(script, keep(OWN), "both workflows keep it the same way");
    let folder = Folder::new("keep", "gh", GH);
    let root = &folder.0;

    let person = by("octocat", 1, "<!-- dod -->\n### ✅ Passed: by hand");
    let other = by(BOT, 2, "Another workflow's.");
    let own = |id, body| by(BOT, id, body);
    // The comments of dod that are there, the new one, the calls and those of dod that are left.
    // GitHub mails whoever watches for a POST alone.
    for (there, new, calls, left) in [
        (vec![], TEST_FAILS, "POST 3", own(3, TEST_FAILS)),
        (vec![own(3, TEST_FAILS)], BEHIND, "PATCH 3", own(3, BEHIND)),
        (
            vec![own(3, BEHIND)],
            PASSED,
            "POST 4\nDELETE 3",
            own(4, PASSED),
        ),
        (
            vec![own(3, PASSED)],
            NOT_FINISHED,
            "POST 4\nDELETE 3",
            own(4, NOT_FINISHED),
        ),
        (
            vec![own(3, OLD)],
            PASSED,
            "POST 4\nDELETE 3",
            own(4, PASSED),
        ),
        // An earlier run ended between the two calls.
        (
            vec![own(3, BEHIND), own(4, PASSED)],
            PASSED,
            "PATCH 4\nDELETE 3",
            own(4, PASSED),
        ),
        (
            vec![own(3, BEHIND), own(4, PASSED)],
            TEST_FAILS,
            "POST 5\nDELETE 3\nDELETE 4",
            own(5, TEST_FAILS),
        ),
    ] {
        let there = [vec![person.clone(), other.clone()], there].concat();
        std::fs::write(root.join("comments.json"), json!(there).to_string()).unwrap();
        std::fs::write(root.join("report.md"), new).unwrap();
        std::fs::remove_file(root.join("calls")).ok();
        start(&script, root);
        let made = std::fs::read_to_string(root.join("calls")).unwrap();
        assert_eq!(made.trim_end(), calls);
        let kept = std::fs::read(root.join("comments.json")).unwrap();
        let kept: Value = serde_json::from_slice(&kept).unwrap();
        assert_eq!(kept, json!([person, other, left]), "{calls}");
    }
}

#[test]
fn rpt_5_the_page_of_the_run_gets_the_comment_and_the_whole_report() {
    let script = step(STANDARD, "- name: Write the comment");
    let dod = "#!/bin/sh\ncat \"$HOME/$2\"\n";
    let folder = Folder::new("write", "dod", dod);
    let root = &folder.0;
    std::fs::write(root.join("comment"), PASSED).unwrap();
    std::fs::write(root.join("all"), "a <T> & more\n").unwrap();
    start(&script, root);
    let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
    assert_eq!(read("report.md"), PASSED);
    let whole = "\n<pre>\na &lt;T> &amp; more\n</pre>\n";
    assert_eq!(read("summary.md"), format!("{PASSED}{whole}"));

    // GitHub shows no summary over 1 MiB.
    std::fs::write(root.join("all"), "a line\n".repeat(200_000)).unwrap();
    std::fs::remove_file(root.join("summary.md")).unwrap();
    start(&script, root);
    let summary = read("summary.md");
    assert!(summary.ends_with("a line\n...\n</pre>\n"));
    assert!(summary.len() < 1 << 20, "{}", summary.len());

    // dod could not judge, so it kept no report.
    std::fs::remove_file(root.join("comment")).unwrap();
    std::fs::remove_file(root.join("all")).unwrap();
    start(&script, root);
    assert_eq!(
        read("report.md"),
        "<!-- dod -->\n### ⏳ Not finished: dod could not judge this change\n\n\
         The gate refuses a change until dod judged it.\n\n\
         **Next step:** open [the run](https://github.com/sample/sample/actions/runs/77), read the \
         log of its job `gate`, and run it again.\n"
    );
    assert!(read("summary.md").ends_with("No report. The log of this job says why.\n</pre>\n"));
}
