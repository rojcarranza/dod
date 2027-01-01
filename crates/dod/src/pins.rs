//! Reads the tool versions a project pins, from its tracked pin files alone. A file Git does not
//! track would give each computer its own pins.

use std::path::Path;

use dod_core::{File, Pin, all_pins, pin_state};
use toml::Value;

use crate::issues::Issue;
use crate::python_packages;
use crate::report::Fix;
use crate::toml_text::table;

/// Something that a project pins at one version.
pub struct Pinned<'n> {
    /// As the report writes it.
    name: &'n str,
    /// Its names in mise's files, each for one place mise fetches it from. A fix writes the first, so
    /// that one has to be a name that mise can install: a test holds it to dod's own `mise.toml`.
    names: &'n [&'n str],
    /// The files that pin it beside mise's.
    beside: Beside,
    /// The one release that a pin names, or `None` for a pin such as `stable` or `1.97`, which
    /// would let two computers run two versions.
    release: fn(&str) -> Option<String>,
    /// The oldest release that dod can use, where an older one would run and fail with other words.
    oldest: Option<Oldest>,
}

struct Oldest {
    release: &'static str,
    /// What an older one lacks.
    lacks: &'static str,
}

/// The files that pin a thing and that another program than mise reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Beside {
    Nothing,
    /// rustup's. The programs then come with the Rust release.
    Rustup,
    /// `.python-version`.
    Python,
    /// The locks and the lists of what a Python project installs.
    PythonPackages,
    /// The same, for what has to stand beside the project's own packages, where mise puts none.
    ForTests,
}

pub const RUST: Pinned = Pinned {
    name: "Rust",
    names: &["rust", "core:rust"],
    beside: Beside::Rustup,
    release: three_numbers,
    oldest: None,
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
    beside: Beside::Nothing,
    release: three_numbers,
    oldest: None,
};

pub const SHELLCHECK: Pinned = Pinned {
    name: "shellcheck",
    names: &[
        "shellcheck",
        "aqua:koalaman/shellcheck",
        "github:koalaman/shellcheck",
        "ubi:koalaman/shellcheck",
    ],
    beside: Beside::Nothing,
    release: three_numbers,
    oldest: None,
};

pub const NEXTEST: Pinned = Pinned {
    name: "cargo-nextest",
    names: &[
        "aqua:nextest-rs/nextest/cargo-nextest",
        "cargo-nextest",
        "github:nextest-rs/nextest",
        "ubi:nextest-rs/nextest",
        "cargo:cargo-nextest",
    ],
    beside: Beside::Nothing,
    release: three_numbers,
    oldest: None,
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
    beside: Beside::Nothing,
    release: three_numbers,
    oldest: None,
};

/// mise has no short name for it.
pub const LLVM_COV: Pinned = Pinned {
    name: "cargo-llvm-cov",
    names: &[
        "aqua:taiki-e/cargo-llvm-cov",
        "cargo-llvm-cov",
        "github:taiki-e/cargo-llvm-cov",
        "ubi:taiki-e/cargo-llvm-cov",
        "cargo:cargo-llvm-cov",
    ],
    beside: Beside::Nothing,
    release: three_numbers,
    oldest: None,
};

/// mise has no short name for it, and the aqua registry has no package of it, so the fix writes the
/// `github:` name.
pub const SEMVER_CHECKS: Pinned = Pinned {
    name: "cargo-semver-checks",
    names: &[
        "github:obi1kenobi/cargo-semver-checks",
        "aqua:obi1kenobi/cargo-semver-checks",
        "ubi:obi1kenobi/cargo-semver-checks",
        "cargo:cargo-semver-checks",
        "cargo-semver-checks",
    ],
    beside: Beside::Nothing,
    release: three_numbers,
    oldest: None,
};

/// mise has no short name for it.
pub const BASHCOV: Pinned = Pinned {
    name: "bashcov",
    names: &["gem:bashcov", "bashcov"],
    beside: Beside::Nothing,
    release: three_numbers,
    oldest: None,
};

pub const BETTERLEAKS: Pinned = Pinned {
    name: "betterleaks",
    names: &[
        "betterleaks",
        "aqua:betterleaks/betterleaks",
        "github:betterleaks/betterleaks",
        "ubi:betterleaks/betterleaks",
    ],
    beside: Beside::Nothing,
    release: three_numbers,
    // No full release 2.0.0 or 2.0.1 was published, and a release candidate is no exact pin.
    oldest: Some(Oldest {
        release: "2.0.2",
        lacks: "an older one has no `filesystem` command, which dod starts",
    }),
};

/// The Java that runs the model checker. mise names a build by who made it and by its number, as in
/// `temurin-21.0.12.1+1.0.LTS`, and the Java itself says only the version in between.
pub const JAVA: Pinned = Pinned {
    name: "java",
    names: &["java", "core:java"],
    beside: Beside::Nothing,
    release: java,
    oldest: None,
};

pub const PYTHON: Pinned = Pinned {
    name: "Python",
    names: &["python", "core:python"],
    beside: Beside::Python,
    release: three_numbers,
    oldest: None,
};

pub const RUFF: Pinned = Pinned {
    name: "ruff",
    names: &[
        "ruff",
        "aqua:astral-sh/ruff",
        "github:astral-sh/ruff",
        "ubi:astral-sh/ruff",
        "pipx:ruff",
        "pypi:ruff",
    ],
    beside: Beside::PythonPackages,
    release: three_numbers,
    oldest: None,
};

pub const BLACK: Pinned = Pinned {
    name: "black",
    names: &[
        "black",
        "aqua:psf/black",
        "github:psf/black",
        "ubi:psf/black",
        "pipx:black",
        "pypi:black",
    ],
    beside: Beside::PythonPackages,
    release: three_numbers,
    oldest: None,
};

/// mise has no short name for it.
pub const MYPY: Pinned = Pinned {
    name: "mypy",
    names: &["pipx:mypy", "pypi:mypy", "mypy"],
    beside: Beside::PythonPackages,
    release: three_numbers,
    oldest: None,
};

/// What starts the tests of Python, which only the project's own files bring.
pub const PYTEST: Pinned = Pinned {
    name: "pytest",
    names: &["pytest", "pipx:pytest", "pypi:pytest"],
    beside: Beside::ForTests,
    release: three_numbers,
    oldest: None,
};

pub const COVERAGE_PY: Pinned = Pinned {
    name: "coverage",
    names: &["coverage", "pipx:coverage", "pypi:coverage"],
    beside: Beside::ForTests,
    release: three_numbers,
    oldest: None,
};

/// A plug-in of pytest, by its name on Python's package index. `names` holds that name alone.
pub fn plugin<'n>(name: &'n str, names: &'n [&'n str]) -> Pinned<'n> {
    Pinned {
        name,
        names,
        beside: Beside::ForTests,
        release: one_release,
        oldest: None,
    }
}

/// The formatters of Python that dod does not run.
const OTHER_FORMATTERS: [(&str, &[&str]); 4] = [
    ("yapf", &["yapf", "pipx:yapf", "pypi:yapf"]),
    ("autopep8", &["autopep8", "pipx:autopep8", "pypi:autopep8"]),
    ("blue", &["blue", "pipx:blue", "pypi:blue"]),
    ("pyink", &["pyink", "pipx:pyink", "pypi:pyink"]),
];

/// The formatter that a Python project's own files name.
pub enum Formatter {
    /// Also where they name none.
    Ruff,
    Black,
    Other(&'static str),
    /// They name none, and one of them cannot be read. This says which, and why.
    Unread(String),
}

/// What the project sets comes before what it lists, so that a project whose list names Black for
/// something else can still say what lays its code out. A lock says neither: it also holds what
/// other packages need.
pub fn python_formatter(root: &Path, tracked: &[File]) -> Formatter {
    let sets: [(String, Reader); 3] = [
        ("pyproject.toml".into(), python_packages::sets),
        ("ruff.toml".into(), python_packages::ruff_sets),
        (".ruff.toml".into(), python_packages::ruff_sets),
    ];
    let mut lists: Vec<(String, Reader)> = vec![
        ("pyproject.toml".into(), python_packages::project),
        ("Pipfile".into(), python_packages::pipfile_lists),
    ];
    let pins = Beside::PythonPackages.files(tracked).into_iter();
    lists.extend(pins.filter(|(file, _)| !file.ends_with(".lock")));
    named_formatter(root, tracked, &sets)
        .or_else(|| named_formatter(root, tracked, &lists))
        .or_else(|| {
            let read = read_all(root, tracked, &sets, &[]);
            let read = read.and_then(|_| read_all(root, tracked, &lists, &[]));
            read.err().map(Formatter::Unread)
        })
        .unwrap_or(Formatter::Ruff)
}

fn named_formatter(root: &Path, tracked: &[File], files: &[(String, Reader)]) -> Option<Formatter> {
    let is_named = |names| {
        // One by one, since a file that cannot be read does not unsay what another one names.
        let mut files = files.iter().map(std::slice::from_ref);
        files.any(|file| read_all(root, tracked, file, names).is_ok_and(|named| !named.is_empty()))
    };
    if is_named(BLACK.names) {
        return Some(Formatter::Black);
    }
    if is_named(&[python_packages::RUFF_FORMAT]) {
        return Some(Formatter::Ruff);
    }
    let other = OTHER_FORMATTERS.iter().find(|(_, names)| is_named(names));
    other.map(|(name, _)| Formatter::Other(name))
}

/// The file that holds the model checker, as mise's files name it. mise fetches it by its address,
/// with a checksum beside the version.
const TLA2TOOLS: [&str; 2] = ["http:tla2tools", "tla2tools"];
/// A pin of it to start from. Its later release, 1.8.0, is built anew in place, so no checksum of
/// that one holds for long.
const TLA2TOOLS_PIN: &str = "\
[tools.\"http:tla2tools\"]
version = \"1.7.4\"
url = \"https://github.com/tlaplus/tlaplus/releases/download/v{{version}}/tla2tools.jar\"
checksum = \"sha256:936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88\"";

/// Python's package index takes any count of numbers, and words such as `rc1` behind them. A range
/// starts with a sign or holds a space or a `*`.
fn one_release(pin: &str) -> Option<String> {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || ".+!-".contains(letter);
    let is_one = pin.starts_with(|first: char| first.is_ascii_digit()) && pin.chars().all(is_plain);
    is_one.then(|| pin.into())
}

fn three_numbers(pin: &str) -> Option<String> {
    let numbers = numbers(pin)?;
    (numbers.len() == 3).then(|| pin.into())
}

/// A Java leaves out the zeros at the end of its version, so the first release of 25 says `25`.
/// A pin has to write them out, or `25` would be every release of it.
fn java(pin: &str) -> Option<String> {
    let version = pin.trim_start_matches(|letter: char| !letter.is_ascii_digit());
    let version = version.split('+').next().unwrap_or(version);
    (3..=4)
        .contains(&numbers(version)?.len())
        .then(|| java_version(version))
}

/// The version that a Java says of itself, written as `java` writes a pin.
pub fn java_version(said: &str) -> String {
    let mut parts: Vec<&str> = said.split('.').collect();
    while parts.len() > 3 && parts.last() == Some(&"0") {
        parts.pop();
    }
    parts.resize(parts.len().max(3), "0");
    parts.join(".")
}

fn numbers(version: &str) -> Option<Vec<&str>> {
    let number = |part: &&str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = version.split('.').collect();
    parts.iter().all(number).then_some(parts)
}

/// What one pin file says.
struct Source {
    file: String,
    /// Every version it names, exact or not.
    named: Vec<String>,
}

impl Source {
    /// The names that are one release.
    fn exact(&self, release: fn(&str) -> Option<String>) -> Vec<String> {
        let named = self.named.iter();
        named.filter_map(|pin| release(pin)).collect()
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

/// The files where a checksum may stand beside the version.
const CHECKSUMS: [(&str, Reader); 3] = [
    ("mise.toml", checksums),
    (".mise.toml", checksums),
    ("mise.lock", checksums),
];

/// How a check's tool stands against the pins.
pub struct State {
    pub pin: Pin,
    pub version: Option<String>,
    /// Why the tool is not the pinned one, naming both versions, and what mends that.
    pub fix: Option<Fix>,
    /// The same for the list, one for each pin, at the file that has to name the version.
    pub issues: Vec<Issue>,
    /// What the tool said in place of its version.
    pub log: String,
}

/// The list of pip that a fix writes a package in, where the project has no lock.
const LIST: &str = "requirements-dev.txt";

impl Beside {
    /// Every pin file, whether or not one is tracked, with what reads it.
    fn files(self, tracked: &[File]) -> Vec<(String, Reader)> {
        let named = |files: &[(&str, Reader)]| -> Vec<(String, Reader)> {
            let files = files.iter();
            files.map(|(file, read)| ((*file).into(), *read)).collect()
        };
        let mut files = match self {
            Self::Nothing => Vec::new(),
            Self::Rustup => named(&RUSTUP),
            Self::Python => named(&[(".python-version", |text, _| {
                Ok(python_packages::lines(text).map(String::from).collect())
            })]),
            Self::PythonPackages | Self::ForTests => {
                let mut files = named(&[
                    ("uv.lock", python_packages::lock),
                    ("poetry.lock", python_packages::lock),
                    ("Pipfile.lock", python_packages::pipfile),
                ]);
                let lists = tracked.iter().map(|file| file.path.as_str());
                let lists = lists.filter(|file| python_packages::is_list(file));
                files.extend(lists.map(|file| (file.into(), python_packages::list as Reader)));
                files
            }
        };
        files.extend(named(&MISE));
        files
    }
}

/// What each of the pin files that is tracked says of the names.
fn read_all(
    root: &Path,
    tracked: &[File],
    files: &[(impl AsRef<str>, Reader)],
    names: &[&str],
) -> Result<Vec<Source>, String> {
    let mut sources = Vec::new();
    for (file, read) in files {
        let file = file.as_ref();
        if !tracked.iter().any(|tracked| tracked.path == file) {
            continue;
        }
        let named = std::fs::read_to_string(root.join(file))
            .map_err(|why| why.to_string())
            .and_then(|text| read(&text, names))
            .map_err(|why| format!("{file} cannot be read: {why}"))?;
        if !named.is_empty() {
            sources.push(Source {
                file: file.into(),
                named,
            });
        }
    }
    Ok(sources)
}

impl Pinned<'_> {
    /// Whether a release comes before the oldest that dod can use.
    fn is_too_old(&self, release: &str) -> bool {
        let order = |release: &str| -> Option<Vec<u64>> {
            let numbers = numbers(release)?.into_iter();
            numbers.map(|number| number.parse().ok()).collect()
        };
        let oldest = self
            .oldest
            .as_ref()
            .and_then(|oldest| order(oldest.release));
        let (Some(oldest), Some(release)) = (oldest, order(release)) else {
            return false;
        };
        release < oldest
    }

    /// The state where the pins ask for a release that dod cannot use. It holds whichever release
    /// is here, since installing the pinned one would mend nothing. A file that allows a newer one
    /// too is at fault only when the old one would run.
    fn too_old(
        &self,
        exact: &[(&str, Vec<String>)],
        here: Option<&str>,
        pin: Pin,
    ) -> Option<State> {
        let Oldest { release, lacks } = self.oldest.as_ref()?;
        let name = self.name;
        let is_old = |version: &str| self.is_too_old(version);
        let runs_old = pin == Pin::Matches && here.is_some_and(is_old);
        let old: Vec<(&str, &str)> = exact
            .iter()
            .filter(|(_, versions)| runs_old || versions.iter().all(|version| is_old(version)))
            .filter_map(|(file, versions)| {
                let version = versions.iter().find(|version| is_old(version))?;
                Some((*file, version.as_str()))
            })
            .collect();
        let &(first, version) = old.first()?;
        let pins = old
            .iter()
            .map(|(file, version)| format!("{version} ({file})"));
        let pins = pins.collect::<Vec<_>>().join(" and ");
        let files: Vec<&str> = old.iter().map(|(file, _)| *file).collect();
        let files = files.join(" and ");
        let fix = Fix {
            saw: format!("pinned {name} {pins} is too old, dod needs {release} or later"),
            cause: (*lacks).into(),
            write: format!(
                "pin {name} {release} or later in {files}, commit it, and install that release"
            ),
        };
        let words = format!("{name} {version} is pinned, and dod needs {release} or later");
        Some(State {
            pin: Pin::Differs,
            version: here.map(String::from),
            issues: vec![Issue::of(&fix).at(first).says(words)],
            fix: Some(fix),
            log: String::new(),
        })
    }

    /// The pin to write where no file has one: of the release that is here, where dod can use it.
    fn a_pin(&self, here: Option<&str>) -> String {
        let oldest = self.oldest.as_ref().map(|oldest| oldest.release);
        let release = match here {
            Some(here) if self.is_too_old(here) => oldest.unwrap_or(here),
            Some(here) => here,
            None => "<three numbers, such as 1.97.0>",
        };
        if self.beside == Beside::Rustup {
            return format!(
                "`channel = \"{release}\"` under `[toolchain]` in rust-toolchain.toml, and commit it"
            );
        }
        if self.beside == Beside::ForTests {
            let (name, release) = (self.name, here.unwrap_or("<its version>"));
            return format!(
                "have the project's lock name it, or write `{name}=={release}` in {LIST}, install \
                 from that file and commit it"
            );
        }
        let key = match self.names[0] {
            key if key.contains(':') => format!("\"{key}\""),
            key => key.into(),
        };
        format!("`{key} = \"{release}\"` under `[tools]` in mise.toml, and commit it")
    }

    fn sources(&self, root: &Path, tracked: &[File]) -> Result<Vec<Source>, String> {
        read_all(root, tracked, &self.beside.files(tracked), self.names)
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
        let is_rust = self.beside == Beside::Rustup;
        let sources = self.sources(root, tracked);
        let version = found.as_deref().ok();
        let exact: Vec<(&str, Vec<String>)> = sources
            .iter()
            .flatten()
            .map(|source| (source.file.as_str(), source.exact(self.release)))
            .filter(|(_, versions)| !versions.is_empty())
            .collect();
        let versions: Vec<Vec<String>> = exact.iter().map(|(_, v)| v.clone()).collect();
        let pin = match sources {
            Ok(_) => pin_state(&versions, version),
            // A file that cannot be read may pin another version, so the others do not count.
            Err(_) => Pin::Absent,
        };
        if let Some(state) = self.too_old(&exact, version, pin) {
            return state;
        }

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
                    Some(pinned) if is_rust => format!(
                        "install Rust {pinned} with its {tool}, and have its rustc and {tool} \
                         first on the search path"
                    ),
                    Some(pinned) if self.beside == Beside::ForTests => format!(
                        "install {name} {pinned} beside the project's packages, such as in its \
                         `.venv`"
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
                let write = self.a_pin(version);
                let saw = format!(
                    "no tracked pin file names an exact {name} version, found {shown}{loose}"
                );
                let own = match self.beside {
                    Beside::Rustup => "rust-toolchain.toml",
                    Beside::ForTests => LIST,
                    _ => "mise.toml",
                };
                let file = sources.first().map_or(own, |source| &source.file);
                Some((saw, write, file, format!("{name} has no pinned version")))
            }
        };
        let of = if is_rust {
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
            issues: Vec::from_iter(issue),
            log,
            version: found.ok(),
        }
    }
}

/// How the file of the model checker stands against its pins, by the SHA-256 of what is in it: the
/// file does not say which release it is. `Err` is why there is none.
pub fn tla2tools(
    root: &Path,
    tracked: &[File],
    found: Result<String, String>,
    rule: &str,
) -> State {
    let versions = read_all(root, tracked, &MISE, &TLA2TOOLS);
    let pairs = read_all(root, tracked, &CHECKSUMS, &TLA2TOOLS);
    let (versions, pairs) = match (versions, pairs) {
        (Ok(versions), Ok(pairs)) => (versions, pairs),
        (Err(why), _) | (_, Err(why)) => {
            let write = "mend that pin file and commit it";
            let file = why.split(' ').next().unwrap_or_default();
            let issue = Issue::default().at(file).says(&why);
            return unpinned(Pin::Absent, why, write.into(), rule, issue);
        }
    };
    // Each pair is a version and its checksum, so that a file that holds an older pair than another
    // one does not match by the checksum alone.
    let pair = found.as_ref().ok().and_then(|sha256| {
        let mut pairs = pairs.iter().flat_map(|source| &source.named);
        pairs.find(|pair| pair.ends_with(sha256.as_str())).cloned()
    });
    let version = pair.as_ref().and_then(|pair| pair.split(' ').next());
    let exact: Vec<Vec<String>> = versions
        .iter()
        .map(|source| source.exact(three_numbers))
        .filter(|versions| !versions.is_empty())
        .collect();
    let of_pairs: Vec<Vec<String>> = pairs.iter().map(|source| source.named.clone()).collect();
    let pin = all_pins(&[
        pin_state(&exact, version),
        pin_state(&of_pairs, pair.as_deref()),
    ]);
    let said: Vec<String> = versions
        .iter()
        .map(|source| {
            let pair = pairs.iter().find(|pair| pair.file == source.file);
            let said = pair.unwrap_or(source);
            format!("{} says {}", said.file, said.named())
        })
        .collect();
    let said = said.join("; ");
    let (saw, write) = match (pin, &found) {
        (Pin::Matches, _) => {
            return State {
                pin,
                version: version.map(String::from),
                fix: None,
                issues: Vec::new(),
                log: String::new(),
            };
        }
        (Pin::Absent, _) => (
            if said.is_empty() {
                "no tracked pin file names tla2tools".into()
            } else {
                format!(
                    "no tracked pin file names an exact tla2tools version beside its SHA-256: \
                     {said}"
                )
            },
            format!("pin it in mise.toml as here, and commit it:\n{TLA2TOOLS_PIN}"),
        ),
        (Pin::Differs, found) => (
            format!(
                "pinned tla2tools: {said}, and {}",
                match found {
                    Ok(sha256) => format!("the tla2tools.jar found has {sha256}"),
                    Err(why) => why.clone(),
                }
            ),
            "have every pin file name one release with its checksum, and the folder of that \
             tla2tools.jar first on the search path, as `mise exec -- dod check` does"
                .into(),
        ),
    };
    let file = versions.first().map_or("mise.toml", |source| &source.file);
    let words = match (pin, &found) {
        (Pin::Absent, _) => "tla2tools has no pinned version and checksum",
        (_, Err(why)) => why,
        _ => "another tla2tools.jar is here than the pinned one",
    };
    unpinned(pin, saw, write, rule, Issue::default().at(file).says(words))
}

/// `issue` holds its place and its words in the list.
fn unpinned(pin: Pin, saw: String, write: String, rule: &str, issue: Issue) -> State {
    let cause =
        format!("the {rule} check counts only from the tla2tools file that the project pins");
    State {
        pin,
        version: None,
        issues: vec![Issue {
            saw: saw.clone(),
            cause: cause.clone(),
            fix: write.clone(),
            ..issue
        }],
        fix: Some(Fix { saw, cause, write }),
        log: String::new(),
    }
}

/// Each version of an entry with each SHA-256 that stands beside it, or below it for a system.
fn checksums(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let table = table(text)?;
    let tools = table.get("tools");
    let entries = names.iter().filter_map(|name| tools?.get(*name));
    let entries = entries.flat_map(|entry| match entry {
        Value::Array(entries) => entries.iter().collect(),
        entry => vec![entry],
    });
    let mut pairs: Vec<String> = entries
        .flat_map(|entry| {
            let sums = sha256(entry).into_iter();
            let versions = versions(entry);
            sums.flat_map(move |sum| {
                let pair = |version: &String| format!("{version} {sum}");
                versions.iter().map(pair).collect::<Vec<_>>()
            })
        })
        .collect();
    // A lock names the one file for each system.
    pairs.sort();
    pairs.dedup();
    Ok(pairs)
}

fn sha256(entry: &Value) -> Vec<String> {
    let Value::Table(entry) = entry else {
        return Vec::new();
    };
    let sums = entry.iter().flat_map(|(name, value)| match value {
        Value::String(sum) if name == "checksum" => {
            let sum = sum.strip_prefix("sha256:").map(str::to_lowercase);
            sum.into_iter().collect()
        }
        value => sha256(value),
    });
    sums.collect()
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

#[cfg(test)]
mod tests;
