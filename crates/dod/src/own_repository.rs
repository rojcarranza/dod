//! Gives a copy of the project a Git repository of its own. A test or a build script that asks Git
//! about the project then gets the answer that it gets in the checkout, and what it has Git write
//! stays in the copy.

use std::path::Path;
use std::process::Command;

use crate::files::{command, output, own_settings};
use crate::sides::Tree;

/// Variables that lead Git to another repository, or to another part of one, than the folder it
/// starts in. A hook that starts dod has some of them, and they name the project's own.
const LEADS: [&str; 14] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_ATTR_SOURCE",
    "GIT_COMMON_DIR",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_QUARANTINE_PATH",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

/// Has whatever Git a program starts take the repository of the folder it is in.
pub fn unled(command: &mut Command) -> &mut Command {
    for name in LEADS {
        command.env_remove(name);
    }
    command
}

/// Where a copy's repository comes from.
#[derive(Clone, Copy)]
pub enum From<'a> {
    Project(&'a Path),
    /// Another copy of dod's, with which it can share the files that hold the commits.
    Copy(&'a Tree),
}

impl From<'_> {
    fn root(&self) -> &Path {
        match self {
            From::Project(root) => root,
            From::Copy(tree) => &tree.root,
        }
    }
}

/// Clones the repository into a copy whose files are there. `entries` is what `git ls-files --stage`
/// or `git ls-tree` prints of them. `commit` is the one that is checked out, where that is another
/// than at the source.
pub fn give(from: From, tree: &Tree, entries: &str, commit: Option<&str>) -> Result<(), String> {
    clone(from, &tree.root.join(".git"))?;
    let run = |args: &[&str], input: &str| {
        let mut command = own_settings(&tree.root);
        unled(&mut command).args(args);
        output(command, input.as_bytes())
    };
    // `git push` would send what a test made to the project.
    run(&["config", "--remove-section", "remote.origin"], "")?;
    run(&["config", "core.bare", "false"], "")?;
    let ask = |args: &[&str]| {
        let mut command = command(Some(&from.root().to_path_buf()));
        unled(&mut command).args(args);
        output(command, b"").map(|name| name.trim_end().to_string())
    };
    // Where no branch is checked out, a clone takes one that stands at the same commit.
    let (branch, commit) = match commit {
        Some(commit) => (None, Ok(commit.to_string())),
        None => (
            ask(&["symbolic-ref", "--quiet", "HEAD"]).ok(),
            ask(&["rev-parse", "--verify", "HEAD"]),
        ),
    };
    match branch {
        Some(branch) => run(&["symbolic-ref", "HEAD", &branch], "")?,
        None => run(&["update-ref", "--no-deref", "HEAD", &commit?], "")?,
    };
    run(&["update-index", "-z", "--index-info"], entries)?;
    // It ends with 1 where a file is not as staged, which is no fault.
    run(&["update-index", "-q", "--refresh"], "").ok();
    Ok(())
}

fn clone(from: From, to: &Path) -> Result<(), String> {
    // As files that it copies, a clone has every object, also one that is only staged. Git refuses
    // that where a link leads to them, and then sends what the branches and tags hold.
    let ways = match from {
        // Two names of one file would let Git in the copy change the date and rights of the project's.
        From::Project(_) => &["--no-hardlinks", "--no-local"][..],
        From::Copy(_) => &["--local"],
    };
    let mut failed = String::new();
    for way in ways {
        let mut clone = own_settings(from.root());
        unled(&mut clone)
            // Whoever may run dod on the project may read it, and Git asks again for a clone.
            .args([
                "-c",
                "safe.directory=*",
                "clone",
                "--quiet",
                "--mirror",
                way,
            ])
            .args(["--upload-pack", "git -c safe.directory='*' upload-pack"])
            // Else a repository that borrows its objects would have the copy borrow them too.
            .args(["--dissociate", "--template=", "--"])
            .args([from.root(), to]);
        match output(clone, b"") {
            Ok(_) => return Ok(()),
            Err(why) => failed = why,
        }
    }
    Err(format!("the project's repository is not copied: {failed}"))
}
