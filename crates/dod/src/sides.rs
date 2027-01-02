//! The two sides dod compares: a copy of the change and one of main, in a temporary folder. A
//! tool that builds would write in the project, and settings Git does not track would count.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};

use dod_core::{File, Language};

use crate::build_settings;
use crate::cargo_config;
use crate::files::{At, Project, git};
use crate::issues::Issue;
use crate::java_settings;
use crate::languages;
use crate::line_endings;
use crate::settings::{Mains, Settings};
use crate::tested;

/// A copy of the project as it is on one side.
pub struct Tree {
    pub root: PathBuf,
    /// The files it holds, which are the tracked ones but for links that lead out of it.
    pub tracked: Vec<String>,
    /// Those that a script has a shell run although they do not say that they are Shell.
    pub as_shell: HashSet<String>,
}

impl Tree {
    fn new(root: PathBuf, tracked: Vec<String>) -> Self {
        Self {
            root,
            tracked,
            as_shell: HashSet::new(),
        }
    }

    /// The tracked files, with what says which language each is in.
    pub fn files(&self) -> Vec<File> {
        self.mark(languages::read(&self.root, &self.tracked))
    }

    /// Gives a file that a script has a shell run the program that runs it, as a `#!` line would.
    pub fn mark(&self, mut files: Vec<File>) -> Vec<File> {
        for file in &mut files {
            if self.as_shell.contains(&file.path) {
                file.program = Some("bash".into());
            }
        }
        files
    }

    /// Where its builds go. Each side needs a folder of its own: cargo knows a package by its
    /// place in the workspace, not by where the workspace is, so it would take the other side's
    /// finished build for this one's.
    pub fn target(&self) -> PathBuf {
        self.root.with_extension("target")
    }

    /// Where the test layers build, apart from `cargo check`. They share one build.
    pub fn tests(&self) -> PathBuf {
        self.target().join("tests")
    }

    /// Every folder that holds a tracked file, by its name from the root.
    pub fn folders(&self) -> BTreeSet<&Path> {
        let names = self.tracked.iter();
        names
            .flat_map(|name| Path::new(name).ancestors().skip(1))
            .collect()
    }

    /// The tracked file that a tool gets when it opens one of these names in a folder, by the path
    /// that the tool opens. On macOS that file may have other capitals, or a letter such as `ſ` in
    /// the place of an `s`. Only the file system knows which names it takes for one, so it is asked.
    pub fn opened(&self, names: &[&str]) -> BTreeMap<String, String> {
        let tracked: HashSet<&str> = self.tracked.iter().map(String::as_str).collect();
        let place = |name: &str| {
            let there = self.root.join(name).symlink_metadata().ok()?;
            Some((there.dev(), there.ino()))
        };
        let mut opened = BTreeMap::new();
        for folder in self.folders() {
            for name in names {
                let path = folder.join(name).to_string_lossy().into_owned();
                let file = if tracked.contains(path.as_str()) {
                    Some(path.clone())
                } else {
                    place(&path).and_then(|asked| {
                        let mut files = self.tracked.iter();
                        let is_here = |file: &str| Path::new(file).parent() == Some(folder);
                        files
                            .find(|file| is_here(file) && place(file) == Some(asked))
                            .cloned()
                    })
                };
                if let Some(file) = file {
                    opened.insert(path, file);
                }
            }
        }
        opened
    }

    /// The name from the root of the file that a tool reads at `path`. Any folder on the way may be
    /// a link, and on macOS a name may have other capitals than the one Git tracks.
    pub fn real_name(&self, path: &Path) -> Option<String> {
        let path = path.canonicalize().ok()?;
        let name = path.strip_prefix(&self.root).ok()?;
        Some(name.to_string_lossy().into_owned())
    }
}

/// A side and what its settings files say.
pub struct Side {
    pub tree: Tree,
    pub settings: Settings,
    /// What its settings say of the test runs that dod does not follow, each with the language of
    /// those tests.
    pub unfollowed: Vec<(Language, String)>,
    /// Each settings file that has a failed test run again, with the setting.
    pub retries: Vec<(String, String)>,
    /// Each setting that takes from the tests what a debug build checks.
    pub unchecked: Vec<String>,
    /// What dod took out of the settings of Spotless and PMD.
    pub sealed: Vec<(java_settings::Tool, String)>,
}

pub struct Main {
    pub side: Side,
    /// The files that moved: the name on main, then the one in the change.
    pub renames: BTreeMap<String, String>,
}

/// The change with main's settings in place of its own.
pub struct UnderMain {
    pub tree: Tree,
    pub settings: Mains,
    /// Whether the settings of each tool differ at all. Where they do not, one run counts twice.
    pub lint: bool,
    pub format: bool,
}

pub struct Sides {
    pub change: Side,
    /// Or why main could not be found.
    pub main: Result<Main, String>,
    pub under_main: Option<UnderMain>,
    /// The folder of each copy that holds files of the project, in `folder`.
    copies: Mutex<Vec<String>>,
    folder: Folder,
}

impl Sides {
    pub fn open(
        project: &Project,
        tracked: &[String],
        main: &Result<String, String>,
    ) -> Result<Self, String> {
        let folder = Folder::new().map_err(|why| format!("no temporary folder: {why}"))?;
        let tree = Tree::new(folder.0.join("change"), tracked.to_vec());
        copy(&project.root, &tree)?;
        let entries = git(Some(&project.root), &["ls-files", "--stage", "-z"])?;
        let attributes = tree.root.clone();
        let settled = folder.0.join("change-lines");
        line_endings::settle(project, &entries, &tree, &attributes, &settled)?;
        let change = Side::read(tree)?;
        let main = match main {
            Ok(commit) => {
                let root = folder.0.join("main");
                let tracked = project.export(commit, &root)?;
                let tree = Tree::new(root, tracked);
                let list = ["ls-tree", "-r", "-z", "--full-tree", commit];
                let entries = git(Some(&project.root), &list)?;
                let settled = folder.0.join("main-lines");
                line_endings::settle(project, &entries, &tree, &attributes, &settled)?;
                Ok(Main {
                    side: Side::read(tree)?,
                    renames: project.renames(commit, &At::WorkingCopy)?,
                })
            }
            Err(why) => Err(why.clone()),
        };
        let under_main = match &main {
            Ok(main) => under_main(&folder, &change, main)?,
            Err(_) => None,
        };
        Ok(Self {
            change,
            main,
            under_main,
            copies: Mutex::new(["change", "main", "under-main"].map(String::from).into()),
            folder,
        })
    }

    /// One more copy of the change, for a tool whose settings the other copies leave as they are.
    pub fn copy_of_change(&self, name: &str) -> Result<Tree, String> {
        let tree = Tree::new(self.folder.0.join(name), self.change.tree.tracked.clone());
        copy(&self.change.tree.root, &tree)?;
        self.copies().push(name.into());
        Ok(tree)
    }

    /// A copy of a copy, for a tool that writes beside the files it reads.
    pub fn scratch(&self, of: &Path, name: &str) -> Result<PathBuf, String> {
        let root = self.folder.0.join(name);
        let failed = |why: std::io::Error| format!("no copy to build in: {why}");
        if root.exists() {
            std::fs::remove_dir_all(&root).map_err(failed)?;
        }
        copy_all(of, &root).map_err(failed)?;
        self.copies().push(name.into());
        Ok(root)
    }

    fn copies(&self) -> MutexGuard<'_, Vec<String>> {
        self.copies.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The folder that holds the copies. A tool that looks for its settings in the folders above
    /// a file comes past it.
    pub fn above(&self) -> &Path {
        &self.folder.0
    }

    /// Names files from the project's root, so that a log reads the same from any run.
    pub fn plain(&self, log: &str) -> String {
        let mut log = log.to_string();
        for copy in self.copies().iter() {
            log = log.replace(&format!("{}/", self.folder.0.join(copy).display()), "");
        }
        log.replace(&format!("{}/", self.folder.0.display()), "")
    }

    pub fn plain_issues(&self, issues: &mut [Issue]) {
        for text in issues.iter_mut().flat_map(Issue::texts) {
            *text = self.plain(text);
        }
    }
}

impl Side {
    fn read(mut tree: Tree) -> Result<Self, String> {
        keep_inside(&mut tree)?;
        let mut sealed = cargo_config::seal(&tree)?;
        let of_cargo = std::mem::take(&mut sealed.tests).into_iter();
        let mut unfollowed: Vec<_> = of_cargo.map(|saw| (Language::Rust, saw)).collect();
        let mut retries = std::mem::take(&mut sealed.retries);
        unfollowed.extend(tested::seal(&tree, &mut retries)?);
        let sealed_java = java_settings::seal(&tree)?;
        let mut profiles = std::mem::take(&mut sealed.profiles);
        let mut unchecked = std::mem::take(&mut sealed.unchecked);
        let settings = Settings::read(&tree, sealed);
        profiles.extend(settings.profiles());
        unchecked.extend(build_settings::of_profiles(&profiles));
        Ok(Self {
            tree,
            settings,
            unfollowed,
            retries,
            unchecked,
            sealed: sealed_java,
        })
    }
}

fn under_main(folder: &Folder, change: &Side, main: &Main) -> Result<Option<UnderMain>, String> {
    let settings = main
        .side
        .settings
        .for_change(&change.settings, &main.renames);
    let lint = !settings.lint_as(&change.settings);
    let format = !settings.format_as(&change.settings);
    if !lint && !format {
        return Ok(None);
    }
    let tree = Tree::new(folder.0.join("under-main"), change.tree.tracked.clone());
    copy(&change.tree.root, &tree)?;
    settings.put(&tree.root, &change.settings)?;
    Ok(Some(UnderMain {
        tree,
        settings,
        lint,
        format,
    }))
}

fn copy(from: &Path, to: &Tree) -> Result<(), String> {
    std::fs::create_dir_all(&to.root).map_err(|why| why.to_string())?;
    for name in &to.tracked {
        let failed = |why: std::io::Error| format!("{name} cannot be copied: {why}");
        let (old, new) = (from.join(name), to.root.join(name));
        if let Some(folder) = new.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        let kind = old.symlink_metadata().map_err(failed)?.file_type();
        if kind.is_symlink() {
            let leads = std::fs::read_link(&old).map_err(failed)?;
            symlink(leads, &new).map_err(failed)?;
        } else if kind.is_dir() {
            // A submodule, whose files Git does not track here.
            std::fs::create_dir_all(&new).map_err(failed)?;
        } else {
            std::fs::copy(&old, &new).map_err(failed)?;
        }
    }
    Ok(())
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (old, new) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            symlink(std::fs::read_link(&old)?, &new)?;
        } else if kind.is_dir() {
            copy_all(&old, &new)?;
        } else {
            std::fs::copy(&old, &new)?;
        }
    }
    Ok(())
}

/// Takes the links that lead out of a copy away. What they lead to is not the project's, and a
/// file written through one would land there.
fn keep_inside(tree: &mut Tree) -> Result<(), String> {
    let leads_out = |name: &String| {
        let path = tree.root.join(name);
        let leads = path.canonicalize();
        path.is_symlink() && leads.is_ok_and(|leads| !leads.starts_with(&tree.root))
    };
    let (out, inside): (Vec<String>, _) = tree.tracked.iter().cloned().partition(leads_out);
    tree.tracked = inside;
    for name in out {
        std::fs::remove_file(tree.root.join(&name)).map_err(|why| format!("{name}: {why}"))?;
    }
    Ok(())
}

/// Writes one file of a copy. A link is replaced and never followed, and a folder that is a link
/// or is not there takes no file.
pub fn put(root: &Path, name: &str, text: impl AsRef<[u8]>) -> Result<(), String> {
    let path = root.join(name);
    let folder = path.parent().unwrap_or(root);
    if folder.canonicalize().ok().as_deref() != Some(folder) {
        return Ok(());
    }
    if path.symlink_metadata().is_ok() {
        std::fs::remove_file(&path).map_err(|why| format!("{name}: {why}"))?;
    }
    std::fs::write(&path, text).map_err(|why| format!("{name}: {why}"))
}

/// A temporary folder of this run, which goes when the run ends.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> std::io::Result<Self> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        // Cargo names files by their real path, and macOS keeps this folder behind a link.
        let folder = std::env::temp_dir()
            .canonicalize()?
            .join(format!("dod-{}-{now}", std::process::id()));
        std::fs::DirBuilder::new().mode(0o700).create(&folder)?;
        remove_when_killed(&folder);
        Ok(Self(folder))
    }
}

/// Ctrl+C or a kill ends dod before it can remove the folder. This shell reads a pipe that closes
/// with dod, however dod ends. It stands in a process group of its own, since Ctrl+C reaches the
/// whole group of dod, and it looks again because a cargo that still runs makes the folder anew.
fn remove_when_killed(folder: &Path) {
    const WATCH: &str = "read _; for _ in 1 2 3 4 5 6 7 8 9 10; do \
        [ -e \"$0\" ] || exit; rm -rf \"$0\"; sleep 1; done";
    let watch = Command::new("/bin/sh")
        .args(["-c", WATCH])
        .arg(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    // Without a shell a run that ends by itself still removes the folder.
    if let Ok(mut watch) = watch {
        std::mem::forget(watch.stdin.take());
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}
