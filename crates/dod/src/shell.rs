//! What the checks of Shell code share: the programs they start, and the copies of the change that
//! hold main's settings.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use dod_core::Language;

use crate::check::Code;
use crate::languages;
use crate::shell_settings::{Settings, Tool};
use crate::sides::{Main, SHELL_MOVED, SHELL_UNDER_MAIN, Sides, Tree, put};
use crate::toolchain::{find, text};

/// Counts a letter as one, whatever its bytes. macOS has no `C.UTF-8`.
pub const LOCALE: &str = if cfg!(target_os = "macos") {
    "en_US.UTF-8"
} else {
    "C.UTF-8"
};

pub struct Shell {
    shfmt: Result<PathBuf, String>,
    shellcheck: Result<PathBuf, String>,
    /// A home folder with no settings in it.
    home: PathBuf,
    pub settings: Settings,
    /// `None` when there is no main to compare with.
    main: Option<OnMain>,
}

struct OnMain {
    settings: Settings,
    files: Vec<String>,
    /// The change with main's settings in place of its own.
    under_main: Option<Tree>,
    /// The same, with each script that moved at the place it has on main.
    moved: Option<Tree>,
    /// The name on main of each script that moved, by the one in the change.
    old_names: BTreeMap<String, String>,
}

/// Scripts to give a tool, each at its place in one copy.
pub struct Batch<'a> {
    pub root: &'a Path,
    /// The place, and then the name in the change.
    pub files: BTreeMap<String, String>,
    /// Every script in that copy, for a tool that follows one into another.
    pub beside: Vec<String>,
    /// Where else to look for a script that another one reads.
    pub sources: BTreeSet<String>,
}

impl Shell {
    /// Enough to read a script. `beside_main` adds what it takes to judge one.
    pub fn new(root: &Path, sides: &Sides) -> Result<Self, String> {
        let above = sides.above();
        // The nearest `.shellcheckrc` counts and no other, and `root` ends the search for an
        // `.editorconfig`. Without these two a file above the temporary folder could count.
        put(above, ".shellcheckrc", "")?;
        put(above, ".editorconfig", "root = true\n")?;
        let home = above.join("home");
        std::fs::create_dir_all(&home).map_err(|why| format!("no temporary folder: {why}"))?;
        Ok(Self {
            shfmt: find(root, "shfmt"),
            shellcheck: find(root, "shellcheck"),
            home,
            settings: Settings::read(&sides.change.tree),
            main: None,
        })
    }

    /// `files` are the scripts of the change.
    pub fn beside_main(mut self, sides: &Sides, files: &[String]) -> Result<Self, String> {
        if let Ok(main) = &sides.main {
            self.main = Some(OnMain::gather(sides, main, files, &self.settings)?);
        }
        Ok(self)
    }

    fn program(&self, tool: Tool) -> &Result<PathBuf, String> {
        match tool {
            Tool::Shfmt => &self.shfmt,
            Tool::Shellcheck => &self.shellcheck,
        }
    }

    /// Starts a tool with no setting from outside the project, so that one commit gets one verdict.
    pub fn command(&self, tool: Tool, at: &Path) -> Result<Command, String> {
        let mut command = Command::new(self.program(tool).as_ref()?);
        // Both read names and scripts as UTF-8 only where the locale says so.
        command
            .current_dir(at)
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.home)
            .env("LC_ALL", LOCALE)
            .env_remove("SHELLCHECK_OPTS")
            .env_remove("FORCE_COLOR")
            .stdin(Stdio::null());
        Ok(command)
    }

    /// The version a tool prints: `v3.15.0` for shfmt, and a line `version: 0.12.0` for shellcheck.
    pub fn version(&self, tool: Tool, at: &Path) -> Result<String, String> {
        let out = self
            .command(tool, at)?
            .arg("--version")
            .output()
            .map_err(|why| format!("it did not start: {why}"))?;
        let printed = text(&out);
        let version = match tool {
            Tool::Shfmt => printed.split_whitespace().next(),
            Tool::Shellcheck => printed
                .lines()
                .find_map(|line| line.strip_prefix("version: ")),
        };
        match version {
            Some(version) if out.status.success() => {
                let version = version.trim();
                Ok(version.strip_prefix('v').unwrap_or(version).into())
            }
            _ => Err(printed.trim().into()),
        }
    }
}

impl OnMain {
    fn gather(
        sides: &Sides,
        main: &Main,
        files: &[String],
        change: &Settings,
    ) -> Result<Self, String> {
        let settings = Settings::read(&main.side.tree);
        let old_names: BTreeMap<String, String> = main
            .renames
            .iter()
            .filter(|(_, new)| files.contains(new))
            .map(|(old, new)| (new.clone(), old.clone()))
            .collect();
        let tools = [Tool::Shfmt, Tool::Shellcheck];

        let under_main = if tools.iter().all(|tool| settings.is_same(change, *tool)) {
            None
        } else {
            let tree = sides.copy_of_change(SHELL_UNDER_MAIN)?;
            replace(&tree, change, &settings)?;
            Some(tree)
        };
        let differs = |(new, old): (&String, &String)| {
            tools
                .iter()
                .any(|tool| settings.may_differ(*tool, old, new))
        };
        let moved = if old_names.iter().any(differs) {
            let tree = sides.copy_of_change(SHELL_MOVED)?;
            for (new, old) in &old_names {
                make_way(&tree.root, old).map_err(|why| format!("{old}: {why}"))?;
                // One that cannot be read is left out, and the tool then says that it is missing.
                if let Ok(script) = std::fs::read(sides.change.tree.root.join(new)) {
                    put(&tree.root, old, script)?;
                }
            }
            replace(&tree, change, &settings)?;
            Some(tree)
        } else {
            None
        };
        Ok(Self {
            settings,
            files: languages::only(Language::Shell, &main.side.tree.files()),
            under_main,
            moved,
            old_names,
        })
    }
}

impl Code<'_, Shell> {
    /// The change as it is.
    pub fn own(&self) -> Batch<'_> {
        Batch::whole(&self.sides.change.tree.root, &self.files)
    }

    pub fn on_main<'a>(&'a self, main: &'a Main) -> Batch<'a> {
        let files = self.tools.main.as_ref().map(|main| &main.files[..]);
        Batch::whole(&main.side.tree.root, files.unwrap_or_default())
    }

    /// The scripts for which main's settings differ from the change's own, where main's count. A
    /// script that moved is judged by those it had on main, as its place there says.
    pub fn under_main(&self, tool: Tool) -> Vec<Batch<'_>> {
        let Some(main) = &self.tools.main else {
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
            && !main.settings.is_same(&self.tools.settings, tool)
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
            // A script may stand no more where the folder of one on main had to go.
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
}

/// The leading "./" keeps a name that starts with "-" from reading as an option.
pub fn named(place: &str) -> String {
    format!("./{place}")
}

fn folder(name: &str) -> String {
    named(name.rsplit_once('/').map_or("", |(folder, _)| folder))
}

/// Puts main's settings files in a copy, in place of the change's.
fn replace(tree: &Tree, change: &Settings, main: &Settings) -> Result<(), String> {
    for (name, _) in change.files() {
        let path = tree.root.join(name);
        // A script at its place on main may have taken that of the file's folder.
        if path.symlink_metadata().is_ok() {
            std::fs::remove_file(&path).map_err(|why| format!("{name}: {why}"))?;
        }
    }
    for (name, file) in main.files() {
        put(&tree.root, name, &file.text)?;
    }
    Ok(())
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
