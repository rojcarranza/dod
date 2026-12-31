//! What every Python that the tests start takes in before anything else: a folder of dod's on its
//! search path. It says which files of the project ran from outside the copy, and has coverage.py
//! note the lines.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use dod_core::Language;
use serde_json::json;

use crate::languages;
use crate::python::import_folder;
use crate::sides::Tree;

const START: &str = include_str!("python_start.py");
const PLUGIN: &str = include_str!("pytest_plugin.py");
/// The settings of coverage.py, in place of the project's. No setting of it takes out a line or a
/// file, and each process notes its own. A warning would land in what a program of the project
/// prints.
const COVERAGE: &str = "\
[run]
parallel = true
data_file = @folder@/lines/ran
include = @copy@/*
concurrency = multiprocessing,thread
sigterm = true
patch = _exit, execv, fork
disable_warnings = no-data-collected, no-ctracer, no-sysmon, already-imported, module-not-measured
";

/// The folder, once it holds all of that.
pub struct Watch {
    folder: PathBuf,
}

impl Watch {
    /// `packages` is where coverage.py stands, for a Python that does not have it.
    pub fn new(project: &Path, tree: &Tree, packages: Option<&Path>) -> Result<Self, String> {
        let folder = tree.target().join("python");
        let project = project.canonicalize().map_err(failed)?;
        let told = json!({
            "places": [tree.root, project],
            "tracked": tree.tracked,
            "modules": modules(tree),
            "coverage": packages.into_iter().collect::<Vec<_>>(),
        });
        let settings = COVERAGE
            .replace("@folder@", &folder.to_string_lossy())
            .replace("@copy@", &tree.root.to_string_lossy());
        for name in ["outside", "lines"] {
            std::fs::create_dir_all(folder.join(name)).map_err(failed)?;
        }
        for (name, text) in [
            ("sitecustomize.py", START),
            ("dod_pytest.py", PLUGIN),
            ("told.json", &told.to_string()),
            ("coverage.ini", &settings),
        ] {
            std::fs::write(folder.join(name), text).map_err(failed)?;
        }
        Ok(Self { folder })
    }

    /// Has every Python that a program starts, itself or through others, take the folder in.
    pub fn start(&self, command: &mut Command) {
        command.env("PYTHONPATH", &self.folder);
    }

    /// The same, for one that is to note the lines too. The project's own search path stays, which
    /// a test of another language may need.
    pub fn follow(&self, command: &mut Command) {
        let own = std::env::var_os("PYTHONPATH").unwrap_or_default();
        let paths = std::env::split_paths(&own).filter(|path| !path.as_os_str().is_empty());
        let paths = [self.folder.clone()].into_iter().chain(paths);
        // Only a path with a `:` in it cannot be joined, and dod's folder has none.
        let paths = std::env::join_paths(paths).unwrap_or_else(|_| self.folder.clone().into());
        command.env("PYTHONPATH", paths);
        self.note(command);
    }

    /// Has it note the lines, once it takes the folder in.
    pub fn note(&self, command: &mut Command) {
        command.env("COVERAGE_PROCESS_START", self.folder.join("coverage.ini"));
    }

    pub fn lines(&self) -> PathBuf {
        self.folder.join("lines")
    }

    /// Forgets what ran from outside the copy before.
    pub fn forget(&self) -> Result<(), String> {
        let outside = self.folder.join("outside");
        std::fs::remove_dir_all(&outside)
            .and_then(|()| std::fs::create_dir(&outside))
            .map_err(failed)
    }

    /// The files of the project that ran from outside the copy, each with the path that it had.
    pub fn outside(&self) -> Result<BTreeMap<String, String>, String> {
        let mut outside = BTreeMap::new();
        for file in std::fs::read_dir(self.folder.join("outside")).map_err(failed)? {
            let path = file.map_err(failed)?.path();
            let text = std::fs::read_to_string(path).map_err(failed)?;
            for line in text.lines() {
                let (name, path): (String, String) =
                    serde_json::from_str(line).map_err(|why| why.to_string())?;
                outside.insert(name, path);
            }
        }
        Ok(outside)
    }
}

fn failed(why: std::io::Error) -> String {
    format!("no temporary folder: {why}")
}

/// Each file of the project by the path that Python imports it from. One in no package goes by its
/// name alone only where a project keeps its modules, since `conftest.py` says little.
fn modules(tree: &Tree) -> BTreeMap<String, String> {
    let files = languages::only(Language::Python, &tree.files()).into_iter();
    // With an `__init__.py` of its own, `src` is a part of each name.
    let is_source = import_folder(&tree.root, "src/a.py") == "src";
    let modules = files.flat_map(|file| {
        let folder = import_folder(&tree.root, &file);
        let below = file.strip_prefix(folder).unwrap_or(&file);
        let below = below.trim_start_matches('/').to_string();
        let is_named = below.contains('/') || ["", "src"].contains(&folder);
        // A folder is a package without an `__init__.py` too, `src` as well, so a file may go by its
        // whole path, from the root and from `src`.
        let in_source = file.strip_prefix("src/").filter(|_| is_source);
        let whole = [Some(file.clone()), in_source.map(str::to_string)];
        let names = [is_named.then_some(below)].into_iter().chain(whole);
        names
            .flatten()
            .map(|name| (name, file.clone()))
            .collect::<Vec<_>>()
    });
    modules.collect()
}
