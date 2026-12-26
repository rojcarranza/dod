//! Takes out of a copy's own cargo configuration what would keep the linter or the compiler from
//! judging the code. Clippy's levels belong in `[lints]` and its limits in `clippy.toml`, where
//! main's stand beside the change's.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::llvm_cov;
use crate::sides::{Tree, put};

#[derive(Default)]
pub struct Sealed {
    /// The flags that turn a lint on. They stay, and main's count for the change too.
    pub strict: Vec<String>,
    /// What was taken out and would have turned a finding off.
    pub dropped: Vec<String>,
    /// What was taken out and would have changed which tests run, whether one does, or what is
    /// known of the lines they ran.
    pub tests: Vec<String>,
    /// What would have had cargo-nextest run a failed test again.
    pub retries: Vec<(String, String)>,
}

pub fn seal(tree: &Tree) -> Result<Sealed, String> {
    let folders: BTreeSet<&Path> = tree
        .tracked
        .iter()
        .flat_map(|name| Path::new(name).ancestors().skip(1))
        .collect();
    let mut left: Vec<PathBuf> = folders
        .iter()
        .flat_map(|folder| {
            ["config", "config.toml"].map(|name| tree.root.join(folder).join(".cargo").join(name))
        })
        .collect();
    let mut sealed = Sealed::default();
    let mut read = BTreeSet::new();
    while let Some(path) = left.pop() {
        // A folder may be a link, so a file is known by its real name.
        let Ok(path) = path.canonicalize() else {
            continue;
        };
        let Ok(name) = path.strip_prefix(&tree.root) else {
            continue;
        };
        let name = name.to_string_lossy().into_owned();
        // A file that is no TOML stays as it is, and cargo refuses it.
        let table = std::fs::read_to_string(&path).map(|text| text.parse::<Table>());
        let (true, Ok(Ok(mut table))) = (read.insert(path.clone()), table) else {
            continue;
        };
        take_out(&mut table, &name, &mut sealed);
        let folder = path.parent().unwrap_or(&tree.root);
        left.extend(includes(&table).into_iter().map(|file| folder.join(file)));
        put(&tree.root, &name, table.to_string())?;
    }
    Ok(sealed)
}

/// The other files a configuration reads: one name, or a list of names or of tables with `path`.
fn includes(table: &Table) -> Vec<String> {
    let name = |entry: &Value| {
        let path = entry.get("path").unwrap_or(entry);
        path.as_str().map(String::from)
    };
    match table.get("include") {
        Some(Value::Array(entries)) => entries.iter().filter_map(name).collect(),
        Some(entry) => name(entry).into_iter().collect(),
        None => Vec::new(),
    }
}

fn take_out(table: &mut Table, file: &str, sealed: &mut Sealed) {
    if let Some(Value::Table(build)) = table.get_mut("build") {
        // A program in the compiler's place may read nothing and report no fault.
        for key in ["rustc", "rustc-wrapper", "rustc-workspace-wrapper"] {
            build.remove(key);
        }
    }
    if let Some(Value::Table(env)) = table.get_mut("env") {
        let clippys: Vec<String> = env
            .keys()
            .filter(|name| name.starts_with("CLIPPY_"))
            .cloned()
            .collect();
        for name in clippys {
            env.remove(&name);
            sealed
                .dropped
                .push(format!("{file} sets {name}, which dod does not follow"));
        }
        let runners = ["NEXTEST", "PROPTEST_"];
        env.retain(|name, value| {
            let mut runners = runners.iter().chain(&llvm_cov::VARIABLES);
            let is_kept = !runners.any(|start| name.starts_with(start));
            if !is_kept {
                let saw = format!("{file} sets {name}, which dod does not follow");
                sealed.tests.push(saw);
            }
            let given = value.get("value").unwrap_or(value).as_str();
            if name == "NEXTEST_RETRIES" && given != Some("0") {
                sealed.retries.push((file.into(), name.to_string()));
            }
            is_kept
        });
    }
    if let Some(Value::Table(targets)) = table.get_mut("target") {
        // A program started in place of each test may pass and run none.
        for (target, settings) in targets.iter_mut() {
            let settings = settings.as_table_mut();
            if settings.is_some_and(|settings| settings.remove("runner").is_some()) {
                sealed.tests.push(format!(
                    "{file} sets a runner for {target}, which dod does not follow"
                ));
            }
        }
    }
    flags(table, file, sealed);
}

/// `rustflags` stand under `build` and under each target.
fn flags(table: &mut Table, file: &str, sealed: &mut Sealed) {
    for (key, value) in table.iter_mut() {
        if let Value::Table(inner) = value {
            flags(inner, file, sealed);
        } else if key == "rustflags" {
            let kept = keep(&words(value), file, sealed);
            *value = Value::Array(kept.into_iter().map(Value::String).collect());
        }
    }
}

fn words(value: &Value) -> Vec<String> {
    match value {
        Value::Array(flags) => flags
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect(),
        _ => value
            .as_str()
            .unwrap_or_default()
            .split_whitespace()
            .map(String::from)
            .collect(),
    }
}

fn keep(flags: &[String], file: &str, sealed: &mut Sealed) -> Vec<String> {
    /// The short form, the long one, and whether it turns findings on.
    const LEVELS: [(&str, &str, bool); 6] = [
        ("-A", "--allow", false),
        ("-W", "--warn", true),
        ("-D", "--deny", true),
        ("-F", "--forbid", true),
        ("--force-warn", "--force-warn", true),
        ("--cap-lints", "--cap-lints", false),
    ];
    let mut kept = Vec::new();
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        // It could file the lines that ran in one source under another's name.
        if let Some(rest) = flag.strip_prefix("--remap-path-prefix") {
            let paths = match rest {
                "" => flags.next().map_or("", String::as_str),
                rest => rest.trim_start_matches('='),
            };
            sealed.tests.push(format!(
                "{file} passes `--remap-path-prefix {paths}` to the compiler, which dod does not \
                 follow"
            ));
            continue;
        }
        // `@file` names a file of more flags.
        let named = if flag.starts_with('@') {
            Some((flag.as_str(), "", false))
        } else {
            LEVELS.iter().find_map(|(short, long, strict)| {
                let rest = flag
                    .strip_prefix(long)
                    .or_else(|| flag.strip_prefix(short))?;
                Some((*short, rest.trim_start_matches('='), *strict))
            })
        };
        let Some((level, rest, strict)) = named else {
            kept.push(flag.clone());
            continue;
        };
        let lint = match rest {
            "" if !flag.starts_with('@') => flags.next().map_or("", String::as_str),
            rest => rest,
        };
        if strict {
            kept.extend([level.to_string(), lint.to_string()]);
            sealed.strict.extend(["-W".to_string(), lint.to_string()]);
        } else {
            let flag = format!("{level} {lint}");
            sealed.dropped.push(format!(
                "{file} passes `{}` to the compiler, which dod does not follow",
                flag.trim_end()
            ));
        }
    }
    kept
}
