//! What a project's own files say to clippy and rustfmt, on each side: `clippy.toml`,
//! `rustfmt.toml`, the `[lints]` of each manifest and the strict flags in cargo's configuration.

use std::collections::BTreeMap;
use std::path::Path;

use toml::{Table, Value};

use crate::build_settings::Profiles;
use crate::cargo_config::Sealed;
use crate::levels::Levels;
use crate::report::Listed;
use crate::sides::{Tree, put};
use crate::toml_text::table;

const CLIPPY: [&str; 2] = ["clippy.toml", ".clippy.toml"];
pub const RUSTFMT: [&str; 2] = ["rustfmt.toml", ".rustfmt.toml"];
const MANIFEST: &str = "Cargo.toml";
/// The standard's limit on a function's lines, and clippy's own default.
pub const FUNCTION_LINES: i64 = 100;
/// rustfmt's own default.
const LINE_WIDTH: i64 = 100;

/// What one manifest says about lints.
struct Manifest {
    is_package: bool,
    is_workspace: bool,
    /// Where `package.workspace` says the workspace is. Cargo looks in the folders above without.
    workspace: Option<String>,
    lints: Option<Value>,
    workspace_lints: Option<Value>,
    profiles: Option<Table>,
}

/// A settings file: the name that Git tracks, which macOS may take for the one that the tool opens,
/// and what the file holds.
struct File {
    name: String,
    text: String,
}

pub struct Settings {
    /// Each settings file by the path from the root that the tool opens.
    files: BTreeMap<String, File>,
    manifests: BTreeMap<String, Manifest>,
    /// Flags in cargo's configuration that turn lints on.
    strict: Vec<String>,
    dropped: Vec<String>,
}

/// Main's settings, as they stand for the files of the change.
pub struct Mains {
    files: BTreeMap<String, String>,
    /// The lint table of each package of the change, with nothing left to inherit.
    lints: BTreeMap<String, Option<Value>>,
    pub strict: Vec<String>,
}

fn is(name: &str, any: &[&str]) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name);
    any.contains(&file)
}

fn of<'a, T>(
    files: &'a BTreeMap<String, T>,
    names: &'a [&str],
) -> impl Iterator<Item = (&'a String, &'a T)> {
    files.iter().filter(|(name, _)| is(name, names))
}

/// The folders that hold a file, from its own up to the root, which is empty.
fn folders(name: &str) -> impl Iterator<Item = &str> {
    Path::new(name).ancestors().skip(1).filter_map(Path::to_str)
}

/// A name from the root, for one that is written from a folder.
pub fn within(folder: &str, name: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(name.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

impl Settings {
    pub fn read(tree: &Tree, sealed: Sealed) -> Self {
        let mut settings = Self {
            files: BTreeMap::new(),
            manifests: BTreeMap::new(),
            strict: sealed.strict,
            dropped: sealed.dropped,
        };
        // A file the tool cannot read either stops the tool, which then says so.
        let read = |name: &str| std::fs::read_to_string(tree.root.join(name)).ok();
        for (path, name) in tree.opened(&[CLIPPY, RUSTFMT].concat()) {
            if let Some(text) = read(&name) {
                settings.files.insert(path, File { name, text });
            }
        }
        for name in tree.tracked.iter().filter(|name| is(name, &[MANIFEST])) {
            if let Some(Ok(table)) = read(name).map(|text| text.parse::<Table>()) {
                let (package, workspace) = (table.get("package"), table.get("workspace"));
                let manifest = Manifest {
                    is_package: package.is_some(),
                    is_workspace: workspace.is_some(),
                    workspace: package
                        .and_then(|package| package.get("workspace")?.as_str())
                        .map(String::from),
                    lints: table.get("lints").cloned(),
                    workspace_lints: workspace.and_then(|w| w.get("lints")).cloned(),
                    profiles: table.get("profile").and_then(Value::as_table).cloned(),
                };
                settings.manifests.insert(name.clone(), manifest);
            }
        }
        settings
    }

    pub fn profiles(&self) -> impl Iterator<Item = Profiles> {
        let manifests = self.manifests.iter();
        manifests.filter_map(|(name, manifest)| Some((name.clone(), manifest.profiles.clone()?)))
    }

    /// The manifest whose `[workspace.lints]` this one asks for, if it asks.
    fn shared(&self, name: &str) -> Option<String> {
        let manifest = self.manifests.get(name)?;
        let follows = manifest.lints.as_ref()?.get("workspace")?.as_bool()?;
        if !follows {
            return None;
        }
        if let Some(workspace) = &manifest.workspace {
            let folder = folders(name).next().unwrap_or_default();
            return Some(within(&within(folder, workspace), MANIFEST));
        }
        folders(name)
            .map(|folder| within(folder, MANIFEST))
            .find(|root| self.manifests.get(root).is_some_and(|m| m.is_workspace))
    }

    /// The lint table that counts for a package, its workspace's when it asks for that.
    fn lints(&self, name: &str) -> Option<&Value> {
        match self.shared(name) {
            Some(root) => self.manifests.get(&root)?.workspace_lints.as_ref(),
            None => self.manifests.get(name)?.lints.as_ref(),
        }
    }

    /// Main's settings, `self`, put where the change's files are.
    pub fn for_change(&self, change: &Self, renames: &BTreeMap<String, String>) -> Mains {
        let mut files = BTreeMap::new();
        for (name, File { text, .. }) in &self.files {
            // A file main's own tool cannot read sets nothing, and would keep a repair out.
            if text.parse::<Table>().is_err() {
                continue;
            }
            files.insert(name.clone(), text.clone());
            // A package that moved takes its settings with it. The old place keeps them too, so
            // that moving a manifest away frees nothing that stays.
            let moved = folders(name).find_map(|folder| {
                let to = renames.get(&within(folder, MANIFEST))?;
                let rest = name[folder.len()..].trim_start_matches('/');
                Some(within(folders(to).next()?, rest))
            });
            if let Some(moved) = moved {
                files.insert(moved, text.clone());
            }
        }
        let on_main = |name: &str| -> Option<String> {
            if self.manifests.contains_key(name) {
                return Some(name.into());
            }
            let (old, _) = renames.iter().find(|(_, new)| *new == name)?;
            self.manifests.contains_key(old).then(|| old.clone())
        };
        // Main says nothing about a new package, so clippy's own levels count there, or main's
        // for the workspace whose lints it asks for.
        let lints = |name: &str| match on_main(name) {
            Some(name) => self.lints(&name).cloned(),
            None => {
                let root = on_main(&change.shared(name)?)?;
                self.manifests.get(&root)?.workspace_lints.clone()
            }
        };
        Mains {
            files,
            lints: change
                .manifests
                .iter()
                .filter(|(_, manifest)| manifest.is_package)
                .map(|(name, _)| (name.clone(), lints(name)))
                .collect(),
            strict: self.strict.clone(),
        }
    }

    /// Every setting that turns off what clippy reports by itself, or may do so.
    pub fn looser_lints(&self, levels: &Levels) -> Vec<Listed> {
        /// These add findings, whatever they hold.
        const STRICTER: [&str; 5] = [
            "await-holding-invalid-types",
            "disallowed-fields",
            "disallowed-macros",
            "disallowed-methods",
            "disallowed-types",
        ];
        let mut looser = Vec::new();
        for (name, manifest) in &self.manifests {
            for (table, place) in [
                (&manifest.lints, "[lints]"),
                (&manifest.workspace_lints, "[workspace.lints]"),
            ] {
                let allowed = table.iter().flat_map(allowed);
                looser.extend(
                    allowed
                        .filter(|lint| levels.loosens(lint))
                        .map(|lint| format!("{name} allows {lint} under {place}")),
                );
            }
        }
        for (_, File { name, text }) in of(&self.files, &CLIPPY) {
            for (key, value) in text.parse::<Table>().unwrap_or_default() {
                let key = key.replace('_', "-");
                if STRICTER.contains(&key.as_str())
                    || (key == "avoid-breaking-exported-api" && value.as_bool() == Some(false))
                {
                    continue;
                }
                match (key.as_str(), value.as_integer()) {
                    ("too-many-lines-threshold", Some(lines)) if lines <= FUNCTION_LINES => {}
                    ("too-many-lines-threshold", _) => looser.push(format!(
                        "{name} sets {key} = {value}, over the standard's {FUNCTION_LINES}"
                    )),
                    _ => looser.push(format!(
                        "{name} sets {key} = {value}, which may be looser than clippy's own"
                    )),
                }
            }
        }
        looser.extend(self.dropped.iter().cloned());
        looser.into_iter().map(listed).collect()
    }

    /// Every setting that changes how rustfmt lays code out, apart from those dod sets itself.
    pub fn looser_formats(&self) -> Vec<Listed> {
        let mut looser = Vec::new();
        for (_, File { name, text }) in of(&self.files, &RUSTFMT) {
            for (key, value) in text.parse::<Table>().unwrap_or_default() {
                let narrow = value.as_integer().is_some_and(|width| width <= LINE_WIDTH);
                match key.as_str() {
                    "edition" | "style_edition" | "disable_all_formatting" => {}
                    "max_width" if narrow => {}
                    _ => looser.push(format!(
                        "{name} sets {key} = {value}, which may be looser than rustfmt's own"
                    )),
                }
            }
        }
        looser.into_iter().map(listed).collect()
    }
}

pub fn listed(saw: String) -> Listed {
    Listed {
        saw,
        write: "take that setting out once the code passes without it".into(),
    }
}

impl Mains {
    pub fn lint_as(&self, change: &Settings) -> bool {
        // Flags come in pairs, a level and a lint.
        let held = |flag: &[String]| change.strict.chunks(2).any(|other| other == flag);
        self.is_same(change, &CLIPPY)
            && self
                .lints
                .iter()
                .all(|(name, lints)| lints.as_ref() == change.lints(name))
            && self.strict.chunks(2).all(held)
    }

    pub fn format_as(&self, change: &Settings) -> bool {
        self.is_same(change, &RUSTFMT)
    }

    fn is_same(&self, change: &Settings, names: &[&str]) -> bool {
        let changes = of(&change.files, names).map(|(path, file)| (path, &file.text));
        of(&self.files, names).eq(changes)
    }

    /// Puts these in the place of the change's own, in a copy of the change.
    pub fn put(&self, root: &Path, change: &Settings) -> Result<(), String> {
        for name in change.files.keys() {
            std::fs::remove_file(root.join(name)).map_err(|why| format!("{name}: {why}"))?;
        }
        for (name, text) in &self.files {
            put(root, name, text)?;
        }
        for (name, lints) in &self.lints {
            if lints.as_ref() == change.lints(name) {
                continue;
            }
            let text = std::fs::read_to_string(root.join(name));
            let mut table = text
                .map_err(|why| why.to_string())
                .and_then(|text| table(&text))
                .map_err(|why| format!("{name}: {why}"))?;
            match lints {
                Some(lints) => table.insert("lints".into(), lints.clone()),
                None => table.remove("lints"),
            };
            put(root, name, table.to_string())?;
        }
        Ok(())
    }
}

/// The lints a `[lints]` table allows, under the names clippy prints. `[lints.rustdoc]` and
/// `[lints.cargo]` set nothing that clippy reports.
fn allowed(table: &Value) -> Vec<String> {
    let mut names = Vec::new();
    for (tool, prefix) in [("rust", ""), ("clippy", "clippy::")] {
        let Some(Value::Table(lints)) = table.get(tool) else {
            continue;
        };
        for (lint, set) in lints {
            let level = set.get("level").unwrap_or(set);
            if level.as_str() == Some("allow") {
                names.push(format!("{prefix}{lint}"));
            }
        }
    }
    names
}
