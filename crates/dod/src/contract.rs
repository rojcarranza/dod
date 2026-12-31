//! Has cargo-semver-checks compare each library that a registry may take with main's copy of it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Instant;

use dod_core::Test;
use toml::{Table, Value};

use crate::needs::Library;
use crate::report::Listed;
use crate::runners::{Ran, Undone};
use crate::sides::{Tree, put};
use crate::toolchain::{Toolchain, find, text};

pub const TOOL: &str = "cargo-semver-checks";
/// The code it ends with for a library that breaks its contract.
const BREAKS: i32 = 100;

/// What one comparison showed.
enum Compared {
    Keeps,
    /// With what the tool found.
    Breaks(String),
    /// The tool cannot read main's copy.
    WithNothing,
}

pub struct Contract<'a> {
    program: Result<PathBuf, String>,
    toolchain: &'a Toolchain,
    tree: &'a Tree,
    /// `None` when main is not known.
    main: Option<&'a Tree>,
}

impl<'a> Contract<'a> {
    pub fn new(
        project: &Path,
        toolchain: &'a Toolchain,
        tree: &'a Tree,
        main: Option<&'a Tree>,
    ) -> Self {
        Self {
            program: find(project, TOOL),
            toolchain,
            tree,
            main,
        }
    }

    /// The program itself, since the project's own cargo configuration may give the name of a
    /// subcommand another meaning.
    fn command(&self) -> Result<Command, String> {
        let program = self.program.as_ref()?.to_string_lossy();
        let mut command = self.toolchain.cargo(&self.tree.root, &program);
        command
            .env("CARGO_TARGET_DIR", self.tree.target().join("contract"))
            .arg("semver-checks");
        Ok(command)
    }

    /// The version in a line such as `cargo-semver-checks 0.52.0`.
    pub fn version(&self) -> Result<String, String> {
        let out = started(self.command()?.arg("--version"))?;
        let printed = text(&out);
        match printed.split_whitespace().nth(1) {
            Some(version) if out.status.success() => Ok(version.into()),
            _ => Err(printed.trim().into()),
        }
    }

    /// Compares every library, and stops at none. `Err` comes with the log of one that the tool
    /// could not read.
    pub fn run(&self, libraries: &[Library]) -> (Result<Ran, Undone>, String) {
        let timer = Instant::now();
        let mut ran = Ran::none();
        let mut log = String::new();
        for library in libraries {
            let name = name(library);
            let compared = match self.compare(library) {
                Ok(compared) => compared,
                Err(why) => {
                    log.push_str(&why);
                    return (Err(None), log);
                }
            };
            let passed = !matches!(compared, Compared::Breaks(_));
            ran.tests.push((name.clone(), Test::new(passed, 0)));
            match compared {
                Compared::Keeps => {}
                Compared::Breaks(printed) => {
                    log.push_str(&printed);
                    ran.said.insert(name, printed);
                }
                Compared::WithNothing => ran.noted.push(unread(library)),
            }
        }
        ran.milliseconds = timer.elapsed().as_millis() as u64;
        (Ok(ran), log)
    }

    fn compare(&self, library: &Library) -> Result<Compared, String> {
        let main = self.main.ok_or("main was not found")?;
        if let Some(on_main) = &library.on_main {
            let out = self.start(library, (self.tree, &library.manifest), main)?;
            match out.status.code() {
                Some(0) => return Ok(Compared::Keeps),
                Some(BREAKS) => {
                    let printed = String::from_utf8_lossy(&out.stdout).into_owned();
                    return Ok(Compared::Breaks(printed));
                }
                // A main that the tool cannot read keeps no change from mending it.
                _ => {
                    let itself = self.start(library, (main, &on_main.manifest), main)?;
                    if itself.status.success() {
                        return Err(text(&out));
                    }
                }
            }
        }
        // Compared with itself, the library shows at least that the tool can read it.
        let out = self.start(library, (self.tree, &library.manifest), self.tree)?;
        match (out.status.success(), &library.on_main) {
            (true, None) => Ok(Compared::Keeps),
            (true, Some(_)) => Ok(Compared::WithNothing),
            (false, _) => Err(text(&out)),
        }
    }

    /// Compares the copy whose manifest is given with the one in `baseline`.
    fn start(
        &self,
        library: &Library,
        (tree, manifest): (&Tree, &str),
        baseline: &Tree,
    ) -> Result<Output, String> {
        let mut command = self.command()?;
        command
            .arg("--manifest-path")
            .arg(tree.root.join(manifest))
            .args(["--package", &library.name, "--baseline-root"])
            .arg(&baseline.root)
            .args(["--color", "never"]);
        // Between two releases a version stands still. The tool then reads the next one as the
        // smallest there is, and would refuse a mere addition too.
        let on_main = library.on_main.as_ref();
        if on_main.is_some_and(|main| main.version == library.version) {
            command.args(["--release-type", "minor"]);
        }
        started(&mut command)
    }
}

/// By its manifest and its own name, as other runners name a test by its file.
pub fn name(library: &Library) -> String {
    format!("{} {}", library.manifest, library.name)
}

fn unread(library: &Library) -> Listed {
    Listed {
        saw: format!(
            "{TOOL} cannot read main's {}, so nothing shows whether the change keeps its contract",
            library.name
        ),
        write: "see for yourself that its users lose nothing".into(),
    }
}

/// The libraries that no registry could take from main.
pub fn new_ones(libraries: &[Library]) -> Vec<Listed> {
    let new = libraries.iter().filter(|library| library.on_main.is_none());
    new.map(|library| Listed {
        saw: format!(
            "main has no library {} for a registry, so its contract starts with this change",
            library.name
        ),
        write: "see for yourself that it is no library of main's under a new name".into(),
    })
    .collect()
}

/// Takes out of a copy's manifests what allows cargo-semver-checks to pass over a break. Returns
/// what was taken out, for the report.
pub fn seal(tree: &Tree) -> Result<Vec<String>, String> {
    let mut dropped = Vec::new();
    for name in &tree.tracked {
        if name.rsplit('/').next() != Some("Cargo.toml") {
            continue;
        }
        // A manifest that is no TOML stays as it is, and cargo refuses it.
        let text = std::fs::read_to_string(tree.root.join(name)).unwrap_or_default();
        let Ok(mut table) = text.parse::<Table>() else {
            continue;
        };
        let mut is_out = false;
        for part in ["package", "workspace"] {
            let metadata = table
                .get_mut(part)
                .and_then(|part| part.get_mut("metadata"));
            let metadata = metadata.and_then(Value::as_table_mut);
            is_out |= metadata.is_some_and(|metadata| metadata.remove(TOOL).is_some());
        }
        if is_out {
            put(&tree.root, name, table.to_string())?;
            dropped.push(format!("{name} sets {TOOL}, which dod does not follow"));
        }
    }
    Ok(dropped)
}

fn started(command: &mut Command) -> Result<Output, String> {
    command
        .output()
        .map_err(|why| format!("{TOOL} did not start: {why}"))
}
