//! The copies of the change that hold main's settings in place of its own, for a language whose
//! tools read their settings from the project's files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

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
    type Tool: Copy + 'static;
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
pub struct Settled<S> {
    pub change: S,
    /// `None` when there is no main to compare with.
    main: Option<OnMain<S>>,
}

struct OnMain<S> {
    settings: S,
    files: Vec<String>,
    /// The change with main's settings in place of its own.
    under_main: Option<Tree>,
    /// The same, with each file that moved at the place it has on main.
    moved: Option<Tree>,
    /// The name on main of each file that moved, by the one in the change.
    old_names: BTreeMap<String, String>,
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

    /// The files of the language that main tracks, by the names they have there.
    pub fn files_on_main(&self) -> &[String] {
        self.main.as_ref().map_or(&[], |main| &main.files)
    }

    pub fn settings_on_main(&self) -> Option<&S> {
        self.main.as_ref().map(|main| &main.settings)
    }

    /// Gives the copies main's own text of each file that is only laid out anew, so that main's
    /// settings judge the code of it and not the layout.
    fn lay_back(&self, sides: &Sides, relaid: &BTreeSet<String>) -> Result<(), String> {
        let (Some(on_main), Ok(main)) = (&self.main, &sides.main) else {
            return Ok(());
        };
        for name in relaid {
            let old = on_main.old_names.get(name);
            let text = std::fs::read(main.side.tree.root.join(old.unwrap_or(name)))
                .map_err(|why| format!("{name}: {why}"))?;
            // The change may hold a file of its own at the old name, so only the copy that moves
            // each one back takes the text there.
            let places = [
                on_main.under_main.as_ref().map(|tree| (tree, name)),
                on_main.moved.as_ref().zip(old),
            ];
            for (tree, place) in places.into_iter().flatten() {
                let path = tree.root.join(place);
                // Through a link it would reach another file. ruff asks whether a script may be
                // started, so the file itself stays.
                if path.symlink_metadata().is_ok_and(|there| there.is_file()) {
                    std::fs::write(path, &text).map_err(|why| format!("{place}: {why}"))?;
                }
            }
        }
        Ok(())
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
            replace(&tree, change, &settings)?;
            Some(tree)
        };
        let differs = |(new, old): (&String, &String)| {
            S::TOOLS
                .iter()
                .any(|tool| settings.may_differ(*tool, old, new))
        };
        let moved = if old_names.iter().any(differs) {
            let tree = sides.copy_of_change(&format!("{}-moved", S::NAME))?;
            for (new, old) in &old_names {
                make_way(&tree.root, old).map_err(|why| format!("{old}: {why}"))?;
                // One that cannot be read is left out, and the tool then says that it is missing.
                let (from, to) = (sides.change.tree.root.join(new), tree.root.join(old));
                if let Ok(text) = std::fs::read(&from) {
                    put(&tree.root, old, text)?;
                    // ruff asks whether a script may be started.
                    std::fs::metadata(from)
                        .and_then(|there| std::fs::set_permissions(to, there.permissions()))
                        .map_err(|why| format!("{old}: {why}"))?;
                }
            }
            replace(&tree, change, &settings)?;
            Some(tree)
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
        Batch::whole(&main.side.tree.root, self.tools.settled().files_on_main())
    }

    /// The files for which main's settings differ from the change's own, where main's count. A
    /// file that moved is judged by those it had on main, as its place there says.
    pub fn under_main(&self, tool: <T::Of as Settings>::Tool) -> Vec<Batch<'_>> {
        let settled = self.tools.settled();
        let Some(main) = &settled.main else {
            return Vec::new();
        };
        let old_name = |name: &String| {
            let old = main.old_names.get(name)?;
            main.settings.may_differ(tool, old, name).then_some(old)
        };
        let (moved, stayed): (Vec<_>, Vec<_>) =
            self.files.iter().partition(|name| old_name(name).is_some());
        let mut batches = Vec::new();
        if let Some(tree) = &main.under_main
            && !main.settings.is_same(&settled.change, tool)
            && !stayed.is_empty()
        {
            let same = stayed.into_iter().map(|name| (name.clone(), name.clone()));
            batches.push(Batch {
                files: same.collect(),
                ..Batch::whole(&tree.root, &self.files)
            });
        }
        if let Some(tree) = &main.moved
            && !moved.is_empty()
        {
            let places = moved.iter().filter_map(|new| Some((old_name(new)?, *new)));
            let files: BTreeMap<String, String> = places
                .map(|(old, new)| (old.clone(), new.clone()))
                .collect();
            // A file may stand no more where the folder of one on main had to go.
            let still = self.files.iter().filter(|name| {
                let path = tree.root.join(name);
                !files.contains_key(*name) && path.is_file()
            });
            batches.push(Batch {
                root: &tree.root,
                beside: files.keys().chain(still).cloned().collect(),
                sources: moved.iter().map(|new| folder(new)).collect(),
                files,
            });
        }
        batches
    }

    /// The same for a formatter, without the files that hold only main's code.
    pub fn to_format_under_main(&self, tool: <T::Of as Settings>::Tool) -> Vec<Batch<'_>> {
        let mut batches = self.under_main(tool);
        for batch in &mut batches {
            batch.files.retain(|_, name| !self.is_relaid(name));
        }
        batches.retain(|batch| !batch.files.is_empty());
        batches
    }

    /// Notes which files hold only main's code, and has main's settings judge it as main lays it out.
    pub fn lay_back(&mut self, relaid: BTreeSet<String>) -> Result<(), String> {
        self.tools.settled().lay_back(self.sides, &relaid)?;
        self.relaid = relaid;
        Ok(())
    }
}

impl<'a> Batch<'a> {
    pub fn whole(root: &'a Path, files: &[String]) -> Self {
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

/// Puts main's settings files in a copy, in place of the change's.
fn replace<S: Settings>(tree: &Tree, change: &S, main: &S) -> Result<(), String> {
    for name in change.files().keys() {
        let path = tree.root.join(name);
        // A file at its place on main may have taken that of the settings file's folder.
        if path.symlink_metadata().is_ok() {
            std::fs::remove_file(&path).map_err(|why| format!("{name}: {why}"))?;
        }
    }
    for (name, file) in main.files() {
        put(&tree.root, name, &file.text)?;
    }
    Ok(())
}

/// Makes a folder that holds nothing but these settings, each at its place, and `more` at the end of
/// each file, where it counts before what stands above it.
pub fn only_settings<'f>(
    root: &Path,
    files: impl IntoIterator<Item = (&'f String, &'f File)>,
    more: &str,
) -> Result<(), String> {
    std::fs::create_dir(root).map_err(|why| format!("no temporary folder: {why}"))?;
    for (name, file) in files {
        place(root, name, &[&file.text, more.as_bytes()].concat())?;
    }
    Ok(())
}

/// Puts a file in a copy, whatever stands in its way there.
pub fn place(root: &Path, name: &str, text: &[u8]) -> Result<(), String> {
    make_way(root, name).map_err(|why| format!("{name}: {why}"))?;
    put(root, name, text)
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
