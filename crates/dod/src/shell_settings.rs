//! What a project's own files say to shfmt and shellcheck: `.editorconfig`, which both read, and
//! `.shellcheckrc`.

use std::collections::BTreeMap;
use std::path::Path;

use crate::report::Listed;
use crate::settings::listed;
use crate::sides::Tree;
use crate::under_main::{File, Settings};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Shfmt,
    Shellcheck,
}

/// Each settings file by the path from the root that the tools open.
pub struct ShellSettings(BTreeMap<String, File>);

const EDITORCONFIG: &str = ".editorconfig";
const RCS: [&str; 2] = [".shellcheckrc", "shellcheckrc"];

fn is_editorconfig(path: &str) -> bool {
    base(path) == EDITORCONFIG
}

fn is_rc(path: &str) -> bool {
    RCS.contains(&base(path))
}

fn base(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

fn folder(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |(folder, _)| folder)
}

impl Settings for ShellSettings {
    type Tool = Tool;
    const TOOLS: &'static [Tool] = &[Tool::Shfmt, Tool::Shellcheck];
    const NAME: &'static str = "shell";

    fn read(tree: &Tree) -> Self {
        let opened = tree.opened(&[EDITORCONFIG, RCS[0], RCS[1]]).into_iter();
        let read = |(path, name): (String, String)| {
            let text = std::fs::read(tree.root.join(&name)).ok()?;
            Some((path, File { name, text }))
        };
        Self(opened.filter_map(read).collect())
    }

    fn files(&self) -> &BTreeMap<String, File> {
        &self.0
    }

    fn is_same(&self, other: &Self, tool: Tool) -> bool {
        fn texts<'a>((path, file): (&'a String, &'a File)) -> (&'a String, &'a [u8]) {
            (path, &file.text)
        }
        self.of(tool).map(texts).eq(other.of(tool).map(texts))
    }

    fn may_differ(&self, tool: Tool, one: &str, other: &str) -> bool {
        let one = self.reaching(tool, one);
        // A section of an `.editorconfig` names files, so moving one is enough.
        one != self.reaching(tool, other) || one.iter().any(|name| is_editorconfig(name))
    }
}

impl ShellSettings {
    /// Those that a tool reads. shellcheck follows only keys of its own in `.editorconfig`.
    fn of(&self, tool: Tool) -> impl Iterator<Item = (&String, &File)> {
        self.0.iter().filter(move |(path, file)| match tool {
            Tool::Shfmt => is_editorconfig(path),
            Tool::Shellcheck => {
                is_rc(path) || String::from_utf8_lossy(&file.text).contains(SHELLCHECK_KEY)
            }
        })
    }

    /// The files that a tool reads for a script: every `.editorconfig` above it, and the nearest
    /// `.shellcheckrc`.
    fn reaching(&self, tool: Tool, script: &str) -> Vec<&str> {
        let mut reaching = Vec::new();
        let mut has_rc = false;
        for above in Path::new(script).ancestors().skip(1) {
            let here = self
                .of(tool)
                .map(|(name, _)| name.as_str())
                .filter(|name| Path::new(folder(name)) == above);
            let (rcs, editorconfigs): (Vec<_>, Vec<_>) = here.partition(|name| is_rc(name));
            reaching.extend(editorconfigs);
            if !has_rc && !rcs.is_empty() {
                reaching.extend(rcs);
                has_rc = true;
            }
        }
        reaching
    }

    /// Every setting that may take a finding of shellcheck away.
    pub fn looser_lints(&self) -> Vec<Listed> {
        let mut looser = Vec::new();
        for (path, File { name, text }) in self.of(Tool::Shellcheck) {
            let text = String::from_utf8_lossy(text);
            let settings: Vec<(String, String)> = if is_rc(path) {
                directives(&text)
            } else {
                let keys = properties(&text);
                keys.filter_map(|(_, key, value)| {
                    Some((key.strip_prefix(SHELLCHECK_KEY)?.to_string(), value))
                })
                .collect()
            };
            for (key, value) in settings {
                let is_default = match key.as_str() {
                    // It adds findings, whatever it holds.
                    "enable" => true,
                    "external-sources" => value == "false",
                    "extended-analysis" => value == "true" || value == "full",
                    _ => false,
                };
                if !is_default {
                    looser.push(format!(
                        "{name} sets {key} = {value}, which may be looser than shellcheck's own"
                    ));
                }
            }
        }
        looser.into_iter().map(listed).collect()
    }

    /// Every setting that may let shfmt pass over a layout, and the one that drops comments. Each
    /// other one asks for one layout, as shfmt's own do.
    pub fn looser_formats(&self) -> Vec<Listed> {
        let mut looser = Vec::new();
        for (_, File { name, text }) in self.of(Tool::Shfmt) {
            for (_, key, value) in properties(&String::from_utf8_lossy(text)) {
                let key = key.to_ascii_lowercase();
                let is_looser = match key.as_str() {
                    "keep_padding" | "minify" => !value.eq_ignore_ascii_case("false"),
                    key if DIALECT.contains(&key) => !value.eq_ignore_ascii_case("auto"),
                    _ => false,
                };
                if is_looser {
                    looser.push(format!(
                        "{name} sets {key} = {value}, which may be looser than shfmt's own"
                    ));
                }
            }
        }
        looser.into_iter().map(listed).collect()
    }

    /// What says to shfmt in which dialect a script is written: the file, the section, the key and
    /// the value. Empty where no file names one, since `root` then takes none away.
    pub fn dialects(&self) -> Vec<[String; 4]> {
        let mut found = Vec::new();
        for (path, file) in self.of(Tool::Shfmt) {
            for (section, key, value) in properties(&String::from_utf8_lossy(&file.text)) {
                found.push([path.clone(), section, key.to_ascii_lowercase(), value]);
            }
        }
        let names_one = |key: &String| DIALECT.contains(&key.as_str());
        if !found.iter().any(|[_, _, key, _]| names_one(key)) {
            return Vec::new();
        }
        found.retain(|[_, _, key, _]| names_one(key) || key == "root");
        found
    }
}

/// The keys of `.editorconfig` that name a dialect to shfmt.
const DIALECT: [&str; 2] = ["language_dialect", "shell_variant"];

/// How `.editorconfig` names what it says to shellcheck.
const SHELLCHECK_KEY: &str = "shellcheck.";

/// The `key=value` pairs of a `.shellcheckrc`, of which one line may hold several. A quoted value
/// may hold spaces.
fn directives(text: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let words = line.split('#').next().unwrap_or_default();
        for word in words.split_whitespace() {
            match (word.split_once('='), found.last_mut()) {
                (Some((key, value)), _) => found.push((key.into(), value.into())),
                (None, Some((_, value))) => value.push_str(&format!(" {word}")),
                (None, None) => {}
            }
        }
    }
    found
}

/// The `key = value` lines of an `.editorconfig`, each behind the line of its section, which says
/// what files it is for.
fn properties(text: &str) -> impl Iterator<Item = (String, String, String)> {
    let mut section = String::new();
    text.lines().filter_map(move |line| {
        let line = line.trim();
        if line.starts_with('[') {
            section = line.into();
        }
        if line.starts_with(['#', ';', '[']) {
            return None;
        }
        let (key, value) = line.split_once('=')?;
        Some((section.clone(), key.trim().into(), value.trim().into()))
    })
}
