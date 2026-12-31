//! What a Python project installs, as the files that name an exact version say it: the locks of uv,
//! Poetry and Pipenv, and the lists that pip installs from. And what its own files ask for and set.

use serde_json::Value;

use crate::toml_text::table;

/// ruff is a linter too, so its name in a list chooses no formatter: only its settings for one do.
pub const RUFF_FORMAT: &str = "ruff format";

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

/// What `pyproject.toml` itself asks for of the packages of these names: for the project, its extras
/// and its groups, as Python's standards, uv and Poetry write them.
pub fn project(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let root = toml::Value::Table(table(text)?);
    let at = |path: &str| path.split('.').try_fold(&root, |value, key| value.get(key));
    let each = |path| {
        let table = at(path).and_then(toml::Value::as_table);
        table.into_iter().flat_map(toml::Table::values)
    };
    let lists = [at("project.dependencies"), at("tool.uv.dev-dependencies")];
    let lists = lists.into_iter().flatten();
    let lists = lists.chain(each("project.optional-dependencies"));
    let lists = lists.chain(each("dependency-groups"));
    let asked = lists.filter_map(toml::Value::as_array).flatten();
    let asked: Vec<&str> = asked.filter_map(toml::Value::as_str).collect();
    let mut named = list(&asked.join("\n"), names)?;

    let groups = each("tool.poetry.group").filter_map(|group| group.get("dependencies"));
    let tables = [
        at("tool.poetry.dependencies"),
        at("tool.poetry.dev-dependencies"),
    ];
    let tables = tables.into_iter().flatten().chain(groups);
    let tables = tables.filter_map(toml::Value::as_table);
    named.extend(tables.flat_map(|table| keys(table, names)));
    Ok(named)
}

/// The packages of these names that a `Pipfile` asks for, in any of its groups.
pub fn pipfile_lists(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let table = table(text)?;
    let groups = table
        .iter()
        .filter(|(name, _)| !["pipenv", "requires", "scripts"].contains(&name.as_str()));
    let groups = groups.filter_map(|(_, group)| group.as_table());
    Ok(groups.flat_map(|group| keys(group, names)).collect())
}

fn keys(table: &toml::Table, names: &[&str]) -> Vec<String> {
    let keys = table.keys();
    let keys = keys.filter(|key| names.contains(&&*plain(key)));
    keys.cloned().collect()
}

/// The formatters of these names that `pyproject.toml` holds settings for.
pub fn sets(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let table = table(text)?;
    let Some(tools) = table.get("tool").and_then(toml::Value::as_table) else {
        return Ok(Vec::new());
    };
    let ruff = tools.get("ruff").and_then(toml::Value::as_table);
    let mut set = keys(tools, names);
    set.extend(ruff.into_iter().flat_map(|ruff| formats(ruff, names)));
    Ok(set)
}

/// The same of ruff's own settings file.
pub fn ruff_sets(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    Ok(formats(&table(text)?, names).into_iter().collect())
}

fn formats(ruff: &toml::Table, names: &[&str]) -> Option<String> {
    let is_asked = names.contains(&RUFF_FORMAT) && ruff.contains_key("format");
    is_asked.then(|| RUFF_FORMAT.into())
}

/// `==0.17.8` names one version, and each other range stays as it is written.
fn exact(range: &str) -> String {
    let one = range.strip_prefix("===").or(range.strip_prefix("=="));
    one.unwrap_or(range).trim().into()
}

/// A name as Python's package index knows it.
pub fn plain(name: &str) -> String {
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
