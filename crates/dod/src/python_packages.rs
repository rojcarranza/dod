//! What a Python project installs, as the files that name an exact version say it: the locks of uv,
//! Poetry and Pipenv, and the lists that pip installs from.

use serde_json::Value;

use crate::toml_text::table;

/// Whether a file is a list for pip, at the root.
pub fn is_list(file: &str) -> bool {
    let name = file.strip_prefix("requirements");
    let name = name.and_then(|name| name.strip_suffix(".txt"));
    name.is_some_and(|name| !name.contains('/') && (name.is_empty() || name.starts_with('-')))
}

/// The lines of a list with no comment, no space around them and none that is empty.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    // A BOM is no part of the first line. An editor on Windows may write one.
    let lines = text.trim_start_matches('\u{feff}').lines();
    let lines = lines.map(|line| {
        let comment = line.match_indices('#').map(|(at, _)| at);
        // pip and pyenv take a `#` for a comment only at the start or behind a space.
        let mut starts = comment.filter(|at| *at == 0 || line[..*at].ends_with([' ', '\t']));
        line[..starts.next().unwrap_or(line.len())].trim()
    });
    lines.filter(|line| !line.is_empty())
}

/// The versions of the packages of these names in `uv.lock` or `poetry.lock`.
pub fn lock(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let table = table(text)?;
    let packages = table.get("package").and_then(toml::Value::as_array);
    let field = |package: &toml::Value, name: &str| {
        let text = package.get(name).and_then(toml::Value::as_str);
        text.map(String::from)
    };
    let packages = packages.into_iter().flatten();
    let named = packages.filter(|package| {
        let name = field(package, "name").map(|name| plain(&name));
        name.is_some_and(|name| names.contains(&&*name))
    });
    Ok(named
        .filter_map(|package| field(package, "version"))
        .collect())
}

/// The same of `Pipfile.lock`, whose groups each hold `"ruff": {"version": "==0.17.8"}`.
pub fn pipfile(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let lock: Value = serde_json::from_str(text)
        // The words of the library name a line and a column, and quote nothing.
        .map_err(|why| format!("line {}: it is no JSON", why.line()))?;
    let groups = lock.as_object().into_iter().flatten();
    let groups = groups.filter(|(name, _)| *name != "_meta");
    let packages = groups.filter_map(|(_, group)| group.as_object()).flatten();
    let named = packages.filter(|(name, _)| names.contains(&&*plain(name)));
    Ok(named
        .filter_map(|(_, package)| package.get("version")?.as_str())
        .map(exact)
        .collect())
}

/// The same of a list for pip, such as `ruff[extra]==0.17.8 ; python_version > "3.9" --hash=...`.
pub fn list(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let named = lines(text).filter_map(|line| {
        let is_name = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        let (name, rest) = line.split_at(line.find(|c| !is_name(c)).unwrap_or(line.len()));
        if !names.contains(&&*plain(name)) {
            return None;
        }
        let rest = rest.trim_start();
        let rest = match rest.strip_prefix('[') {
            Some(extras) => extras.split_once(']').map_or("", |(_, rest)| rest),
            None => rest,
        };
        let version = rest.split(';').next().unwrap_or_default();
        // A hash follows in the same line, or in the next one behind a `\`.
        let version = version.split(" --").next().unwrap_or_default();
        let version = version.trim_end_matches('\\').trim();
        Some(match version {
            "" => "any version".into(),
            version => exact(version),
        })
    });
    Ok(named.collect())
}

/// `==0.17.8` names one version, and each other range stays as it is written.
fn exact(range: &str) -> String {
    let one = range.strip_prefix("===").or(range.strip_prefix("=="));
    one.unwrap_or(range).trim().into()
}

/// A name as Python's package index knows it.
fn plain(name: &str) -> String {
    let mut plain = String::new();
    for letter in name.chars() {
        match letter {
            '-' | '_' | '.' if plain.ends_with('-') => {}
            '-' | '_' | '.' => plain.push('-'),
            letter => plain.push(letter.to_ascii_lowercase()),
        }
    }
    plain
}
