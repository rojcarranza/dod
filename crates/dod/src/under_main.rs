//! The copies of the change that hold main's settings in place of its own, for a language whose
//! tools read their settings from the project's files.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use dod_core::Language;

use crate::check::Code;
use crate::languages;
use crate::sides::{Main, Sides, Tree, put};

/// A settings file: the name that Git tracks, which macOS may take for the one that the tools open,
/// and what the file holds. It is kept as bytes, since a tool may follow one that is not UTF-8.
pub struct File {
    pub name: String,
    pub text: Vec<u8>,
}

/// What the settings files of one side say to the tools of one language.
pub trait Settings: Sized {
    type Tool: Copy + PartialEq + 'static;
    const TOOLS: &'static [Self::Tool];
    /// What the folders of the copies start with.
    const NAME: &'static str;

    fn read(tree: &Tree) -> Self;
    /// Each settings file by the path from the root that the tools open.
    fn files(&self) -> &BTreeMap<String, File>;
    fn is_same(&self, other: &Self, tool: Self::Tool) -> bool;
    /// Whether these may say one thing for a file at one place and another at the other.
    fn may_differ(&self, tool: Self::Tool, one: &str, other: &str) -> bool;
}

/// Both sides' settings, with the copies that they need.
pub struct Settled<S: Settings> {
    pub change: S,
    /// `None` when there is no main to compare with.
    main: Option<OnMain<S>>,
}

struct OnMain<S: Settings> {
    settings: S,
    files: Vec<String>,
    /// The change with main's settings in place of its own.
    under_main: Option<Replaced<S>>,
    /// The same, with each file that moved at the place it has on main.
    moved: Option<Replaced<S>>,
    /// The name on main of each file that moved, by the one in the change.
    old_names: BTreeMap<String, String>,
}

/// A copy of one side that holds the other's settings in place of its own.
pub struct Replaced<S: Settings> {
    root: PathBuf,
    /// The tools that would read something else there than on the other side.
    misled: Vec<S::Tool>,
    /// The settings files that have another text there.
    unlike: Vec<String>,
}

/// Files to give a tool, each at its place in one copy.
pub struct Batch<'a> {
    pub root: &'a Path,
    /// The place, and then the name in the change.
    pub files: BTreeMap<String, String>,
    /// Every file of the language in that copy, for a tool that follows one into another.
    pub beside: Vec<String>,
    /// Where else to look for a file that another one reads.
    pub sources: BTreeSet<String>,
}

/// The tools of a language whose settings are judged under main's too.
pub trait Settles {
    type Of: Settings;

    fn settled(&self) -> &Settled<Self::Of>;
}

impl<S: Settings> Settled<S> {
    /// Without main's, which is enough to start a tool.
    pub fn of_change(sides: &Sides) -> Self {
        Self {
            change: S::read(&sides.change.tree),
            main: None,
        }
    }

    pub fn gather(language: Language, sides: &Sides, files: &[String]) -> Result<Self, String> {
        Self::of_change(sides).beside_main(language, sides, files)
    }

    pub fn of_main(&self) -> Option<&S> {
        Some(&self.main.as_ref()?.settings)
    }

    pub fn beside_main(
        mut self,
        language: Language,
        sides: &Sides,
        files: &[String],
    ) -> Result<Self, String> {
        if let Ok(main) = &sides.main {
            self.main = Some(OnMain::gather(language, sides, main, files, &self.change)?);
        }
        Ok(self)
    }
}

impl<S: Settings> OnMain<S> {
    fn gather(
        language: Language,
        sides: &Sides,
        main: &Main,
        files: &[String],
        change: &S,
    ) -> Result<Self, String> {
        let settings = S::read(&main.side.tree);
        let tracked = main.side.tree.files();
        let old_names: BTreeMap<String, String> = main
            .renames
            .iter()
            .filter(|(_, new)| files.contains(new))
            .map(|(old, new)| (new.clone(), old.clone()))
            .collect();

        let under_main = if S::TOOLS.iter().all(|tool| settings.is_same(change, *tool)) {
            None
        } else {
            let tree = sides.copy_of_change(&format!("{}-under-main", S::NAME))?;
            Some(replace(tree, change, (&main.side.tree, &settings), files)?)
        };
        let differs = |(new, old): (&String, &String)| {
            S::TOOLS
                .iter()
                .any(|tool| settings.may_differ(*tool, old, new))
        };
        let moved = if old_names.iter().any(differs) {
            let mut tree = sides.copy_of_change(&format!("{}-moved", S::NAME))?;
            for (new, old) in &old_names {
                make_way(&tree.root, old).map_err(|why| format!("{old}: {why}"))?;
                // One that cannot be read is left out, and the tool then says that it is missing.
                let (from, to) = (sides.change.tree.root.join(new), tree.root.join(old));
                if let Ok(text) = std::fs::read(&from) {
                    put(&tree.root, old, text)?;
                    tree.tracked.push(old.clone());
                    // ruff asks whether a script may be started.
                    std::fs::metadata(from)
                        .and_then(|there| std::fs::set_permissions(to, there.permissions()))
                        .map_err(|why| format!("{old}: {why}"))?;
                }
            }
            Some(replace(tree, change, (&main.side.tree, &settings), files)?)
        } else {
            None
        };
        Ok(Self {
            settings,
            files: languages::only(language, &tracked),
            under_main,
            moved,
            old_names,
        })
    }
}

impl<T: Settles> Code<'_, T> {
    /// The change as it is.
    pub fn own(&self) -> Batch<'_> {
        Batch::whole(&self.sides.change.tree.root, &self.files)
    }

    pub fn on_main<'a>(&'a self, main: &'a Main) -> Batch<'a> {
        let files = self.tools.settled().main.as_ref();
        let files = files.map(|main| &main.files[..]);
        Batch::whole(&main.side.tree.root, files.unwrap_or_default())
    }

    /// The files for which main's settings differ from the change's own, where main's count. A
    /// file that moved is judged by those it had on main, as its place there says. `Err` where the tool
    /// would read others than main's in such a copy.
    pub fn under_main(&self, tool: <T::Of as Settings>::Tool) -> Result<Vec<Batch<'_>>, String> {
        let settled = self.tools.settled();
        let Some(main) = &settled.main else {
            return Ok(Vec::new());
        };
        let old_name = |name: &String| {
            let old = main.old_names.get(name)?;
            main.settings.may_differ(tool, old, name).then_some(old)
        };
        let (moved, stayed): (Vec<_>, Vec<_>) =
            self.files.iter().partition(|name| old_name(name).is_some());
        let mut batches = Vec::new();
        if let Some(copy) = &main.under_main
            && !main.settings.is_same(&settled.change, tool)
            && !stayed.is_empty()
        {
            let root = copy.root_for(tool)?;
            let same = stayed.into_iter().map(|name| (name.clone(), name.clone()));
            batches.push(Batch {
                files: same.collect(),
                ..Batch::whole(root, &self.files)
            });
        }
        if let Some(copy) = &main.moved
            && !moved.is_empty()
        {
            let root = copy.root_for(tool)?;
            let places = moved.iter().filter_map(|new| Some((old_name(new)?, *new)));
            let files: BTreeMap<String, String> = places
                .map(|(old, new)| (old.clone(), new.clone()))
                .collect();
            // A file may stand no more where the folder of one on main had to go.
            let still = self.files.iter().filter(|name| {
                let path = root.join(name);
                !files.contains_key(*name) && path.is_file()
            });
            batches.push(Batch {
                root,
                beside: files.keys().chain(still).cloned().collect(),
                sources: moved.iter().map(|new| folder(new)).collect(),
                files,
            });
        }
        Ok(batches)
    }
}

impl<T: Settles> Code<'_, T> {
    /// Every file, for a tool that main names and the change no longer does. Where main's settings are
    /// the change's own, the copy of the change holds them.
    pub fn all_under_main(
        &self,
        tool: <T::Of as Settings>::Tool,
    ) -> Result<Vec<Batch<'_>>, String> {
        let mut batches = self.under_main(tool)?;
        let given: BTreeSet<&String> = batches.iter().flat_map(|one| one.files.values()).collect();
        let mut rest = self.own();
        rest.files.retain(|_, name| !given.contains(name));
        if !rest.files.is_empty() {
            batches.push(rest);
        }
        Ok(batches)
    }
}

/// What a tool made of the files under main's settings, or `None` where those are the change's own.
pub fn ran<R>(
    mains: Result<Vec<Batch>, String>,
    run: impl FnOnce(&[Batch]) -> R,
    unread: impl FnOnce(String) -> R,
) -> Option<R> {
    match mains {
        Ok(batches) if batches.is_empty() => None,
        Ok(batches) => Some(run(&batches)),
        Err(why) => Some(unread(why)),
    }
}

impl<'a> Batch<'a> {
    fn whole(root: &'a Path, files: &[String]) -> Self {
        Self {
            root,
            files: files.iter().map(|f| (f.clone(), f.clone())).collect(),
            beside: files.to_vec(),
            sources: BTreeSet::new(),
        }
    }

    /// The place in the copy of a file that a tool names, from the root of the copy or whole.
    pub fn place(&self, named: &str) -> String {
        let named = named.strip_prefix("./").unwrap_or(named);
        let place = Path::new(named).strip_prefix(self.root);
        place.map_or(named.into(), |place| place.to_string_lossy().into_owned())
    }

    /// The name in the change of a file that a tool names.
    pub fn in_change(&self, named: &str) -> String {
        let place = self.place(named);
        self.files.get(&place).cloned().unwrap_or(place)
    }
}

/// The leading "./" keeps a name that starts with "-" from reading as an option.
pub fn named(place: &str) -> String {
    format!("./{place}")
}

fn folder(name: &str) -> String {
    named(name.rsplit_once('/').map_or("", |(folder, _)| folder))
}

impl<S: Settings> Replaced<S> {
    pub fn root_for(&self, tool: S::Tool) -> Result<&Path, String> {
        match self.misled.contains(&tool) {
            true => Err(format!(
                "a file or a link stands where the other side's settings have a tool look, so it \
                 would read others than those{}\n",
                match self.unlike.is_empty() {
                    true => String::new(),
                    false => format!(": {}", self.unlike.join(", ")),
                }
            )),
            false => Ok(&self.root),
        }
    }
}

/// Puts the other side's settings files in a copy of one side, in place of its own, and reads them there
/// again: a file or a link that no setting of the copy's own side names may lead a tool elsewhere.
/// `judged` are the files of the copy that a tool is given.
pub fn replace<S: Settings>(
    mut copy: Tree,
    own: &S,
    (other, others): (&Tree, &S),
    judged: &[String],
) -> Result<Replaced<S>, String> {
    for name in own.files().keys() {
        // Behind a link may stand the code that is judged, so the link goes and not what it leads to.
        let path = link_above(&copy.root, name).unwrap_or_else(|| copy.root.join(name));
        // A file at its place on main may have taken that of the settings file's folder.
        if path.symlink_metadata().is_ok() {
            std::fs::remove_file(&path).map_err(|why| format!("{name}: {why}"))?;
        }
    }
    // What stood in the folder of a script's name has no script below it to set up any more.
    let gone: Vec<&String> = judged
        .iter()
        .filter(|name| copy.root.join(name).is_file())
        .collect();
    let is_gone = |name: &String| {
        let mut above = Path::new(name).ancestors().skip(1);
        above.any(|above| gone.iter().any(|gone| Path::new(gone) == above))
    };
    for (name, file) in others.files().iter().filter(|(name, _)| !is_gone(name)) {
        make_way(&copy.root, name).map_err(|why| format!("{name}: {why}"))?;
        put(&copy.root, name, &file.text)?;
        copy.tracked.push(name.clone());
    }
    let is_there = |name: &String| copy.root.join(name).symlink_metadata().is_ok();
    copy.tracked.retain(is_there);
    copy.tracked.sort();
    copy.tracked.dedup();
    let there = S::read(&copy);
    let left = others.files().keys().any(is_gone).then(|| {
        let tracked = other.tracked.iter().filter(|name| !is_gone(name));
        S::read(&Tree {
            root: other.root.clone(),
            tracked: tracked.cloned().collect(),
            as_shell: HashSet::new(),
        })
    });
    let others = left.as_ref().unwrap_or(others);
    let (left, right) = (others.files(), there.files());
    let text = |files: &BTreeMap<String, File>, name: &str| files.get(name).map(|f| f.text.clone());
    let names: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
    let unlike = names
        .into_iter()
        .filter(|name| text(left, name) != text(right, name));
    let misled = S::TOOLS.iter().copied();
    Ok(Replaced {
        misled: misled
            .filter(|tool| !others.is_same(&there, *tool))
            .collect(),
        unlike: unlike.cloned().collect(),
        root: copy.root,
    })
}

/// The first link on the way to a file, the file itself left out.
fn link_above(root: &Path, name: &str) -> Option<PathBuf> {
    let mut path = root.to_path_buf();
    let mut above = Path::new(name).parent()?.iter().map(|folder| {
        path.push(folder);
        path.clone()
    });
    above.find(|path| path.is_symlink())
}

/// Clears a place in a copy for a file, and makes the folders above it.
fn make_way(root: &Path, name: &str) -> std::io::Result<()> {
    let mut path = root.to_path_buf();
    let folders = Path::new(name).parent().into_iter().flatten();
    for folder in folders {
        path.push(folder);
        match path.symlink_metadata() {
            Ok(there) if there.is_dir() => continue,
            Ok(_) => std::fs::remove_file(&path)?,
            Err(_) => {}
        }
        std::fs::create_dir(&path)?;
    }
    let path = root.join(name);
    if path.symlink_metadata().is_ok_and(|there| there.is_dir()) {
        std::fs::remove_dir_all(&path)?;
    }
    Ok(())
}
