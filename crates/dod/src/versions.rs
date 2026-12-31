//! The versions that a project's own files give, and the tags that name one.

use dod_core::{Given, is_version_file};
use toml::{Table, Value};

use crate::toml_text::table;

const PYPROJECT: &str = "pyproject.toml";

/// The files that may give a version, by what they hold.
#[derive(Default)]
pub struct Versions {
    pub given: Vec<Given>,
    /// The files that cannot be read, each with the reason.
    pub unread: Vec<(String, String)>,
    /// Whether the files at the root gave them.
    pub at_root: bool,
}

/// What the files at the root give is the project's version. Only where they give none does every
/// other file count, so that a crate's own number or a test's small project is no release.
pub fn versions(tracked: &[String], read: impl Fn(&str) -> Result<String, String>) -> Versions {
    let files = tracked.iter().filter(|path| is_version_file(path));
    let (root, inner): (Vec<_>, Vec<_>) = files.partition(|path| !path.contains('/'));
    let mut found = of(&root, &read);
    found.at_root = !found.given.is_empty() || !found.unread.is_empty();
    if found.at_root {
        found
    } else {
        of(&inner, &read)
    }
}

fn of(files: &[&String], read: &impl Fn(&str) -> Result<String, String>) -> Versions {
    let mut found = Versions::default();
    for file in files {
        let given = read(file).and_then(|text| match file.rsplit('/').next() {
            Some("Cargo.toml") => cargo(file, &text),
            Some(PYPROJECT) => python(file, &text),
            _ => plain(file, &text),
        });
        match given {
            Ok(given) => found.given.extend(given),
            Err(why) => found.unread.push((file.to_string(), why)),
        }
    }
    found
}

fn cargo(file: &str, text: &str) -> Result<Vec<Given>, String> {
    let manifest = table(text)?;
    let shared = manifest.get("workspace").and_then(|w| w.get("package"));
    let tables = [
        ("[package]", manifest.get("package")),
        ("[workspace.package]", shared),
    ];
    // `version.workspace = true` gives none here: the workspace's own table does.
    let given = |(name, entries): (&str, Option<&Value>)| {
        let version = entries?.get("version")?.as_str()?;
        Some(Given {
            place: format!("{file} {name}"),
            version: version.into(),
        })
    };
    Ok(tables.into_iter().filter_map(given).collect())
}

/// A project that is no package has neither table, and gives none.
fn python(file: &str, text: &str) -> Result<Vec<Given>, String> {
    let manifest = table(text)?;
    let given = of_python(&manifest)
        .into_iter()
        .filter_map(|(name, table)| {
            Some(Given {
                place: format!("{file} [{name}]"),
                version: table.get("version")?.as_str()?.into(),
            })
        });
    let given: Vec<Given> = given.collect();
    let dynamic = manifest
        .get("project")
        .and_then(|project| project.get("dynamic"));
    let mut dynamic = dynamic.and_then(Value::as_array).into_iter().flatten();
    if given.is_empty() && dynamic.any(|name| name.as_str() == Some("version")) {
        return Err(
            "its version is dynamic, so only a build knows it. Give it as `version` under \
             [project]"
                .into(),
        );
    }
    Ok(given)
}

/// The tables that may name a package of Python and its version: that of the standard, and that of
/// Poetry before 2.0.
fn of_python(manifest: &Table) -> Vec<(&'static str, &Value)> {
    let poetry = manifest.get("tool").and_then(|tool| tool.get("poetry"));
    let tables = [
        ("project", manifest.get("project")),
        ("tool.poetry", poetry),
    ];
    let tables = tables.into_iter();
    tables
        .filter_map(|(name, table)| Some((name, table?)))
        .collect()
}

fn plain(file: &str, text: &str) -> Result<Vec<Given>, String> {
    let version = first(text).ok_or("it holds no version such as 1.2.3")?;
    Ok(vec![Given {
        place: file.into(),
        version: version.into(),
    }])
}

/// The first word of a text that reads as a version, without a leading `v`. A number with no dot
/// counts only when it is the one word there is, since it may be a year.
pub fn first(text: &str) -> Option<&str> {
    let mut words = text
        .split(|c: char| c.is_whitespace() || "/(),;:'\"`".contains(c))
        .map(|word| word.trim_end_matches('.'))
        .map(|word| word.strip_prefix(['v', 'V']).unwrap_or(word))
        .filter(|word| !word.is_empty());
    let numbered = |word: &&str| word.starts_with(|c: char| c.is_ascii_digit());
    let alone = words.clone().next().filter(|_| words.clone().count() == 1);
    words
        .find(|word| numbered(word) && word.contains('.'))
        .or(alone.filter(numbered))
}

/// A package that gives a version of its own, and the place that gives it.
pub struct Package {
    pub name: String,
    place: String,
}

/// Packages whose manifest cannot be read are left out, so no tag is taken for theirs.
pub fn packages(tracked: &[String], read: impl Fn(&str) -> Result<String, String>) -> Vec<Package> {
    let package = |file: &String| {
        let is_python = file.rsplit('/').next() == Some(PYPROJECT);
        if !is_python && !file.ends_with("Cargo.toml") {
            return None;
        }
        let manifest: Table = read(file).ok()?.parse().ok()?;
        let tables = match is_python {
            true => of_python(&manifest),
            false => vec![("package", manifest.get("package")?)],
        };
        let mut named = tables.into_iter().filter_map(|(name, package)| {
            package.get("version")?.as_str()?;
            Some(Package {
                name: package.get("name")?.as_str()?.into(),
                place: format!("{file} [{name}]"),
            })
        });
        named.next()
    };
    tracked.iter().filter_map(package).collect()
}

/// Whether a tag names a version: alone, after a `v`, or after a name as in `tool-v1.2.3`. A name
/// that is another package's leaves the tag to that package.
pub fn names(tag: &str, given: &Given, packages: &[Package]) -> bool {
    let Some(before) = tag.strip_suffix(given.version.as_str()) else {
        return false;
    };
    let before = before.strip_suffix(['v', 'V']).unwrap_or(before);
    if before.is_empty() {
        return true;
    }
    before
        .strip_suffix(['-', '/', '@', '_'])
        .is_some_and(|name| {
            let others = |package: &Package| package.name == name && package.place != given.place;
            !packages.iter().any(others)
        })
}
