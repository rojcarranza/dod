//! Tells a file that somebody edited from one whose line endings alone are not those that Git holds.
//! Git for Windows writes such files into a checkout, and Git on Linux then shows each as changed.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::contents::{Reader, shown};
use crate::files::{Project, git, output, own_settings};
use crate::sides::{Folder, Tree, put};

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
    let folder = Folder::new().map_err(|why| format!("no temporary folder: {why}"))?;
    let mut diff = project.on_index_copy(&folder.0)?;
    // The bytes of a file that Git writes in another encoding, or through a filter, are never those
    // it holds. Only Git can say that such a file is as staged, whatever ends its lines.
    diff.args(["-c", "core.autocrlf=input", "diff", "--no-ext-diff"])
        .args(["--no-renames", "--raw", "--no-abbrev", "-z"]);
    let raw = output(diff, b"")?;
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

/// Gives a copy the line endings that the project itself asks for, wherever a file in it has the
/// text that Git writes: a tool may have written other ones than asked. Whatever this computer's
/// settings made of them, both sides then have the same. The project asks by the
/// attributes it tracks, which the copy at `change` holds.
///
/// Any other file, such as one that somebody edited, gets those that a commit would give it.
///
/// `entries` is what `git ls-files --stage` or `git ls-tree` prints of the files in the copy.
pub fn settle(
    project: &Project,
    entries: &str,
    copy: &Tree,
    change: &Path,
    folder: &Path,
) -> Result<(), String> {
    let is_file = |path: PathBuf| path.symlink_metadata().is_ok_and(|kind| kind.is_file());
    let (mut index, mut names) = (String::new(), Vec::new());
    for entry in entries.split_terminator('\0') {
        let (about, name) = entry.split_once('\t').ok_or("git's files are not read")?;
        // A merge that is not resolved has an entry for each side, one after the other.
        if names.last() == Some(&name) {
            continue;
        }
        // Where `change` has no attributes in a folder, Git would take those of the index.
        let is_attributes = Path::new(name).file_name() == Some(".gitattributes".as_ref());
        if is_attributes && !is_file(change.join(name)) {
            continue;
        }
        // A link and a submodule have no lines, and a plain file may stand in the place of each: Git
        // for Windows writes a link as one that holds its target.
        if !about.starts_with("100") || !is_file(copy.root.join(name)) {
            continue;
        }
        // Git would write no file of a side.
        let about = match about.rsplit_once(' ') {
            Some((side, "1" | "2" | "3")) => format!("{side} 0"),
            _ => about.to_string(),
        };
        index.extend([&about, "\t", name, "\0"]);
        names.push(name);
    }
    let git = Apart::new(project, &index, change, folder)?;
    let held = git.check_out(&names, "held")?;
    let (mut others, mut is_of_windows) = (Vec::new(), false);
    for name in names {
        let (asked, shown) = (read(&held, name)?, read(&copy.root, name)?);
        if !is_same_text(&asked, &shown) {
            others.push(name);
        } else if asked != shown {
            is_of_windows |= asked.len() < shown.len();
            write(&copy.root, name, asked)?;
        }
    }
    // Main's copy is as Git wrote it.
    if copy.root != change || others.is_empty() {
        return Ok(());
    }
    // Git takes none of them where it cannot read one in the encoding that the project names for
    // it. That one then stays as it stands.
    if git.take(&others, is_of_windows).is_err() {
        others.retain(|name| git.take(&[name], is_of_windows).is_ok());
    }
    let taken = git.check_out(&others, "taken")?;
    for name in others {
        write(&copy.root, name, read(&taken, name)?)?;
    }
    Ok(())
}

fn read(root: &Path, name: &str) -> Result<Vec<u8>, String> {
    std::fs::read(root.join(name)).map_err(|why| not_set(name, &why))
}

/// Writes a file of a copy anew, which stays one that may be started.
fn write(root: &Path, name: &str, text: Vec<u8>) -> Result<(), String> {
    let path = root.join(name);
    let mode = path.metadata().map_err(|why| not_set(name, &why))?;
    put(root, name, text)?;
    std::fs::set_permissions(path, mode.permissions()).map_err(|why| not_set(name, &why))
}

fn not_set(name: &str, why: &std::io::Error) -> String {
    format!("the line endings of {name} are not set: {why}")
}

/// Git in a repository of its own, which reads the attributes in `change` alone. Git always reads
/// `info/attributes` of the repository it works in, so this one is new and empty. It borrows the
/// project's objects and writes none there.
struct Apart<'a> {
    change: &'a Path,
    folder: &'a Path,
}

impl<'a> Apart<'a> {
    /// `index` names the files that it holds, as `git update-index --index-info` reads them.
    fn new(
        project: &Project,
        index: &str,
        change: &'a Path,
        folder: &'a Path,
    ) -> Result<Self, String> {
        let root = Some(&project.root);
        let objects = git(root, &["rev-parse", "--git-path", "objects"])?;
        let objects = project.root.join(objects.trim_end_matches('\n'));
        let objects = objects.to_str().ok_or("the folder is not UTF-8")?;
        let format = git(root, &["rev-parse", "--show-object-format"])?;
        let failed = |why: std::io::Error| format!("no temporary folder: {why}");
        std::fs::create_dir(folder).map_err(failed)?;
        let apart = Self { change, folder };
        let format = format!("--object-format={}", format.trim());
        let mut init = own_settings(folder);
        // Git would take a repository that the shell names for the one to make, as in a hook.
        init.env("GIT_DIR", apart.repository())
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .args(["init", "--quiet", "--bare", "--template=", &format]);
        output(init, b"")?;
        let borrows = apart.repository().join("objects/info/alternates");
        std::fs::write(borrows, format!("{objects}\n")).map_err(failed)?;
        apart.run(&["update-index", "-z", "--index-info"], index)?;
        Ok(apart)
    }

    fn repository(&self) -> PathBuf {
        self.folder.join("git")
    }

    fn run(&self, args: &[&str], input: &str) -> Result<String, String> {
        let mut command = own_settings(self.change);
        command
            .env("GIT_DIR", self.repository())
            .env("GIT_WORK_TREE", self.change)
            .env("GIT_INDEX_FILE", self.folder.join("index"))
            .env_remove("GIT_OBJECT_DIRECTORY")
            // Git would read `info/attributes` of the repository that this names.
            .env_remove("GIT_COMMON_DIR")
            .args(args);
        output(command, input.as_bytes())
    }

    /// Has Git write these files into a new folder, as a checkout would.
    fn check_out(&self, names: &[&str], to: &str) -> Result<PathBuf, String> {
        let to = self.folder.join(to);
        let prefix = to.to_str().ok_or("the folder is not UTF-8")?;
        let prefix = format!("--prefix={prefix}/");
        self.run(
            &["checkout-index", "-z", "--stdin", &prefix],
            &listed(names),
        )?;
        Ok(to)
    }

    /// Has Git take these files from `change`, as a commit would. Git for Windows takes its own
    /// line endings out again, but for a file that it already holds with some.
    fn take(&self, names: &[&str], is_of_windows: bool) -> Result<(), String> {
        let value = if is_of_windows { "input" } else { "false" };
        let setting = format!("core.autocrlf={value}");
        // What this folder holds is gone after the run, so Git need not wait for the disk or
        // compress a large file of Git LFS.
        let quick = ["-c", "core.fsync=none", "-c", "core.looseCompression=0"];
        let quick = [&quick[..], &["-c", &setting]].concat();
        let take = [&quick[..], &["update-index", "-z", "--stdin"]].concat();
        self.run(&take, &listed(names)).map(drop)
    }
}

fn listed(names: &[&str]) -> String {
    names.iter().map(|name| format!("{name}\0")).collect()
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
