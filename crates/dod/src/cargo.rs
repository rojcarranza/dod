//! Runs `cargo check` and clippy on a copy of the project, and reads what they print as JSON.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use dod_core::{Finding, ToolRun, is_rust};
use serde::Deserialize;

use crate::lint::Found;
use crate::sides::Tree;
use crate::toolchain::{Toolchain, text};

pub struct Ran {
    /// `Findings` for a failed build. Lints are in `found`, and fail no build.
    pub run: ToolRun,
    pub found: Vec<Found>,
    /// The compiler's own errors.
    pub errors: Vec<Found>,
    /// The tracked Rust files that a build read.
    pub read: BTreeSet<String>,
    pub log: String,
}

#[derive(Clone, Copy)]
pub enum Tool<'a> {
    Check,
    /// With the flags that turn on more lints.
    Clippy(&'a [String]),
    /// Builds the programs, to run them.
    Build,
}

#[derive(Deserialize)]
struct Metadata {
    workspace_root: PathBuf,
    packages: Vec<Package>,
}

#[derive(Deserialize)]
pub struct Package {
    pub name: String,
    pub manifest_path: PathBuf,
    pub version: String,
    targets: Vec<Target>,
    /// The registries that may take it, or `None` for any.
    publish: Option<Vec<String>>,
}

impl Package {
    pub fn has_program(&self) -> bool {
        self.targets.iter().any(Target::is_program)
    }

    pub fn has_library(&self) -> bool {
        const OTHER: [&str; 3] = ["dylib", "cdylib", "staticlib"];
        self.may_have_examples() || self.is_any(&OTHER)
    }

    /// Whether it has a library that Rust code can use, whose documentation cargo tests.
    pub fn may_have_examples(&self) -> bool {
        self.is_any(&["lib", "rlib", "proc-macro"])
    }

    fn is_any(&self, kinds: &[&str]) -> bool {
        let mut own = self.targets.iter().flat_map(|target| &target.kind);
        own.any(|kind| kinds.contains(&kind.as_str()))
    }

    pub fn is_published(&self) -> bool {
        self.publish
            .as_ref()
            .is_none_or(|registries| !registries.is_empty())
    }
}

/// One line of cargo's output, which is of one of several kinds.
#[derive(Deserialize)]
struct Line {
    /// The program that was built, on the line of a program alone.
    executable: Option<PathBuf>,
    message: Option<Message>,
    target: Option<Target>,
    #[serde(default)]
    filenames: Vec<PathBuf>,
    /// What a build script sets for the compiler.
    #[serde(default)]
    env: Vec<(String, String)>,
    /// On the last line alone.
    success: Option<bool>,
}

#[derive(Deserialize)]
pub struct Target {
    src_path: PathBuf,
    name: String,
    kind: Vec<String>,
}

impl Target {
    fn is_program(&self) -> bool {
        self.kind.iter().any(|kind| kind == "bin")
    }
}

#[derive(Deserialize)]
struct Message {
    message: String,
    level: String,
    code: Option<Code>,
    spans: Vec<Span>,
    rendered: Option<String>,
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Clone, Deserialize)]
struct Span {
    file_name: String,
    byte_start: usize,
    byte_end: usize,
    line_start: usize,
    column_start: usize,
    is_primary: bool,
    text: Vec<Text>,
    expansion: Option<Box<Expansion>>,
}

#[derive(Clone, Deserialize)]
struct Text {
    text: String,
}

#[derive(Clone, Deserialize)]
struct Expansion {
    span: Span,
}

pub fn only_rust(names: impl IntoIterator<Item = String>) -> Vec<String> {
    names.into_iter().filter(|name| is_rust(name)).collect()
}

/// Runs the tool on every workspace of a copy, and never stops at the first that fails.
pub fn run(toolchain: &Toolchain, tree: &Tree, tool: Tool) -> Ran {
    let mut ran = Ran {
        run: ToolRun::Clean,
        found: Vec::new(),
        errors: Vec::new(),
        read: BTreeSet::new(),
        log: String::new(),
    };
    let (workspaces, failed) = workspaces(toolchain, tree);
    if !failed.is_empty() || workspaces.is_empty() {
        ran.run = ToolRun::Unavailable;
        ran.log = failed;
        if workspaces.is_empty() && ran.log.is_empty() {
            ran.log = "no tracked Cargo.toml builds the Rust files".into();
        }
    }
    let mut seen = HashSet::new();
    for (number, workspace) in workspaces.into_keys().enumerate() {
        match start(toolchain, tree, number, &workspace, tool) {
            Ok(out) => {
                read(&out, tree, &workspace, &mut ran, &mut seen);
                if let Tool::Clippy(_) = tool {
                    misled(&out, &mut ran);
                }
            }
            Err(why) => {
                ran.run = ToolRun::Unavailable;
                ran.log.push_str(&format!("cargo did not start: {why}\n"));
            }
        }
    }
    // Cargo builds packages beside each other, and reports them as they finish.
    let place = |found: &Found| {
        let Finding { check, file, .. } = &found.finding;
        (file.clone(), found.at, check.clone())
    };
    ran.found.sort_by_cached_key(place);
    ran.errors.sort_by_cached_key(place);
    ran
}

/// The folder and the packages of each workspace, so that a manifest outside the first one is built
/// too. What could not be read is in the text beside them.
pub fn workspaces(toolchain: &Toolchain, tree: &Tree) -> (BTreeMap<PathBuf, Vec<Package>>, String) {
    let mut manifests: Vec<PathBuf> = Vec::new();
    let mut failed = String::new();
    for (path, name) in tree.opened(&["Cargo.toml"]) {
        if path == name {
            manifests.push(tree.root.join(path));
        } else {
            // Nothing else in dod takes a `cargo.toml` for a manifest, so its lints and its version
            // would go unread.
            failed.push_str(&format!(
                "{name} has to be named Cargo.toml, since cargo finds it on macOS alone\n"
            ));
        }
    }
    manifests.sort_by_key(|path| path.components().count());
    let mut covered = BTreeSet::new();
    let mut roots = BTreeMap::new();
    for manifest in manifests {
        if covered.contains(&manifest) {
            continue;
        }
        let folder = manifest.parent().unwrap_or(&tree.root);
        let out = toolchain
            .cargo(folder, "cargo")
            .args(["metadata", "--no-deps", "--format-version", "1"])
            .output();
        let read = match &out {
            Ok(out) if out.status.success() => {
                serde_json::from_slice::<Metadata>(&out.stdout).map_err(|why| why.to_string())
            }
            Ok(out) => Err(text(out)),
            Err(why) => Err(format!("cargo did not start: {why}\n")),
        };
        match read {
            Ok(read) => {
                covered.insert(read.workspace_root.join("Cargo.toml"));
                covered.extend(read.packages.iter().map(|p| p.manifest_path.clone()));
                roots.insert(read.workspace_root, read.packages);
            }
            Err(why) => failed.push_str(&why),
        }
    }
    (roots, failed)
}

/// Every package of a copy, and what cargo said of the manifests that it could not read.
pub fn packages(toolchain: &Toolchain, tree: &Tree) -> (Vec<Package>, String) {
    let (workspaces, failed) = workspaces(toolchain, tree);
    (workspaces.into_values().flatten().collect(), failed)
}

/// Has cargo build in this workspace's own folder, with the versions of its `Cargo.lock`.
pub fn place(command: &mut Command, tree: &Tree, number: usize, workspace: &Path) {
    // Two workspaces may each hold a package of one name, which cargo would take for one.
    let target = tree.target().join(number.to_string());
    command
        .env("CARGO_TARGET_DIR", &target)
        // The project may name a folder of its own for what is not the end result.
        .env("CARGO_BUILD_BUILD_DIR", &target);
    if workspace.join("Cargo.lock").is_file() {
        command.arg("--locked");
    }
}

fn start(
    toolchain: &Toolchain,
    tree: &Tree,
    number: usize,
    workspace: &Path,
    tool: Tool,
) -> std::io::Result<Output> {
    let mut command = match tool {
        Tool::Check => {
            let mut command = toolchain.cargo(workspace, "cargo");
            command.args(["check", "--all-targets"]);
            command
        }
        Tool::Build => {
            let mut command = toolchain.cargo(workspace, "cargo");
            command.args(["build", "--bins"]);
            command
        }
        // `cargo clippy` would run an alias of that name from the project's configuration.
        Tool::Clippy(_) => {
            let mut command = toolchain.cargo(workspace, "cargo-clippy");
            command.args(["clippy", "--all-targets"]);
            command
        }
    };
    command.args(["--workspace", "--message-format=json"]);
    place(&mut command, tree, number, workspace);
    if let Tool::Clippy(strict) = tool {
        // A lint that is denied would stop the packages that need the one it stands in. The last
        // flag wins, so a `[lints]` table that allows `warnings` does not turn everything off,
        // and none turns off the count of a function's lines.
        command
            .args(["--", "--cap-lints", "warn", "-W", "warnings"])
            .args(strict)
            .args(["-W", "clippy::too_many_lines"]);
    }
    command.output()
}

/// A program of a package, and the file that was built of it. One that needs a feature which is
/// off by default is not built.
pub struct Program {
    pub name: String,
    /// The version of its package, and the manifest that names it.
    pub version: String,
    pub manifest: String,
    pub built: Option<PathBuf>,
}

/// Builds the programs of every workspace of a copy, or gives cargo's output when one fails.
pub fn programs(toolchain: &Toolchain, tree: &Tree) -> Result<Vec<Program>, String> {
    let (workspaces, failed) = workspaces(toolchain, tree);
    if !failed.is_empty() {
        return Err(failed);
    }
    let mut programs = Vec::new();
    for (number, (workspace, packages)) in workspaces.into_iter().enumerate() {
        if !packages.iter().any(Package::has_program) {
            continue;
        }
        let out = start(toolchain, tree, number, &workspace, Tool::Build)
            .map_err(|why| format!("cargo did not start: {why}"))?;
        if !out.status.success() {
            return Err(errors(&out));
        }
        let built: BTreeMap<(String, PathBuf), PathBuf> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str::<Line>(line).ok())
            .filter_map(|line| {
                let target = line.target?;
                Some(((target.name, target.src_path), line.executable?))
            })
            .collect();
        for package in &packages {
            let manifest = named(&package.manifest_path.to_string_lossy(), &workspace, tree);
            let of_package = package.targets.iter().filter(|target| target.is_program());
            programs.extend(of_package.map(|target| {
                Program {
                    name: target.name.clone(),
                    version: package.version.clone(),
                    manifest: manifest.clone(),
                    built: built
                        .get(&(target.name.clone(), target.src_path.clone()))
                        .cloned(),
                }
            }));
        }
    }
    Ok(programs)
}

/// What the compiler says of a build that failed, or cargo where the compiler never ran.
fn errors(out: &Output) -> String {
    let shown: String = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Line>(line).ok()?.message)
        .filter(|message| message.level.starts_with("error"))
        .filter_map(|message| message.rendered)
        .collect();
    let said = String::from_utf8_lossy(&out.stderr);
    if shown.is_empty() { said.into() } else { shown }
}

/// Reads one workspace's output. `seen` holds the findings so far, since a file is built once for
/// the library and once for its tests.
fn read(
    out: &Output,
    tree: &Tree,
    workspace: &Path,
    ran: &mut Ran,
    seen: &mut HashSet<(String, String, (usize, usize))>,
) {
    let mut built = None;
    let mut failed = String::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Ok(line) = serde_json::from_str::<Line>(line) else {
            continue;
        };
        built = line.success.or(built);
        if let (Some(source), false) = (&line.target, line.filenames.is_empty()) {
            let mut files = sources(&line.filenames);
            files.push(source.src_path.clone());
            for file in files {
                if let Ok(name) = plain(&workspace.join(file)).strip_prefix(&tree.root) {
                    ran.read.insert(name.to_string_lossy().into_owned());
                }
            }
        }
        let Some(message) = line.message else {
            continue;
        };
        let is_error = message.level.starts_with("error");
        let span = message.spans.iter().find(|span| span.is_primary);
        // A line that only counts the ones before it has neither.
        if !is_error && message.level != "warning" || message.code.is_none() && span.is_none() {
            continue;
        }
        let span = span.map(|span| outermost(span, workspace, tree));
        let is_named = message.code.is_some();
        let words = message.message;
        let check = message.code.map_or_else(|| words.clone(), |code| code.code);
        let file = span.as_ref().map_or(String::new(), |span| {
            named(&span.file_name, workspace, tree)
        });
        let bytes = span.as_ref().map_or((0, 0), |s| (s.byte_start, s.byte_end));
        if !seen.insert((check.clone(), file.clone(), bytes)) {
            continue;
        }
        let text = span.as_ref().and_then(|span| span.text.first());
        let shown = message.rendered.unwrap_or_default();
        let found = Found {
            finding: Finding {
                check,
                file,
                line: text.map_or("", |text| text.text.trim()).into(),
            },
            is_named,
            at: span.as_ref().map_or(0, |span| span.line_start),
            column: span.as_ref().map(|span| span.column_start),
            // An error of cargo's own may have more than one line.
            words: words.lines().next().unwrap_or_default().into(),
            code: excerpt(&shown),
            shown,
        };
        if is_error {
            failed.push_str(&found.shown);
            ran.errors.push(found);
        } else {
            ran.found.push(found);
        }
    }
    if out.status.success() {
        return;
    }
    if built.is_some() && ran.run == ToolRun::Clean {
        ran.run = ToolRun::Findings;
    } else if built.is_none() {
        // Cargo stopped before it built anything, so nothing says that the code is at fault.
        ran.run = ToolRun::Unavailable;
    }
    ran.log.push_str(&if failed.is_empty() {
        String::from_utf8_lossy(&out.stderr).into_owned()
    } else {
        failed
    });
}

/// The code that the compiler shows and what it says beside it, without the lines that the issue
/// gives by itself and those on where a lint was turned on.
pub fn excerpt(rendered: &str) -> String {
    const LEFT_OUT: [&str; 4] = [
        "= help: for further information visit",
        "= note: `#[",
        "= note: `-",
        "= note: requested on the command line",
    ];
    let lines = rendered.trim_end().lines().skip(1);
    let is_kept = |line: &&str| {
        let line = line.trim_start();
        !LEFT_OUT.iter().any(|start| line.starts_with(start))
    };
    let mut lines: Vec<&str> = lines.filter(is_kept).collect();
    if lines
        .first()
        .is_some_and(|line| line.trim_start().starts_with("--> "))
    {
        lines.remove(0);
    }
    let is_empty = |line: &&str| matches!(line.trim(), "" | "|");
    let start = lines.iter().take_while(|line| is_empty(line)).count();
    let end = lines.iter().rev().take_while(|line| is_empty(line)).count();
    let last = lines.len() - end;
    lines.get(start..last).unwrap_or_default().join("\n")
}

/// Clippy takes its flags from variables of its own, which a build script can set for its package
/// after dod did.
fn misled(out: &Output, ran: &mut Ran) {
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let env = serde_json::from_str::<Line>(line).map_or(Vec::new(), |line| line.env);
        for (name, _) in env.iter().filter(|(name, _)| name.starts_with("CLIPPY_")) {
            ran.run = ToolRun::Unavailable;
            ran.log
                .push_str(&format!("a build script sets {name}, which clippy reads\n"));
        }
    }
}

/// The files a build read, from the dependency file beside what it wrote. Cargo keeps them in one
/// folder for each package and build, or in one `deps` folder for all, by a hash in the name.
fn sources(written: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in written {
        let (Some(folder), Some(stem)) = (path.parent(), path.file_stem()) else {
            continue;
        };
        let stem = stem.to_string_lossy();
        let hash = stem.rsplit('-').next().unwrap_or(&stem);
        let shared = folder.file_name().is_some_and(|name| name == "deps");
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let ours = path.extension().is_some_and(|e| e == "d")
                && (!shared || name.ends_with(&format!("-{hash}")));
            if !ours {
                continue;
            }
            // Each file read has a line of its own that ends with a colon.
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            files.extend(
                text.lines()
                    .filter_map(|line| line.strip_suffix(':'))
                    .map(|file| PathBuf::from(file.replace("\\ ", " "))),
            );
        }
    }
    files
}

/// Where a finding inside a macro's own text was written in the project.
fn outermost(span: &Span, workspace: &Path, tree: &Tree) -> Span {
    let mut span = span.clone();
    let is_ours = |name: &str| {
        let path = plain(&workspace.join(name));
        path.starts_with(&tree.root) && path.is_file()
    };
    while !is_ours(&span.file_name) {
        match span.expansion {
            Some(outer) => span = outer.span,
            None => break,
        }
    }
    span
}

/// The path with its real folder, so that a file has one name whatever takes it in: the compiler
/// keeps each `..` and each linked folder as the source wrote it. A file that is a link itself keeps
/// its own name, which is the one that Git tracks.
fn plain(path: &Path) -> PathBuf {
    let folder = path.parent().and_then(|folder| folder.canonicalize().ok());
    match (folder, path.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => path.into(),
    }
}

/// A file's name from the root. One that a build script wrote stands in a folder whose name holds
/// a hash, which differs between the two sides.
fn named(file: &str, workspace: &Path, tree: &Tree) -> String {
    let path = plain(&workspace.join(file));
    if let Ok(written) = path.strip_prefix(tree.target()) {
        let written = written.to_string_lossy();
        let name = written.split_once("/out/").map_or(&*written, |(_, n)| n);
        return format!("generated {name}");
    }
    match path.strip_prefix(&tree.root) {
        Ok(name) => name.to_string_lossy().into_owned(),
        Err(_) => file.into(),
    }
}
