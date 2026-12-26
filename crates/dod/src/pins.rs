//! Reads the tool versions a project pins, from its tracked pin files alone. A file Git does not
//! track would give each computer its own pins.

use std::path::Path;

use dod_core::{File, Pin, pin_state};
use toml::Value;

use crate::issues::Issue;
use crate::report::Fix;
use crate::toml_text::table;

/// Something that a project pins at one version.
pub struct Pinned {
    /// As the report writes it.
    name: &'static str,
    /// Its names in mise's files, each for one place mise fetches it from. A fix writes the first.
    names: &'static [&'static str],
    /// Whether rustup's files pin it. Its programs then come with the Rust release.
    is_rust: bool,
}

pub const RUST: Pinned = Pinned {
    name: "Rust",
    names: &["rust", "core:rust"],
    is_rust: true,
};

pub const SHFMT: Pinned = Pinned {
    name: "shfmt",
    names: &[
        "shfmt",
        "aqua:mvdan/sh",
        "github:mvdan/sh",
        "ubi:mvdan/sh",
        "go:mvdan.cc/sh/v3/cmd/shfmt",
    ],
    is_rust: false,
};

pub const SHELLCHECK: Pinned = Pinned {
    name: "shellcheck",
    names: &[
        "shellcheck",
        "aqua:koalaman/shellcheck",
        "github:koalaman/shellcheck",
        "ubi:koalaman/shellcheck",
    ],
    is_rust: false,
};

pub const NEXTEST: Pinned = Pinned {
    name: "cargo-nextest",
    names: &[
        "cargo-nextest",
        "aqua:nextest-rs/nextest/cargo-nextest",
        "github:nextest-rs/nextest",
        "ubi:nextest-rs/nextest",
        "cargo:cargo-nextest",
    ],
    is_rust: false,
};

pub const BATS: Pinned = Pinned {
    name: "bats",
    names: &[
        "bats",
        "aqua:bats-core/bats-core",
        "github:bats-core/bats-core",
        "ubi:bats-core/bats-core",
        "npm:bats",
    ],
    is_rust: false,
};

pub const LLVM_COV: Pinned = Pinned {
    name: "cargo-llvm-cov",
    names: &[
        "cargo-llvm-cov",
        "aqua:taiki-e/cargo-llvm-cov",
        "github:taiki-e/cargo-llvm-cov",
        "ubi:taiki-e/cargo-llvm-cov",
        "cargo:cargo-llvm-cov",
    ],
    is_rust: false,
};

/// mise has no short name for it.
pub const BASHCOV: Pinned = Pinned {
    name: "bashcov",
    names: &["gem:bashcov", "bashcov"],
    is_rust: false,
};

pub const BETTERLEAKS: Pinned = Pinned {
    name: "betterleaks",
    names: &[
        "betterleaks",
        "aqua:betterleaks/betterleaks",
        "github:betterleaks/betterleaks",
        "ubi:betterleaks/betterleaks",
    ],
    is_rust: false,
};

/// What one pin file says.
struct Source {
    file: &'static str,
    /// Every version it names, exact or not.
    named: Vec<String>,
}

impl Source {
    /// The names that are one release, such as `1.97.0`. `stable` or `1.97` would let two
    /// computers run two versions, so they pin nothing.
    fn exact(&self) -> Vec<&str> {
        let number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let release = |v: &&str| v.split('.').count() == 3 && v.split('.').all(number);
        self.named
            .iter()
            .map(String::as_str)
            .filter(release)
            .collect()
    }

    fn named(&self) -> String {
        self.named.join(" ")
    }
}

type Reader = fn(&str, &[&str]) -> Result<Vec<String>, String>;

const RUSTUP: [(&str, Reader); 2] = [
    ("rust-toolchain", |text, _| legacy_toolchain(text)),
    ("rust-toolchain.toml", |text, _| toolchain(text)),
];

const MISE: [(&str, Reader); 4] = [
    ("mise.toml", mise),
    (".mise.toml", mise),
    ("mise.lock", mise),
    (".tool-versions", tool_versions),
];

/// How a check's tool stands against the pins.
pub struct State {
    pub pin: Pin,
    pub version: Option<String>,
    /// Why the tool is not the pinned one, naming both versions, and what mends that.
    pub fix: Option<Fix>,
    /// The same as one line of the list, at the file that has to name the version.
    pub issue: Option<Issue>,
    /// What the tool said in place of its version.
    pub log: String,
}

impl Pinned {
    fn sources(&self, root: &Path, tracked: &[File]) -> Result<Vec<Source>, String> {
        let rustup = if self.is_rust { &RUSTUP[..] } else { &[] };
        let mut sources = Vec::new();
        for &(file, read) in rustup.iter().chain(&MISE) {
            if !tracked.iter().any(|tracked| tracked.path == file) {
                continue;
            }
            let named = std::fs::read_to_string(root.join(file))
                .map_err(|why| why.to_string())
                .and_then(|text| read(&text, self.names))
                .map_err(|why| format!("{file} cannot be read: {why}"))?;
            if !named.is_empty() {
                sources.push(Source { file, named });
            }
        }
        Ok(sources)
    }

    /// `found` is the version of the tool that would run for the rule.
    pub fn judge(
        &self,
        root: &Path,
        tracked: &[File],
        found: Result<String, String>,
        rule: &str,
        tool: &str,
    ) -> State {
        let sources = self.sources(root, tracked);
        let version = found.as_deref().ok();
        let exact: Vec<(&str, Vec<&str>)> = sources
            .iter()
            .flatten()
            .map(|source| (source.file, source.exact()))
            .filter(|(_, versions)| !versions.is_empty())
            .collect();
        let versions: Vec<Vec<&str>> = exact.iter().map(|(_, v)| v.clone()).collect();
        let pin = match sources {
            Ok(_) => pin_state(&versions, version),
            // A file that cannot be read may pin another version, so the others do not count.
            Err(_) => Pin::Absent,
        };

        let name = self.name;
        let shown = version.unwrap_or("no version");
        let unpinned = match (&sources, pin) {
            (_, Pin::Matches) => None,
            (Err(why), _) => {
                let file = why.split(' ').next().unwrap_or_default();
                let write = "mend that pin file and commit it".into();
                Some((why.clone(), write, file, why.clone()))
            }
            (Ok(_), Pin::Differs) => {
                let pinned: Vec<String> = exact
                    .iter()
                    .map(|(file, versions)| format!("{} ({file})", versions.join(" or ")))
                    .collect();
                let agreed = versions[0]
                    .iter()
                    .find(|version| versions.iter().all(|all| all.contains(version)));
                let write = match agreed {
                    Some(pinned) if self.is_rust => format!(
                        "install Rust {pinned} with its {tool}, and have its rustc and {tool} \
                         first on the search path"
                    ),
                    Some(pinned) => {
                        format!("install {name} {pinned}, and have it first on the search path")
                    }
                    None => format!("make every pin file name the same {name} release"),
                };
                let pinned = pinned.join(" and ");
                let words = format!("{name} {pinned} is pinned, and {shown} is here");
                let saw = format!("pinned {name} {pinned}, found {shown}");
                Some((saw, write, exact[0].0, words))
            }
            (Ok(sources), Pin::Absent) => {
                let loose: String = sources
                    .iter()
                    .map(|source| format!("; {} says {}", source.file, source.named()))
                    .collect();
                let release = version.unwrap_or("<three numbers, such as 1.97.0>");
                let write = if self.is_rust {
                    format!(
                        "`channel = \"{release}\"` under `[toolchain]` in rust-toolchain.toml, \
                         and commit it"
                    )
                } else {
                    let key = match self.names[0] {
                        key if key.contains(':') => format!("\"{key}\""),
                        key => key.into(),
                    };
                    format!("`{key} = \"{release}\"` under `[tools]` in mise.toml, and commit it")
                };
                let saw = format!(
                    "no tracked pin file names an exact {name} version, found {shown}{loose}"
                );
                let own = if self.is_rust {
                    "rust-toolchain.toml"
                } else {
                    "mise.toml"
                };
                let file = sources.first().map_or(own, |source| source.file);
                Some((saw, write, file, format!("{name} has no pinned version")))
            }
        };
        let of = if self.is_rust {
            format!("{tool} of the Rust release")
        } else {
            format!("{name} release")
        };
        let log = found.as_ref().err().cloned().unwrap_or_default();
        let (fix, issue) = unpinned
            .map(|(saw, write, file, words)| {
                let fix = Fix {
                    saw,
                    cause: format!(
                        "the {rule} check counts only from the {of} that the project pins"
                    ),
                    write,
                };
                let issue = Issue {
                    code: log.clone(),
                    ..Issue::of(&fix).at(file).says(words)
                };
                (fix, issue)
            })
            .unzip();
        State {
            pin,
            fix,
            issue,
            log,
            version: found.ok(),
        }
    }
}

fn toolchain(text: &str) -> Result<Vec<String>, String> {
    let table = table(text)?;
    let channel = table.get("toolchain").and_then(|t| t.get("channel"));
    Ok(channel
        .and_then(Value::as_str)
        .map(String::from)
        .into_iter()
        .collect())
}

/// The older name holds either a channel alone on one line, or TOML.
fn legacy_toolchain(text: &str) -> Result<Vec<String>, String> {
    match text.trim() {
        line if !line.contains(['\n', '[']) => Ok(vec![line.to_string()]),
        _ => toolchain(text),
    }
}

/// The versions of a tool's entry: a string, a table with `version`, or a list of either.
fn versions(entry: &Value) -> Vec<String> {
    match entry {
        Value::String(version) => vec![version.clone()],
        Value::Table(table) => table.get("version").map(versions).unwrap_or_default(),
        Value::Array(entries) => entries.iter().flat_map(versions).collect(),
        _ => Vec::new(),
    }
}

/// A lock's `[[tools.rust]]` entries have the shape of a list here, so this reads `mise.lock` too.
fn mise(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let table = table(text)?;
    let Some(tools) = table.get("tools") else {
        return Ok(Vec::new());
    };
    Ok(names
        .iter()
        .filter_map(|name| tools.get(*name))
        .flat_map(versions)
        .collect())
}

fn tool_versions(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut words = line.split('#').next()?.split_whitespace();
            let is_named = words.next().is_some_and(|word| names.contains(&word));
            is_named.then_some(words)
        })
        .flatten()
        .map(String::from)
        .collect())
}
