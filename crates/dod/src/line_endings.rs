//! Tells a file that somebody edited from one whose line endings alone are not those that Git holds.
//! Git for Windows writes such files into a checkout, and Git on Linux then shows each as changed.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::contents::{Reader, shown};
use crate::files::{Project, git, output, own_settings};
use crate::sides::{Tree, put};

/// Whether two contents hold the same text. A file with a zero byte is taken for no text, as Git
/// takes it, so there each byte counts.
pub fn is_same_text(one: &[u8], other: &[u8]) -> bool {
    let is_text = !one.contains(&0) && !other.contains(&0);
    one == other || is_text && plain(one).eq(plain(other))
}

/// The bytes with each line of Windows ended as on Linux. A carriage return anywhere else stays.
fn plain(text: &[u8]) -> impl Iterator<Item = u8> {
    let bytes = text.iter().enumerate();
    let kept = bytes.filter(|(at, byte)| **byte != b'\r' || text.get(at + 1) != Some(&b'\n'));
    kept.map(|(_, byte)| *byte)
}

/// The tracked files whose text or mode is not what is staged.
pub fn edited(project: &Project) -> Result<HashSet<String>, String> {
    let raw = git(
        Some(&project.root),
        &[
            "--no-optional-locks",
            "diff",
            "--no-ext-diff",
            "--no-renames",
            "--raw",
            "--no-abbrev",
            "-z",
        ],
    )?;
    let mut reader = Reader::open(project)?;
    let mut edited = HashSet::new();
    let mut parts = raw.split_terminator('\0');
    while let (Some(about), Some(name)) = (parts.next(), parts.next()) {
        // `:<mode> <mode> <blob> <blob> <status>`, each time what is staged and then the file.
        let mut about = about.trim_start_matches(':').split(' ');
        let (staged, now, blob) = (about.next(), about.next(), about.next());
        let is_as_staged = staged == now
            && blob.is_some_and(|blob| {
                let held = reader.blob(blob);
                let shown = shown(&project.root.join(name));
                held.is_ok_and(|held| shown.is_ok_and(|shown| is_same_text(&held, &shown)))
            });
        if !is_as_staged {
            edited.insert(name.to_string());
        }
    }
    Ok(edited)
}

/// Gives a copy the line endings that the project itself asks for, wherever a file in it differs
/// from Git's own in nothing else. Whatever this computer's settings made of them, both sides then
/// have the same. The project asks by the attributes it tracks, which the copy at `change` holds.
///
/// `entries` is what `git ls-files --stage` or `git ls-tree` prints of the files in the copy.
pub fn settle(
    project: &Project,
    entries: &str,
    copy: &Tree,
    change: &Path,
    folder: &Path,
) -> Result<(), String> {
    let mut reader = Reader::open(project)?;
    let mut other = Vec::new();
    for entry in entries.split_terminator('\0') {
        let (about, name) = entry.split_once('\t').ok_or("git's files are not read")?;
        let path = copy.root.join(name);
        // A link has no lines, and a submodule is a folder.
        if !path.symlink_metadata().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        // `<mode> <blob> <stage>`, or `<mode> blob <blob>`.
        let blob = about.split(' ').skip(1).find(|part| *part != "blob");
        let held = reader.blob(blob.ok_or("git's files are not read")?);
        let shown = std::fs::read(&path);
        let (held, shown) = held
            .and_then(|held| Ok((held, shown?)))
            .map_err(|why| format!("{name} cannot be read: {why}"))?;
        if held != shown && is_same_text(&held, &shown) {
            other.push(name);
        }
    }
    if other.is_empty() {
        return Ok(());
    }
    let out = check_out(project, entries, &other, change, folder)?;
    for name in other {
        let failed = |why: std::io::Error| format!("{name} cannot be written: {why}");
        let path = copy.root.join(name);
        let mode = path.metadata().map_err(failed)?.permissions();
        put(
            &copy.root,
            name,
            std::fs::read(out.join(name)).map_err(failed)?,
        )?;
        std::fs::set_permissions(path, mode).map_err(failed)?;
    }
    Ok(())
}

/// Has Git write these files into a folder of its own, by the attributes in `change` alone. Git
/// always reads `info/attributes` of the repository it works in, so this one is new and empty, and
/// borrows the project's objects.
fn check_out(
    project: &Project,
    entries: &str,
    names: &[&str],
    change: &Path,
    folder: &Path,
) -> Result<PathBuf, String> {
    let root = Some(&project.root);
    let objects = git(root, &["rev-parse", "--git-path", "objects"])?;
    let objects = project.root.join(objects.trim_end_matches('\n'));
    let format = git(root, &["rev-parse", "--show-object-format"])?;
    std::fs::create_dir(folder).map_err(|why| format!("no temporary folder: {why}"))?;
    let (repository, out) = (folder.join("git"), folder.join("files"));
    let run = |args: &[&str], input: &str| {
        let mut command = own_settings(change);
        command
            .env("GIT_DIR", &repository)
            .env("GIT_WORK_TREE", change)
            .env("GIT_OBJECT_DIRECTORY", &objects)
            .env("GIT_INDEX_FILE", folder.join("index"))
            .args(args);
        output(command, input.as_bytes())
    };
    let format = format!("--object-format={}", format.trim());
    let mut init = own_settings(folder);
    // Git would take a repository that the shell names for the one to make, as in a hook.
    init.env("GIT_DIR", &repository)
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .args(["init", "--quiet", "--bare", "--template=", &format]);
    output(init, b"")?;
    run(&["update-index", "-z", "--index-info"], entries)?;
    let prefix = format!(
        "--prefix={}/",
        out.to_str().ok_or("the folder is not UTF-8")?
    );
    let names = names.join("\0") + "\0";
    run(&["checkout-index", "-z", "--stdin", &prefix], &names)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::is_same_text;

    /// Every text of up to five of these bytes.
    fn texts() -> Vec<Vec<u8>> {
        let mut all = vec![Vec::new()];
        let mut at = 0;
        while all[at].len() < 5 {
            for byte in *b"\r\na\0" {
                let mut longer = all[at].clone();
                longer.push(byte);
                all.push(longer);
            }
            at += 1;
        }
        all
    }

    /// The lines, each without the one carriage return that may stand before its line feed. What
    /// follows the last line feed has none, so a carriage return at its end is part of the text.
    fn lines(text: &[u8]) -> Vec<&[u8]> {
        let mut lines: Vec<&[u8]> = text.split(|byte| *byte == b'\n').collect();
        let last = lines.pop();
        let ended = lines
            .iter()
            .map(|line| line.strip_suffix(b"\r").unwrap_or(line));
        ended.chain(last).collect()
    }

    // The owner's words of Dec 29, 2026: a file that differs only in its line endings is no edited
    // one, and a real edit counts.
    #[test]
    fn two_files_are_the_same_text_when_their_line_endings_alone_differ() {
        let texts = texts();
        assert_eq!(texts.len(), 1365);
        for one in &texts {
            for other in &texts {
                let has_zero = one.contains(&0) || other.contains(&0);
                let expected = one == other || !has_zero && lines(one) == lines(other);
                assert_eq!(is_same_text(one, other), expected, "{one:?} {other:?}");
            }
        }
    }
}
