//! What dod reads of a project on any host but github.com: the name of its default branch and that
//! branch's newest commit, through plain Git and the sign-in that Git already has here. No host says
//! more without a token, so the merge rule and the issues there stay unread.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::alone;
use crate::files::{self, Project};
use crate::github::{Answer, Gap};
use crate::report::checksum;

const ASKED: &str = "git ls-remote --symref origin HEAD";
/// As long as `curl` gets for GitHub.
const LIMIT: Duration = Duration::from_secs(20);

/// The default branch of `origin` and its newest commit.
pub struct Head {
    pub branch: String,
    pub commit: String,
}

pub fn head(project: &Project, answers: &mut Vec<Answer>) -> Result<Head, Gap> {
    let said = ask(project);
    let head = said.as_ref().ok().and_then(|said| read(said));
    answers.push(Answer {
        asked: ASKED.into(),
        status: said.is_ok().then_some(0),
        sha256: said.as_ref().ok().map(|said| match &head {
            Some(head) => checksum(format!("{}\n{}", head.branch, head.commit).as_bytes()),
            None => checksum(said),
        }),
    });
    said?;
    head.ok_or_else(|| {
        Gap::new(
            "Git's answer names no default branch with a commit",
            &format!("run `{ASKED}` and see that the host names a default branch"),
        )
    })
}

/// What Git prints. Its own words of an error stay out of every report, since they may hold the
/// address of `origin`, and that may hold a password.
fn ask(project: &Project) -> Result<Vec<u8>, Gap> {
    let mend = format!("run `{ASKED}` and mend what it says");
    let mut command = silent(files::command(Some(&project.root)));
    let out = alone::ended(LIMIT, &mut command)
        .map_err(|why| Gap::new(format!("Git did not start: {why}"), "mend Git"))?;
    match out {
        Some(out) if out.status.success() => Ok(out.stdout),
        Some(_) => Err(Gap::new(
            "Git could not read origin with no question",
            &mend,
        )),
        None => Err(Gap::new(
            format!("origin gave no answer in {} seconds", LIMIT.as_secs()),
            &mend,
        )),
    }
}

/// Git with no way to ask whoever runs dod for a name, a password or a yes: not in the terminal, not
/// in a window of Git's or SSH's own, and not in one of Git Credential Manager, which on Windows
/// through WSL is a program of Windows.
fn silent(mut command: Command) -> Command {
    let mut handed_on = std::env::var("WSLENV").unwrap_or_default();
    if !handed_on.is_empty() {
        handed_on.push(':');
    }
    handed_on.push_str("GCM_INTERACTIVE:GIT_TERMINAL_PROMPT");
    command
        .args(["-c", "credential.interactive=false"])
        .args(["ls-remote", "--symref", "origin", "HEAD"])
        .env("GIT_TERMINAL_PROMPT", "0")
        // Empty, it also stands before the program that `core.askPass` names.
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS_REQUIRE", "never")
        // An OpenSSH before 8.4 does not know the line above, and starts this one where there is a
        // display.
        .env("SSH_ASKPASS", "false")
        .env("GCM_INTERACTIVE", "false")
        .env("WSLENV", handed_on)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        // A connection that SSH keeps open for later holds it, and dod would wait for its end.
        .stderr(Stdio::null());
    // GnuPG would ask on the terminal that this names, whatever session it is in. The display stays,
    // since Git Credential Manager gives no saved sign-in without one.
    command.env_remove("GPG_TTY");
    // SAFETY: it is a system call alone, which may stand between a fork and an exec.
    unsafe {
        // SSH opens the terminal by itself, whatever its input is. A session of its own has none.
        command.pre_exec(|| {
            rustix::process::setsid()?;
            Ok(())
        });
    }
    command
}

/// The branch and the commit from Git's two lines. `HEAD` as a pattern also matches a branch that
/// someone pushed as `x/HEAD`, so only the name `HEAD` itself counts.
fn read(said: &[u8]) -> Option<Head> {
    let said = std::str::from_utf8(said).ok()?;
    let of_head = said.lines().filter_map(|line| line.strip_suffix("\tHEAD"));
    let (mut branch, mut commit) = (None, None);
    for value in of_head {
        match value.strip_prefix("ref: refs/heads/") {
            Some(name) => branch = Some(name),
            None => commit = Some(value),
        }
    }
    let branch = branch.filter(|name| !name.is_empty() && !name.contains(char::is_control))?;
    // Git takes the name as an argument, so it has to be one of a commit.
    let is_commit =
        |name: &&str| [40, 64].contains(&name.len()) && name.bytes().all(|b| b.is_ascii_hexdigit());
    Some(Head {
        branch: branch.into(),
        commit: commit.filter(is_commit)?.into(),
    })
}
