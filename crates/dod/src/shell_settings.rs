//! What a project's own files say to shfmt and shellcheck: `.editorconfig`, which both read, and
//! `.shellcheckrc`.

use std::collections::BTreeMap;
use std::path::Path;

use crate::report::Listed;
use crate::settings::listed;
use crate::sides::Tree;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Shfmt,
    Shellcheck,
}

/// Each settings file by the path from the root that the tools open.
pub struct Settings(BTreeMap<String, File>);

/// The name that Git tracks, which macOS may take for the one that the tools open, and what the file
/// holds. It is kept as bytes, since both tools follow a file that is not UTF-8.
pub struct File {
    name: String,
    pub text: Vec<u8>,
}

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

impl Settings {
    pub fn read(tree: &Tree) -> Self {
        let opened = tree.opened(&[EDITORCONFIG, RCS[0], RCS[1]]).into_iter();
        let read = |(path, name): (String, String)| {
            let text = std::fs::read(tree.root.join(&name)).ok()?;
            Some((path, File { name, text }))
        };
        Self(opened.filter_map(read).collect())
    }

    pub fn files(&self) -> impl Iterator<Item = (&String, &File)> {
        self.0.iter()
    }

    /// Those that a tool reads. shellcheck follows only keys of its own in `.editorconfig`.
    fn of(&self, tool: Tool) -> impl Iterator<Item = (&String, &File)> {
        self.files().filter(move |(path, file)| match tool {
            Tool::Shfmt => is_editorconfig(path),
            Tool::Shellcheck => {
                is_rc(path) || String::from_utf8_lossy(&file.text).contains(SHELLCHECK_KEY)
            }
        })
    }

    pub fn is_same(&self, other: &Self, tool: Tool) -> bool {
        fn texts<'a>((path, file): (&'a String, &'a File)) -> (&'a String, &'a [u8]) {
            (path, &file.text)
        }
        self.of(tool).map(texts).eq(other.of(tool).map(texts))
    }

    /// Whether these may say one thing for a script at one place and another at the other.
    pub fn may_differ(&self, tool: Tool, one: &str, other: &str) -> bool {
        let one = self.reaching(tool, one);
        // A section of an `.editorconfig` names files, so moving one is enough.
        one != self.reaching(tool, other) || one.iter().any(|name| is_editorconfig(name))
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
                keys.filter_map(|(key, value)| {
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

    /// Every setting that may let shfmt pass over a layout. Each other one asks for one layout, as
    /// shfmt's own do.
    pub fn looser_formats(&self) -> Vec<Listed> {
        let mut looser = Vec::new();
        for (_, File { name, text }) in self.of(Tool::Shfmt) {
            for (key, value) in properties(&String::from_utf8_lossy(text)) {
                let key = key.to_ascii_lowercase();
                let is_looser = match key.as_str() {
                    "keep_padding" => !value.eq_ignore_ascii_case("false"),
                    "language_dialect" | "shell_variant" => !value.eq_ignore_ascii_case("auto"),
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
}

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

/// The `key = value` lines of an `.editorconfig`, whatever files their section names.
fn properties(text: &str) -> impl Iterator<Item = (String, String)> {
    text.lines().filter_map(|line| {
        let line = line.trim();
        if line.starts_with(['#', ';', '[']) {
            return None;
        }
        let (key, value) = line.split_once('=')?;
        Some((key.trim().into(), value.trim().into()))
    })
}
