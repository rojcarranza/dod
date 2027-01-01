//! What dod reads with plain Git: the name of a project's default branch and that branch's newest
//! commit. On GitHub that leaves the questions GitHub counts for the issues. Of a project on any other
//! host it is all dod reads, with the sign-in that Git already has here, since no host says more
//! without a token.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::alone;
use crate::files::{self, Project};
use crate::github::{Answer, Gap, Token};
use crate::report::checksum;

/// As long as `curl` gets for GitHub.
const LIMIT: Duration = Duration::from_secs(20);

/// The default branch and its newest commit.
pub struct Head {
    pub branch: String,
    pub commit: String,
}

/// By the project's own settings, and with whatever sign-in they name.
pub fn of_origin(project: &Project, answers: &mut Vec<Answer>) -> Result<Head, Gap> {
    let git = files::command(Some(&project.root));
    head(git, "origin", "", answers)
}

/// By the project's address on GitHub, and with none of this computer's settings of Git: the
/// project's own could send the question to a folder here, whose main is whatever someone made it.
/// A public project needs no sign-in, and a private one takes `token`, as GitHub's API does.
pub fn on_github(
    repository: &str,
    token: Option<Token>,
    answers: &mut Vec<Answer>,
) -> Result<Head, Gap> {
    let mut git = files::own_settings(Path::new("/"));
    // A hook of Git hands these on, and they would bring the project's settings back.
    for name in ["GIT_DIR", "GIT_COMMON_DIR", "GIT_WORK_TREE", "GIT_CONFIG"] {
        git.env_remove(name);
    }
    if let Some(Token { name, .. }) = token {
        // Git starts this in a shell only where GitHub asks who it is. It names the variable, since
        // any program here can read an argument.
        let helper = format!("echo username=x-access-token; echo \"password=${name}\"");
        let helper = format!("credential.https://github.com.helper=!f() {{ {helper}; }}; f");
        git.args(["-c", &helper]);
    }
    let private = ", and for a private project set GH_TOKEN to a token that can read it";
    let address = format!("https://github.com/{repository}.git");
    head(git, &address, private, answers)
}

/// `or` is what else can mend it where Git gets no answer.
fn head(git: Command, from: &str, or: &str, answers: &mut Vec<Answer>) -> Result<Head, Gap> {
    let asked = format!("git ls-remote --symref {from} HEAD");
    let said = ask(
        git,
        from,
        &format!("run `{asked}` and mend what it says{or}"),
    );
    let head = said.as_ref().ok().and_then(|said| read(said));
    let mend = format!("run `{asked}` and see that the host names a default branch");
    answers.push(Answer {
        asked,
        status: said.is_ok().then_some(0),
        sha256: said.as_ref().ok().map(|said| match &head {
            Some(head) => checksum(format!("{}\n{}", head.branch, head.commit).as_bytes()),
            None => checksum(said),
        }),
    });
    said?;
    head.ok_or_else(|| Gap::new("Git's answer names no default branch with a commit", &mend))
}

/// What Git prints. Its own words of an error stay out of every report, since they may hold the
/// address of `origin`, and that may hold a password.
fn ask(git: Command, from: &str, mend: &str) -> Result<Vec<u8>, Gap> {
    let mut command = silent(git, from);
    let out = alone::ended(LIMIT, &mut command)
        .map_err(|why| Gap::new(format!("Git did not start: {why}"), "mend Git"))?;
    match out {
        Some(out) if out.status.success() => Ok(out.stdout),
        Some(_) => Err(Gap::new(
            format!("Git could not read {from} with no question"),
            mend,
        )),
        None => Err(Gap::new(
            format!("{from} gave no answer in {} seconds", LIMIT.as_secs()),
            mend,
        )),
    }
}

/// Git with no way to ask whoever runs dod for a name, a password or a yes: not in the terminal, not
/// in a window of Git's or SSH's own, and not in one of Git Credential Manager, which on Windows
/// through WSL is a program of Windows.
fn silent(mut command: Command, from: &str) -> Command {
    let mut handed_on = std::env::var("WSLENV").unwrap_or_default();
    if !handed_on.is_empty() {
        handed_on.push(':');
    }
    handed_on.push_str("GCM_INTERACTIVE:GIT_TERMINAL_PROMPT");
    command
        .args(["-c", "credential.interactive=false"])
        .args(["ls-remote", "--symref", from, "HEAD"])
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
