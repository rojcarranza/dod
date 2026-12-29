//! What the tracked files hold, read from Git and not from the working copy. A line-ending setting
//! or a filter of this computer rewrites the files there, and would give one commit two reports.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Stdio};

use crate::files::{At, Project, command, git, output};

/// Which content a file has.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Content {
    /// Git's own name for it.
    Blob(String),
    /// What the working copy holds, where Git has another content or none.
    Edited,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct File {
    pub name: String,
    pub content: Content,
    /// Whether it is a link, whose content is the path that it holds.
    pub is_link: bool,
}

pub struct Main {
    pub commit: String,
    pub files: Vec<File>,
    /// For each file that moved, its name in the change and then the one it has here.
    pub moved: BTreeMap<String, String>,
}

/// The files of the change, and of main beside it.
pub struct Contents {
    pub change: Vec<File>,
    /// What the next commit would hold for each file that was edited since it was staged.
    pub staged: Vec<File>,
    /// Or why main could not be found.
    pub main: Result<Main, String>,
}

impl Contents {
    pub fn read(project: &Project, main: &Result<String, String>) -> Result<Self, String> {
        let main = match main {
            Ok(commit) => Ok(Main {
                commit: commit.clone(),
                files: committed(project, commit)?,
                moved: moved(project.renames(commit, &At::WorkingCopy)?),
            }),
            Err(why) => Err(why.clone()),
        };
        let (change, staged) = present(project)?;
        Ok(Self {
            change,
            staged,
            main,
        })
    }

    pub fn names(&self) -> Vec<String> {
        self.change.iter().map(|file| file.name.clone()).collect()
    }
}

/// Turns renames around, so that a new name gives the old one.
pub fn moved(renames: BTreeMap<String, String>) -> BTreeMap<String, String> {
    renames.into_iter().map(|(old, new)| (new, old)).collect()
}

/// A submodule is a commit of another project, whose files Git does not track here.
const SUBMODULE: &str = "160000";
const LINK: &str = "120000";

/// The tracked files as they are, each by what Git holds unless it is edited, and then what is
/// staged for those that are.
fn present(project: &Project) -> Result<(Vec<File>, Vec<File>), String> {
    let index = git(Some(&project.root), &["ls-files", "--stage", "-z"])?;
    let edited = git(
        Some(&project.root),
        &[
            "--no-optional-locks",
            "diff",
            "--no-ext-diff",
            "--no-renames",
            "--name-only",
            "-z",
        ],
    )?;
    let edited: HashSet<&str> = edited.split_terminator('\0').collect();
    let mut files: Vec<File> = Vec::new();
    let mut staged = Vec::new();
    for entry in index.split_terminator('\0') {
        let (about, name) = entry.split_once('\t').ok_or("git ls-files is not read")?;
        let mut about = about.split(' ');
        let (mode, blob) = (about.next(), about.next().unwrap_or_default());
        // A conflict gives a file one entry for each side, one after the other.
        if mode == Some(SUBMODULE) || files.last().is_some_and(|last| last.name == name) {
            continue;
        }
        let held = File {
            name: name.into(),
            content: Content::Blob(blob.into()),
            is_link: mode == Some(LINK),
        };
        if !edited.contains(name) {
            files.push(held);
            continue;
        }
        staged.push(held);
        let kind = project.root.join(name).symlink_metadata();
        if let Some(kind) = kind.ok().filter(|kind| kind.is_file() || kind.is_symlink()) {
            files.push(File {
                name: name.into(),
                content: Content::Edited,
                is_link: kind.is_symlink(),
            });
        }
    }
    Ok((files, staged))
}

fn committed(project: &Project, commit: &str) -> Result<Vec<File>, String> {
    let tree = git(
        Some(&project.root),
        &["ls-tree", "-r", "-z", "--full-tree", commit],
    )?;
    let mut files = Vec::new();
    for entry in tree.split_terminator('\0') {
        let (about, name) = entry.split_once('\t').ok_or("git ls-tree is not read")?;
        let about: Vec<&str> = about.split(' ').collect();
        let [mode, _, blob] = about[..] else {
            return Err("git ls-tree is not read".into());
        };
        if mode != SUBMODULE {
            files.push(File {
                name: name.into(),
                content: Content::Blob(blob.into()),
                is_link: mode == LINK,
            });
        }
    }
    Ok(files)
}

/// What one commit of the change wrote.
pub struct Written {
    pub commit: String,
    pub files: Vec<File>,
}

/// The change's commits, and each commit of main that one of them was written on.
pub struct History {
    pub commits: Vec<Written>,
    /// Main itself is one of them. A change that merged main later has older ones too.
    pub bases: HashMap<String, Vec<File>>,
    /// The first of the commits whose own parents a shallow clone lacks.
    pub cut: Option<String>,
}

impl History {
    pub fn read(project: &Project, main: &Main) -> Result<Self, String> {
        let range = format!("{}..HEAD", main.commit);
        let list = [
            "rev-list",
            "--reverse",
            "--topo-order",
            "--boundary",
            &range,
        ];
        let list = git(Some(&project.root), &list)?;
        let (outside, commits): (Vec<&str>, Vec<&str>) =
            list.lines().partition(|line| line.starts_with('-'));
        let mut bases = HashMap::from([(main.commit.clone(), main.files.clone())]);
        for base in outside {
            let base = base.trim_start_matches('-');
            if !bases.contains_key(base) {
                bases.insert(base.into(), committed(project, base)?);
            }
        }
        Ok(Self {
            cut: project.cut(&commits)?,
            commits: written(project, &commits)?,
            bases,
        })
    }

    /// The commit of main that one of the change's commits stands on, or main itself for a commit
    /// of another history that the change merged.
    pub fn base(&self, project: &Project, main: &Main, commit: &str) -> String {
        let base = git(Some(&project.root), &["merge-base", &main.commit, commit]);
        let base = base.unwrap_or_default();
        match self.bases.contains_key(base.trim()) {
            true => base.trim().into(),
            false => main.commit.clone(),
        }
    }
}

/// Every content that the commits wrote, in their order. A merge counts for what neither side of
/// it had.
fn written(project: &Project, commits: &[&str]) -> Result<Vec<Written>, String> {
    if commits.is_empty() {
        return Ok(Vec::new());
    }
    let commits = commits.join("\n") + "\n";
    let mut command = command(Some(&project.root));
    command.args([
        "diff-tree",
        "--stdin",
        "--root",
        "-r",
        "-c",
        "--no-renames",
        "--no-abbrev",
        "--raw",
        "-z",
    ]);
    let raw = output(command, commits.as_bytes())?;
    let unread = "git diff-tree is not read";
    let mut all: Vec<Written> = Vec::new();
    let mut parts = raw.split_terminator('\0');
    while let Some(part) = parts.next() {
        // One colon for each parent, then the modes, the blobs and a status. The commit's own
        // come after its parents'.
        let parents = part.bytes().take_while(|byte| *byte == b':').count();
        if parents == 0 {
            all.push(Written {
                commit: part.into(),
                files: Vec::new(),
            });
            continue;
        }
        let about: Vec<&str> = part[parents..].split(' ').collect();
        let name = parts.next().ok_or(unread)?;
        let (Some(mode), Some(blob)) = (about.get(parents), about.get(2 * parents + 1)) else {
            return Err(unread.into());
        };
        let is_deleted = mode.bytes().all(|byte| byte == b'0');
        if !is_deleted && *mode != SUBMODULE {
            all.last_mut().ok_or(unread)?.files.push(File {
                name: name.into(),
                content: Content::Blob((*blob).into()),
                is_link: *mode == LINK,
            });
        }
    }
    Ok(all)
}

/// Reads contents, one after another, from one Git that stays open.
pub struct Reader<'a> {
    root: &'a Path,
    git: Child,
    ask: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
}

impl<'a> Reader<'a> {
    pub fn open(project: &'a Project) -> Result<Self, String> {
        let mut git = command(Some(&project.root))
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|why| format!("git did not start: {why}"))?;
        let ask = git.stdin.take();
        let answers = git.stdout.take().ok_or("git gives no output")?;
        Ok(Self {
            root: &project.root,
            git,
            ask,
            answers: BufReader::new(answers),
        })
    }

    pub fn read(&mut self, file: &File) -> Result<Vec<u8>, String> {
        let content = match &file.content {
            Content::Blob(blob) => self.blob(blob),
            Content::Edited => edited(&self.root.join(&file.name)),
        };
        content.map_err(|why| format!("{} cannot be read: {why}", file.name))
    }

    /// What the working copy has in place of the file's content, unseen by Git: a filter wrote it,
    /// or Git was told to take the file for unchanged.
    pub fn unseen(&self, file: &File, content: &[u8]) -> Option<Vec<u8>> {
        if file.content == Content::Edited {
            return None;
        }
        let shown = edited(&self.root.join(&file.name)).ok()?;
        (shown != content).then_some(shown)
    }

    fn blob(&mut self, blob: &str) -> std::io::Result<Vec<u8>> {
        let mut ask = self.ask.as_ref().ok_or(std::io::ErrorKind::BrokenPipe)?;
        writeln!(ask, "{blob}")?;
        let mut about = String::new();
        self.answers.read_line(&mut about)?;
        // `<name> blob <bytes>`, or `<name> missing` where the clone lacks it.
        let size = about
            .trim_end()
            .rsplit_once(" blob ")
            .and_then(|(_, size)| size.parse::<usize>().ok())
            .ok_or_else(|| std::io::Error::other(format!("git says {}", about.trim_end())))?;
        let mut content = vec![0; size + 1];
        self.answers.read_exact(&mut content)?;
        content.truncate(size);
        Ok(content)
    }
}

impl Drop for Reader<'_> {
    fn drop(&mut self) {
        // Git ends once nothing more can be asked.
        self.ask.take();
        self.git.wait().ok();
    }
}

/// A link's content is where it leads, as in Git.
fn edited(path: &Path) -> std::io::Result<Vec<u8>> {
    let kind = path.symlink_metadata()?;
    if kind.is_symlink() {
        return Ok(std::fs::read_link(path)?.into_os_string().into_vec());
    }
    // Reading a pipe would wait for ever.
    if !kind.is_file() {
        return Err(std::io::Error::other("it is no file"));
    }
    std::fs::read(path)
}
