//! Finds the lines that a change adds or edits, by comparing its copy of each file with main's.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use crate::contents::moved;
use crate::files;
use crate::sides::{Sides, Tree};

/// A tracked file that the change adds or edits.
pub struct Edited {
    pub name: String,
    pub text: Vec<u8>,
    pub lines: BTreeSet<usize>,
}

/// Every file with a line that main's copy of it lacks. A moved file is compared with the one it
/// was on main. `Err` when main was not found.
pub fn read(sides: &Sides) -> Result<Vec<Edited>, String> {
    let main = sides.main.as_ref().map_err(String::clone)?;
    let moved: BTreeMap<String, String> = moved(main.renames.clone());
    let change = &sides.change.tree;
    let mains: HashSet<&String> = main.side.tree.tracked.iter().collect();
    let mut edited = Vec::new();
    for name in &change.tracked {
        // What a link leads to is a tracked file of its own, or no part of the project.
        let Some(text) = regular(change, name)? else {
            continue;
        };
        let old = moved.get(name).unwrap_or(name);
        let known = if mains.contains(old) {
            regular(&main.side.tree, old)?
        } else {
            None
        };
        let lines = match known {
            Some(known) if known == text => continue,
            Some(_) => {
                let (from, to) = (main.side.tree.root.join(old), change.root.join(name));
                added(sides.above(), &from, &to)?
            }
            None => (1..=text.split(|byte| *byte == b'\n').count()).collect(),
        };
        edited.push(Edited {
            name: name.clone(),
            text,
            lines,
        });
    }
    Ok(edited)
}

fn regular(tree: &Tree, name: &str) -> Result<Option<Vec<u8>>, String> {
    let path = tree.root.join(name);
    if !path.symlink_metadata().is_ok_and(|kind| kind.is_file()) {
        return Ok(None);
    }
    let text = std::fs::read(&path).map_err(|why| format!("{name} cannot be read: {why}"))?;
    Ok(Some(text))
}

/// The lines of `to` that `from` lacks. No setting of Git on this computer counts, and `--text` has
/// it compare a source with a zero byte in a comment, which it takes for a binary otherwise.
fn added(at: &Path, from: &Path, to: &Path) -> Result<BTreeSet<usize>, String> {
    let mut diff = files::command(Some(&at.to_path_buf()));
    diff.env("GIT_CEILING_DIRECTORIES", at.parent().unwrap_or(at))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_DIFF_OPTS")
        .env_remove("GIT_EXTERNAL_DIFF")
        .args(["diff", "--no-index", "--unified=0", "--text", "--no-color"])
        .args(["--no-ext-diff", "--no-textconv", "--diff-algorithm=myers"])
        .arg("--no-indent-heuristic")
        .args(["--inter-hunk-context=0", "--"])
        .args([from, to]);
    let out = diff
        .output()
        .map_err(|why| format!("git did not start: {why}"))?;
    let unread = || {
        let why = String::from_utf8_lossy(&out.stderr);
        format!("git diff is not read: {}", why.trim())
    };
    // It ends with 1 for two files that differ.
    if out.status.code() != Some(1) {
        return Err(unread());
    }
    let mut lines = BTreeSet::new();
    for line in out.stdout.split(|byte| *byte == b'\n') {
        // An added line starts with `+`, so none can pass for a hunk's first line.
        if line.starts_with(b"@@ ") {
            let hunk = String::from_utf8_lossy(line);
            let (first, count) = hunk_of(&hunk).ok_or_else(unread)?;
            lines.extend(first..first + count);
        }
    }
    Ok(lines)
}

/// The first line and the number of lines after `+` in `@@ -1,2 +3,4 @@`.
fn hunk_of(hunk: &str) -> Option<(usize, usize)> {
    let new = hunk.split(' ').find_map(|part| part.strip_prefix('+'))?;
    let (first, count) = new.split_once(',').unwrap_or((new, "1"));
    Some((first.parse().ok()?, count.parse().ok()?))
}
