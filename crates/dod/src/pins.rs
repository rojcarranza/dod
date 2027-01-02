//! Reads the tool versions a project pins, from its tracked pin files alone. A file Git does not
//! track would give each computer its own pins. `model_pins` reads the checksum of the model checker.

use std::path::Path;

use dod_core::{File, Pin, pin_state};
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
    /// A wrapper's settings, which name the one distribution that it starts.
    Wrapper(&'static str),
    /// Nothing, for a tool that mise fetches by an address. This is a pin of it to start from.
    Address(&'static str),
}

pub const RUST: Pinned = Pinned {
    name: "Rust",
    names: &["rust", "core:rust"],
    beside: Beside::Rustup,
    release: three_numbers,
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
};

/// mise has no short name for it.
pub const BASHCOV: Pinned = Pinned {
    name: "bashcov",
    names: &["gem:bashcov", "bashcov"],
    beside: Beside::Nothing,
    release: three_numbers,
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
};

/// The Java that runs the model checker. mise names a build by who made it and by its number, as in
/// `temurin-21.0.12.1+1.0.LTS`, and the Java itself says only the version in between.
pub const JAVA: Pinned = Pinned {
    name: "java",
    names: &["java", "core:java"],
    beside: Beside::Nothing,
    release: java,
};

pub const PYTHON: Pinned = Pinned {
    name: "Python",
    names: &["python", "core:python"],
    beside: Beside::Python,
    release: three_numbers,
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
};

/// mise has no short name for it.
pub const MYPY: Pinned = Pinned {
    name: "mypy",
    names: &["pipx:mypy", "pypi:mypy", "mypy"],
    beside: Beside::PythonPackages,
    release: three_numbers,
};

/// What starts the tests of Python, which only the project's own files bring.
pub const PYTEST: Pinned = Pinned {
    name: "pytest",
    names: &["pytest", "pipx:pytest", "pypi:pytest"],
    beside: Beside::ForTests,
    release: three_numbers,
};

pub const COVERAGE_PY: Pinned = Pinned {
    name: "coverage",
    names: &["coverage", "pipx:coverage", "pypi:coverage"],
    beside: Beside::ForTests,
    release: three_numbers,
};

pub const MAVEN: Pinned = Pinned {
    name: "Maven",
    names: &["maven", "aqua:apache/maven", "asdf:mise-plugins/mise-maven"],
    beside: Beside::Wrapper(".mvn/wrapper/maven-wrapper.properties"),
    release: three_numbers,
};

pub const GRADLE: Pinned = Pinned {
    name: "Gradle",
    names: &[
        "gradle",
        "aqua:gradle/gradle-distributions",
        "aqua:gradle/gradle",
    ],
    beside: Beside::Wrapper("gradle/wrapper/gradle-wrapper.properties"),
    release: two_numbers,
};

pub const GOOGLE_JAVA_FORMAT: Pinned = Pinned {
    name: "google-java-format",
    names: &[
        "google-java-format",
        "aqua:google/google-java-format",
        "github:google/google-java-format",
        "ubi:google/google-java-format",
    ],
    beside: Beside::Nothing,
    release: three_numbers,
};

/// mise has no short name for it, so dod gives the lines that fetch it by its address.
pub const PMD: Pinned = Pinned {
    name: "PMD",
    names: &["http:pmd", "pmd", "github:pmd/pmd", "ubi:pmd/pmd"],
    beside: Beside::Address(
        "\
[tools.\"http:pmd\"]
version = \"7.31.0\"
url = \"https://github.com/pmd/pmd/releases/download/pmd_releases%2F{{version}}/pmd-dist-{{version}}-bin.zip\"
checksum = \"sha256:bbffa3d79e76af8079b2c879ef47d1dff083f42b15384d08b54b15263c077925\"
bin_path = \"pmd-bin-{{version}}/bin\"",
    ),
    release: three_numbers,
};

/// The same.
pub const CHECKSTYLE: Pinned = Pinned {
    name: "Checkstyle",
    names: &[
        "http:checkstyle",
        "checkstyle",
        "github:checkstyle/checkstyle",
        "ubi:checkstyle/checkstyle",
    ],
    beside: Beside::Address(
        "\
[tools.\"http:checkstyle\"]
version = \"14.6.0\"
url = \"https://github.com/checkstyle/checkstyle/releases/download/checkstyle-{{version}}/checkstyle-{{version}}-all.jar\"
checksum = \"sha256:4d412c8a0e3f20bd050ff7fa9e402ec18465daf7d67de5c466ddd9591e910891\"",
    ),
    release: two_numbers,
};

/// A plug-in of pytest, by its name on Python's package index. `names` holds that name alone.
pub fn plugin<'n>(name: &'n str, names: &'n [&'n str]) -> Pinned<'n> {
    Pinned {
        name,
        names,
        beside: Beside::ForTests,
        release: one_release,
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

/// Python's package index takes any count of numbers, and words such as `rc1` behind them. A range
/// starts with a sign or holds a space or a `*`.
fn one_release(pin: &str) -> Option<String> {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || ".+!-".contains(letter);
    let is_one = pin.starts_with(|first: char| first.is_ascii_digit()) && pin.chars().all(is_plain);
    is_one.then(|| pin.into())
}

pub fn three_numbers(pin: &str) -> Option<String> {
    let numbers = numbers(pin)?;
    (numbers.len() == 3).then(|| pin.into())
}

/// For a tool whose releases have two numbers or three: Gradle's 9.1 is another than its 9.1.1.
fn two_numbers(pin: &str) -> Option<String> {
    let numbers = numbers(pin)?;
    (2..=3).contains(&numbers.len()).then(|| pin.into())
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
pub struct Source {
    pub file: String,
    /// Every version it names, exact or not.
    pub named: Vec<String>,
}

impl Source {
    /// The names that are one release.
    pub fn exact(&self, release: fn(&str) -> Option<String>) -> Vec<String> {
        let named = self.named.iter();
        named.filter_map(|pin| release(pin)).collect()
    }

    pub fn named(&self) -> String {
        self.named.join(" ")
    }
}

pub type Reader = fn(&str, &[&str]) -> Result<Vec<String>, String>;

const RUSTUP: [(&str, Reader); 2] = [
    ("rust-toolchain", |text, _| legacy_toolchain(text)),
    ("rust-toolchain.toml", |text, _| toolchain(text)),
];

pub const MISE: [(&str, Reader); 4] = [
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
            Self::Nothing | Self::Address(_) => Vec::new(),
            Self::Wrapper(file) => named(&[(file, |text, _| Ok(distribution(text)))]),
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
pub fn read_all(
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
    /// Whether a tracked file names it, at one release or not.
    pub fn is_named(&self, root: &Path, tracked: &[File]) -> bool {
        let sources = self.sources(root, tracked);
        sources.is_ok_and(|sources| !sources.is_empty())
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
                let release = version.unwrap_or("<three numbers, such as 1.97.0>");
                let write = if is_rust {
                    format!(
                        "`channel = \"{release}\"` under `[toolchain]` in rust-toolchain.toml, \
                         and commit it"
                    )
                } else if self.beside == Beside::ForTests {
                    let release = version.unwrap_or("<its version>");
                    format!(
                        "have the project's lock name it, or write `{name}=={release}` in \
                         {LIST}, install from that file and commit it"
                    )
                } else {
                    let key = match self.names[0] {
                        key if key.contains(':') => format!("\"{key}\""),
                        key => key.into(),
                    };
                    format!("`{key} = \"{release}\"` under `[tools]` in mise.toml, and commit it")
                };
                let write = match self.beside {
                    Beside::Address(pin) => {
                        format!("pin it in mise.toml as here, and commit it:\n{pin}")
                    }
                    _ => write,
                };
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

/// The release in the address of a wrapper's settings, such as
/// `distributionUrl=https\://services.gradle.org/distributions/gradle-9.1.0-bin.zip`.
fn distribution(text: &str) -> Vec<String> {
    let lines = text.lines().filter_map(|line| line.trim().split_once('='));
    let address = lines.filter(|(name, _)| name.trim() == "distributionUrl");
    let release = address.filter_map(|(_, address)| {
        let file = address.trim().rsplit('/').next()?;
        let name = ["apache-maven-", "gradle-"]
            .iter()
            .find_map(|start| file.strip_prefix(start))?;
        let release = ["-bin.zip", "-all.zip", "-bin.tar.gz"]
            .iter()
            .find_map(|end| name.strip_suffix(end))?;
        Some(release.into())
    });
    release.collect()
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
pub fn versions(entry: &Value) -> Vec<String> {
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
mod tests {
    use toml::Table;

    use super::*;
    use crate::model_pins::{TLA2TOOLS, tla2tools};

    /// The gate has mise install these on each system before it judges a change, so a pin that stands
    /// here is one that mise installs. A test that asked mise itself would need the network.
    const OWN: &str = include_str!("../../../mise.toml");
    const LOCK: &str = include_str!("../../../mise.lock");
    const GUIDE: &str = include_str!("../../../docs/usage.md");
    const GATE: &str = include_str!("../../../.github/workflows/gate.yml");
    const MAIN: &str = include_str!("../../../.github/workflows/main.yml");
    const MAC_CHECK: &str = include_str!("../../../scripts/mac-check.sh");
    /// Every tool that mise installs. rustup installs Rust.
    const FROM_MISE: [&Pinned; 18] = [
        &SHFMT,
        &SHELLCHECK,
        &NEXTEST,
        &BATS,
        &LLVM_COV,
        &SEMVER_CHECKS,
        &BASHCOV,
        &BETTERLEAKS,
        &JAVA,
        &PYTHON,
        &RUFF,
        &BLACK,
        &MYPY,
        &MAVEN,
        &GRADLE,
        &GOOGLE_JAVA_FORMAT,
        &PMD,
        &CHECKSTYLE,
    ];

    /// What only a project's own files bring, whose fixes name no line of mise's.
    const FROM_THE_PROJECT: [&Pinned; 2] = [&PYTEST, &COVERAGE_PY];

    fn tools(toml: &str) -> Table {
        match table(toml).map(|mut file| file.remove("tools")) {
            Ok(Some(Value::Table(tools))) => tools,
            read => panic!("{read:?} in {toml}"),
        }
    }

    /// Lines such as `bats = "1.14.0"`, as they stand under `[tools]`.
    fn lines<'t>(lines: impl Iterator<Item = &'t str>) -> Table {
        tools(&format!(
            "[tools]\n{}",
            lines.collect::<Vec<_>>().join("\n")
        ))
    }

    /// What the fixes write for a project that pins nothing.
    fn from_the_fixes() -> Table {
        let written = |state: State| state.fix.unwrap().write;
        let none = Path::new("");
        let fixes =
            FROM_MISE.map(|tool| written(tool.judge(none, &[], Ok("1.0.0".into()), "", "")));
        let (blocks, fixes): (Vec<_>, Vec<_>) =
            fixes.into_iter().partition(|fix| fix.contains("\n[tools."));
        let mut pins = lines(fixes.iter().filter_map(|fix| fix.split('`').nth(1)));
        let file = written(tla2tools(none, &[], Err(String::new()), ""));
        for block in blocks.iter().chain([&file]) {
            pins.extend(tools(block.split_once('\n').unwrap().1));
        }
        pins
    }

    fn from_the_guide() -> Table {
        let rows = GUIDE.lines();
        let rows = rows.filter_map(|row| row.split_once(" under `[tools]` in `mise.toml`"));
        let mut pins = lines(rows.flat_map(|(pins, _)| pins.split('`').skip(1).step_by(2)));
        let blocks = GUIDE.split("```toml\n").skip(1);
        let blocks = blocks.filter_map(|block| block.split("```").next());
        for block in blocks.filter(|block| block.starts_with("[tools.")) {
            pins.extend(tools(block));
        }
        pins
    }

    // Piece 46 of the build plan: two fixes named a pin that mise could not install.
    #[test]
    fn each_pin_that_dod_names_is_one_that_its_own_gate_installs() {
        let source = include_str!("pins.rs")
            .lines()
            .filter(|line| line.starts_with("pub const "));
        let declared = source.filter(|line| line.contains(": Pinned = ")).count();
        assert_eq!(
            FROM_MISE.len() + FROM_THE_PROJECT.len() + [RUST].len(),
            declared,
            "FROM_MISE leaves out a tool"
        );

        let own = tools(OWN);
        let (fixes, guide) = (from_the_fixes(), from_the_guide());
        for (name, pin) in &guide {
            assert_eq!(
                own.get(name),
                Some(pin),
                "{name} in mise.toml and in docs/usage.md"
            );
        }
        // Each name of the guide is in mise.toml by now, so each name of the fixes is too.
        let names = |pins: &Table| pins.keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&fixes), names(&guide), "the fixes and docs/usage.md");
        // Their fixes hold a version, an address and a checksum too.
        for file in [TLA2TOOLS[0], PMD.names[0], CHECKSTYLE.names[0]] {
            assert_eq!(
                fixes.get(file),
                guide.get(file),
                "the fix for {file} and docs/usage.md"
            );
        }
    }

    // Issue #167: the gate installs with `mise install --locked`, which stops at a Python tool whose
    // packages are not in the lock. A plain `mise install` takes such a tool all the same.
    #[test]
    fn each_python_tool_of_mise_has_its_packages_in_the_lock() {
        let locked = tools(LOCK);
        let pinned = tools(OWN);
        let pinned: Vec<_> = pinned
            .iter()
            .filter(|(name, _)| name.starts_with("pipx:"))
            .collect();
        assert!(!pinned.is_empty(), "{OWN}");
        for (name, pin) in pinned {
            let entries = locked.get(name).and_then(Value::as_array);
            let has_packages = entries.into_iter().flatten().any(|entry| {
                versions(entry) == versions(pin) && entry.get("uv").is_some_and(Value::is_table)
            });
            assert!(
                has_packages,
                "mise.lock holds no packages for {name} = {pin}. Run `mise lock {name}`"
            );
        }
    }

    // Issue #137: an older mise can fail the install of bats, and dod's own gate and Mac check install bats.
    #[test]
    fn the_gate_installs_with_the_mise_that_the_guide_asks_for() {
        let release = |text: &str, before: &str| -> Vec<u32> {
            let (_, after) = text.split_once(before).expect(before);
            let version = after.split_whitespace().next().unwrap();
            version
                .split('.')
                .map(|part| part.parse().unwrap())
                .collect()
        };
        let asked = release(GUIDE, "keeps a `mise.lock` needs mise ");
        let step = |workflow: &'static str| {
            let step = workflow.split_once("jdx/mise-action@");
            step.expect("no step for mise").1
        };
        let installs = [
            ("gate.yml", release(step(GATE), "version: ")),
            ("main.yml", release(step(MAIN), "version: ")),
            ("mac-check.sh", release(MAC_CHECK, "\nmise=")),
        ];
        for (file, installed) in installs {
            assert!(
                installed >= asked,
                "{file}: {installed:?} is older than {asked:?}"
            );
        }
    }
}
