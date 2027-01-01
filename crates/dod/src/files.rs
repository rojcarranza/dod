//! The project's tracked files, read through Git, in the change and on main.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::line_endings;
use crate::sides::Folder;

pub struct Project {
    pub root: PathBuf,
}

/// Which version of the project's files.
pub enum At {
    WorkingCopy,
    /// What is staged for the next commit.
    Index,
    Commit(String),
}

impl Project {
    pub fn open() -> Result<Self, String> {
        let out = git(None, &["rev-parse", "--show-toplevel"])?;
        let root = out.strip_suffix('\n').unwrap_or(&out);
        Ok(Self { root: root.into() })
    }

    /// The checked-out commit, or `None` before the first.
    pub fn commit(&self) -> Option<String> {
        let out = git(
            Some(&self.root),
            &["rev-parse", "--verify", "--quiet", "HEAD"],
        );
        out.ok().map(|commit| commit.trim().to_string())
    }

    /// Whether a tracked file differs from the commit, in more than its line endings. `dod` judges
    /// the files as they are.
    pub fn uncommitted(&self) -> Result<bool, String> {
        let staged = ["diff", "--cached", "--no-ext-diff", "--name-only"];
        let is_staged = !git(Some(&self.root), &staged)?.is_empty();
        Ok(is_staged || !line_endings::edited(self)?.is_empty())
    }

    /// What differs from the commit, in the files and in what is staged.
    pub fn edits(&self, commit: Option<&str>) -> Result<String, String> {
        // Git knows this tree, which holds nothing, in every repository.
        const EMPTY: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
        let folder = Folder::new().map_err(|why| format!("no temporary folder: {why}"))?;
        let mut edits = String::new();
        for staged in [&[][..], &["--cached"]] {
            let mut command = self.on_index_copy(&folder.0)?;
            command
                .args(["diff", "--no-ext-diff"])
                .args(["--no-textconv", "--no-color", "--binary"])
                .args(staged)
                .arg(commit.unwrap_or(EMPTY));
            let out = feed(&mut command, b"").map_err(|why| why.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            edits.push_str(&String::from_utf8_lossy(&out.stdout));
        }
        Ok(edits)
    }

    /// Git with a copy of the index in this folder. `git diff` passes over a file that only looks
    /// touched, and notes in the index that it did. No option for its locks stops that, and without
    /// the note it would list the file.
    pub fn on_index_copy(&self, folder: &Path) -> Result<Command, String> {
        let mut command = command(Some(&self.root));
        command
            .env("GIT_INDEX_FILE", self.copy_index(folder)?)
            // Either would write in the project's `.git`.
            .args(["-c", "core.splitIndex=false", "-c", "core.fsmonitor=false"]);
        Ok(command)
    }

    /// Puts a copy of the index in a folder. Before the first `git add` there is none to copy.
    fn copy_index(&self, folder: &Path) -> Result<PathBuf, String> {
        let index = git(Some(&self.root), &["rev-parse", "--git-path", "index"])?;
        let index = self.root.join(index.trim_end_matches('\n'));
        let copy = folder.join("index");
        if !index.exists() {
            return Ok(copy);
        }
        let failed = |why: std::io::Error| format!("the index is not copied: {why}");
        std::fs::copy(&index, &copy).map_err(failed)?;
        // Git reads a file anew when it is as young as the index, and trusts its date otherwise.
        let written = index.metadata().and_then(|about| about.modified());
        let file = std::fs::File::options().append(true).open(&copy);
        file.and_then(|file| file.set_modified(written?))
            .map_err(failed)?;
        Ok(copy)
    }

    /// Every tracked file that is still there, relative to the root.
    pub fn tracked(&self) -> Result<Vec<String>, String> {
        let all = git(Some(&self.root), &["ls-files", "-z"])?;
        let deleted = git(Some(&self.root), &["ls-files", "-z", "--deleted"])?;
        let deleted: HashSet<&str> = deleted.split('\0').collect();
        Ok(all
            .split('\0')
            .filter(|path| !path.is_empty() && !deleted.contains(path))
            .map(String::from)
            .collect())
    }

    /// Main's newest commit that the change holds, as far as this computer knows main. `named` is
    /// the default branch on the host, where that is known. What `origin` has comes first, since a
    /// branch named main on this computer may be old.
    pub fn main(&self, named: Option<&str>) -> Result<String, String> {
        const REFS: [&str; 5] = [
            "refs/remotes/origin/main",
            "refs/remotes/origin/master",
            // The branch that was checked out there, which is the default one on a host alone.
            "refs/remotes/origin/HEAD",
            "refs/heads/main",
            "refs/heads/master",
        ];
        let named = named
            .map(|name| ["refs/remotes/origin/", "refs/heads/"].map(|at| at.to_string() + name));
        let known = |name: &String| {
            let commit = format!("{name}^{{commit}}");
            git(
                Some(&self.root),
                &["rev-parse", "--verify", "--quiet", &commit],
            )
            .is_ok()
        };
        let name = named
            .into_iter()
            .flatten()
            .chain(REFS.map(String::from))
            .find(known)
            .ok_or("there is no branch main or master, here or on origin")?;
        git(Some(&self.root), &["merge-base", &name, "HEAD"])
            .map(|commit| commit.trim().to_string())
            .map_err(|_| format!("the history here does not reach a commit shared with {name}"))
    }

    /// The address that Git fetches `origin` from: as it is written, and then as Git would use it.
    /// Its settings may send the written one to a proxy, or spell out a short name. A second
    /// address of the remote only takes pushes, such as a mirror's, whose main may be older.
    /// `None` when there is no such remote.
    pub fn origin(&self) -> Option<Vec<String>> {
        let git = |args: &[&str]| git(Some(&self.root), args);
        let used = git(&["remote", "get-url", "origin"]).ok()?;
        let written = git(&["config", "--get-all", "remote.origin.url"]).unwrap_or_default();
        Some(
            written
                .lines()
                .take(1)
                .chain(used.lines())
                .map(Into::into)
                .collect(),
        )
    }

    /// When a commit was made, in seconds from the start of 1970.
    pub fn made(&self, commit: &str) -> Result<u64, String> {
        let show = [
            "show",
            "--no-patch",
            "--no-show-signature",
            "--format=%ct",
            commit,
        ];
        let seconds = git(Some(&self.root), &show)?;
        let seconds = seconds.trim();
        seconds
            .parse()
            .map_err(|_| format!("Git gives {commit} no date after 1970: {seconds}"))
    }

    /// Whether the change holds a commit, or `None` when the history here is cut short. A commit
    /// that this computer never fetched is one the change lacks.
    pub fn holds(&self, commit: &str) -> Option<bool> {
        let mut ancestor = command(Some(&self.root));
        ancestor
            // A partial clone would ask its remote for the commit, and write in the project.
            .env("GIT_NO_LAZY_FETCH", "1")
            .args(["merge-base", "--is-ancestor", commit, "HEAD"]);
        if output(ancestor, b"").is_ok() {
            return Some(true);
        }
        let shallow = git(Some(&self.root), &["rev-parse", "--is-shallow-repository"]);
        shallow
            .is_ok_and(|cut| cut.trim() == "false")
            .then_some(false)
    }

    /// The first of these commits whose parents a shallow clone lacks.
    pub fn cut(&self, commits: &[&str]) -> Result<Option<String>, String> {
        let shallow = git(Some(&self.root), &["rev-parse", "--git-path", "shallow"])?;
        // Git keeps no such file for a whole clone.
        let shallow = std::fs::read_to_string(self.root.join(shallow.trim_end_matches('\n')));
        let shallow = shallow.unwrap_or_default();
        let ends: HashSet<&str> = shallow.lines().collect();
        let cut = commits.iter().find(|commit| ends.contains(*commit));
        Ok(cut.map(|commit| commit.to_string()))
    }

    /// The commits that the change adds to a commit of main, each by its name and its message.
    pub fn messages(&self, main: &str) -> Result<Vec<(String, String)>, String> {
        let mut log = command(Some(&self.root));
        log.args(["log", "-z", "--no-show-signature", "--encoding=UTF-8"])
            .args(["--format=%H%n%B", &format!("{main}..HEAD")]);
        let log = bytes(log, b"")?;
        // A message in a broken encoding still names its issue.
        let log = String::from_utf8_lossy(&log);
        let commits = log.split_terminator('\0');
        let commits = commits.map(|commit| commit.split_once('\n').unwrap_or((commit, "")));
        Ok(commits
            .map(|(name, message)| (name.into(), message.into()))
            .collect())
    }

    /// The commits that a branch stood at up to this one, and none that a merge brought in from
    /// another branch. Empty when the commit is not here.
    pub fn line(&self, commit: &str) -> Vec<String> {
        let mut line = command(Some(&self.root));
        line.env("GIT_NO_LAZY_FETCH", "1")
            .args(["rev-list", "--first-parent", commit]);
        let line = output(line, b"").unwrap_or_default();
        line.lines().map(String::from).collect()
    }

    /// Writes a commit's files under `to`, and gives their names. `git archive` would leave out
    /// what the project marks `export-ignore`.
    pub fn export(&self, commit: &str, to: &Path) -> Result<Vec<String>, String> {
        let index = to.with_extension("index");
        let git = |args: &[&str]| {
            let mut command = command(Some(&self.root));
            // A split index or a file system monitor would write in the project's `.git`.
            command
                .env("GIT_INDEX_FILE", &index)
                .args(["-c", "core.splitIndex=false", "-c", "core.fsmonitor=false"])
                .args(args);
            output(command, b"")
        };
        let to = to.to_str().ok_or("the temporary folder is not UTF-8")?;
        git(&["read-tree", commit])?;
        git(&["checkout-index", "--all", &format!("--prefix={to}/")])?;
        let names = git(&["ls-files", "-z"])?;
        Ok(names.split_terminator('\0').map(String::from).collect())
    }

    /// The files that moved between the commit and another version: the old name, then the new one.
    pub fn renames(&self, commit: &str, to: &At) -> Result<BTreeMap<String, String>, String> {
        let mut diff = vec![
            // The share of a file that stayed tells a move, and it counts each byte of a line's end.
            "-c",
            "core.autocrlf=input",
            // Git would note in the project's index which touched files are as staged.
            "-c",
            "diff.autoRefreshIndex=false",
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--name-status",
            "--find-renames",
            // No limit, so that the size of a change does not turn moved files into new ones.
            "-l0",
            "--diff-filter=R",
            "-z",
        ];
        match to {
            At::WorkingCopy => diff.push(commit),
            At::Index => diff.extend(["--cached", commit]),
            At::Commit(to) => diff.extend([commit, to]),
        }
        let out = git(Some(&self.root), &diff)?;
        let mut parts = out.split_terminator('\0');
        let mut renames = BTreeMap::new();
        while let (Some(_), Some(old), Some(new)) = (parts.next(), parts.next(), parts.next()) {
            renames.insert(old.to_string(), new.to_string());
        }
        Ok(renames)
    }

    /// The names of a commit's files.
    pub fn names(&self, commit: &str) -> Result<Vec<String>, String> {
        let list = ["ls-tree", "-r", "-z", "--name-only", "--full-tree", commit];
        let names = git(Some(&self.root), &list)?;
        Ok(names.split_terminator('\0').map(String::from).collect())
    }

    /// The text a file has in a commit. A link counts as the file it leads to in that commit.
    pub fn text_at(&self, commit: &str, file: &str) -> Result<String, String> {
        let mut command = command(Some(&self.root));
        command
            .args(["cat-file", "--batch", "--follow-symlinks"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut child = command.spawn().map_err(|why| why.to_string())?;
        // Git reads this one line whole before it prints, so neither waits for the other.
        if let Some(mut stdin) = child.stdin.take() {
            writeln!(stdin, "{commit}:{file}").map_err(|why| why.to_string())?;
        }
        let out = child.wait_with_output().map_err(|why| why.to_string())?;
        let text = String::from_utf8(out.stdout).map_err(|_| "it is not UTF-8")?;
        match text.split_once('\n') {
            Some((about, text)) if about.contains(" blob ") => Ok(text.into()),
            _ => Err("it leads to no file of the project".into()),
        }
    }

    /// The commit a tag names, or `None` when there is no such tag.
    pub fn tagged(&self, tag: &str) -> Option<String> {
        let commit = format!("refs/tags/{tag}^{{commit}}");
        let read = ["rev-parse", "--verify", "--quiet", &commit];
        let commit = git(Some(&self.root), &read).ok()?;
        Some(commit.trim().into())
    }

    /// Whether there is any tag, and those on neither the checked-out commit nor a later one.
    pub fn tags(&self) -> Result<(bool, Vec<String>), String> {
        let list = |only: &[&str]| {
            let mut args = vec!["for-each-ref", "--format=%(refname:strip=2)"];
            args.extend(only);
            args.push("refs/tags");
            let tags = git(Some(&self.root), &args)?;
            Ok::<_, String>(tags.lines().map(String::from).collect::<Vec<_>>())
        };
        let all = list(&[])?;
        let earlier = match self.commit() {
            Some(_) => list(&["--no-contains=HEAD"])?,
            None => Vec::new(),
        };
        Ok((!all.is_empty(), earlier))
    }
}

/// The text of a tracked file, or `None` where there is none. A link counts as the file it leads
/// to, which has to be tracked too, or two computers could read two texts.
pub fn text(root: &Path, tracked: &[String], file: &str) -> Result<Option<String>, String> {
    if !tracked.iter().any(|path| path == file) {
        return Ok(None);
    }
    let path = real(root, Path::new(file)).ok_or("it leads to no file of the project")?;
    if !tracked.iter().any(|tracked| Path::new(tracked) == path) {
        return Err(format!("Git does not track {}", path.display()));
    }
    std::fs::read_to_string(root.join(path))
        .map(Some)
        .map_err(|why| why.to_string())
}

/// The text without the byte order mark that some Windows editors write before the first line. A
/// second one, or one further on, is text.
pub fn unmarked(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Where a path of the project leads once every link is followed, from the root.
pub fn real(root: &Path, path: &Path) -> Option<PathBuf> {
    let to = root.join(path).canonicalize().ok()?;
    Some(to.strip_prefix(root.canonicalize().ok()?).ok()?.into())
}

/// Git, reading what the commits hold. `git replace` and a graft show this computer something else
/// in its place, such as other parents or files, which no one else gets.
pub fn command(root: Option<&PathBuf>) -> Command {
    let mut command = Command::new("git");
    if let Some(root) = root {
        command.current_dir(root);
    }
    command
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_GRAFT_FILE", "/dev/null");
    command
}

/// Git at `at` with no setting of this computer: neither the user's nor the system's, nor any that
/// the shell hands on. A repository's own still count where there is one.
pub fn own_settings(at: &Path) -> Command {
    let mut command = command(Some(&at.to_path_buf()));
    command
        .env("GIT_CEILING_DIRECTORIES", at.parent().unwrap_or(at))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_ATTR_SOURCE")
        // The user's attributes count without any setting that names them.
        .args(["-c", "core.attributesFile=/dev/null"]);
    command
}

pub fn git(root: Option<&PathBuf>, args: &[&str]) -> Result<String, String> {
    let mut command = command(root);
    command.args(args);
    output(command, b"")
}

/// What Git prints when it is given `input`.
pub fn output(command: Command, input: &[u8]) -> Result<String, String> {
    // A lossy name would point rustfmt at a file that is not there.
    String::from_utf8(bytes(command, input)?).map_err(|_| "a file name is not UTF-8".to_string())
}

fn bytes(mut command: Command, input: &[u8]) -> Result<Vec<u8>, String> {
    let out = feed(&mut command, input).map_err(|why| format!("git did not start: {why}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}

fn feed(command: &mut Command, input: &[u8]) -> std::io::Result<Output> {
    let mut program = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdin = program.stdin.take();
    // Git prints while it still reads, so one that waits for the other would wait for ever.
    std::thread::scope(|scope| {
        scope.spawn(move || stdin.map(|mut stdin| stdin.write_all(input)));
        program.wait_with_output()
    })
}
