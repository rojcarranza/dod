//! A project that is not on github.com, with what Git answered of a public one on Bitbucket on Dec 31,
//! 2026, and the sample's own main as the newest commit.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;

use crate::common::*;

const BITBUCKET: &str = "https://bitbucket.org/sample/sample.git";
const RECORDED: &str = include_str!("ls-remote.txt");
/// The newest commit in it.
pub const THERE: &str = "e65c7f09cb93d1666eb6a1376ee140c36b141d93";
pub const ASKED_GIT: &str = "git ls-remote --symref origin HEAD";

pub const HELD: &str = "the checked-out commit holds main's newest commit on its host, ";
pub const NOT_HELD: &str = "the checked-out commit lacks main's newest commit on its host, ";
/// How each not-run answer of Proven merge ends there.
pub const NEVER: &str = "On a host other than GitHub this rule is never met. If origin is a short name \
                     for a project on GitHub, run `git remote set-url origin \
                     https://github.com/<owner>/<name>`";
pub const TO_READ_IT: &str = "To mend that, run `git ls-remote --symref origin HEAD` and mend what it \
                          says, then run dod again";
pub const NOT_READ: &str =
    "· not read proven merge and what was asked for, which dod cannot read on this host";

/// Stands in for git where dod asks origin for main, so that a sample gets the answer it names and no
/// test asks Bitbucket. An answer is a file beside it: the exit code on the first line, and then what
/// git prints. It comes once no file `hold` is there. Every other command goes to the git after it on
/// the search path.
const GIT: &str = r#"#!/bin/sh
folder=$(dirname "$0")
case " $* " in
*" ls-remote "*)
	while [ -e "$folder/hold" ]; do sleep 0.1; done
	tail -n +2 "$folder/ls-remote"
	echo "fatal: could not read from https://someone:hunter2@example.com/" >&2
	exit "$(head -n 1 "$folder/ls-remote")"
	;;
esac
PATH=${PATH#"$folder":}
export PATH
exec git "$@"
"#;

/// Puts the project on Bitbucket, with the sample's own main as the newest there.
pub fn on_bitbucket(sample: &Sample) {
    sample.git(&["remote", "set-url", "origin", BITBUCKET]);
    let git = github(&sample.root).join("git");
    std::fs::write(&git, GIT).unwrap();
    std::fs::set_permissions(git, Permissions::from_mode(0o755)).unwrap();
    git_answers(sample, 0, &recorded("master", &commit(sample, "main")));
}

/// What Git answered, for a default branch of this name with this as its newest commit.
pub fn recorded(branch: &str, newest: &str) -> String {
    RECORDED.replace("master", branch).replace(THERE, newest)
}

pub fn git_answers(sample: &Sample, code: i32, says: &str) {
    let file = github(&sample.root).join("ls-remote");
    std::fs::write(file, format!("{code}\n{says}")).unwrap();
}

pub fn commit(sample: &Sample, name: &str) -> String {
    sample.git(&["rev-parse", name]).trim().into()
}

pub fn main_moves_on(sample: &Sample) -> String {
    sample.git(&["switch", "--quiet", "main"]);
    sample.commit(&[("more.md", "More words.\n")]);
    sample.git(&["switch", "--quiet", "change"]);
    commit(sample, "main")
}

/// A project of documents alone, whose commit names no issue.
pub fn documents() -> Sample {
    let sample = Sample::new(&[]);
    sample.git(&["reset", "--quiet", "--hard", "main"]);
    sample.commit(&[("notes.md", "Words only.\n")]);
    on_bitbucket(&sample);
    sample
}

pub fn show(sample: &Sample, part: &str) -> String {
    let run = run(&sample.root, &["show", part], &[]);
    run.ended(0);
    run.out
}
