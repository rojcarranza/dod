//! Takes out of a copy's own cargo configuration what would keep the linter or the compiler from
//! judging the code. Clippy's levels belong in `[lints]` and its limits in `clippy.toml`, where
//! main's stand beside the change's.

use std::collections::BTreeSet;
use std::path::PathBuf;

use toml::{Table, Value};

use crate::build_settings::{self, Profiles};
use crate::llvm_cov;
use crate::nextest;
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
    /// The flags that take from the tests what a debug build checks. They stay, and are listed.
    pub unchecked: Vec<String>,
    pub profiles: Vec<Profiles>,
}

pub fn seal(tree: &Tree) -> Result<Sealed, String> {
    let mut left: Vec<PathBuf> = tree
        .folders()
        .iter()
        .flat_map(|folder| {
            ["config", "config.toml"].map(|name| tree.root.join(folder).join(".cargo").join(name))
        })
        .collect();
    let mut sealed = Sealed::default();
    let mut read = BTreeSet::new();
    while let Some(path) = left.pop() {
        let Some(name) = tree.real_name(&path) else {
            continue;
        };
        let path = tree.root.join(&name);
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
        for key in [
            "rustc",
            "rustc-wrapper",
            "rustc-workspace-wrapper",
            "rustdoc",
        ] {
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
        env.retain(|name, value| {
            let mut runners = nextest::VARIABLES.iter().chain(&llvm_cov::VARIABLES);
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
    if let Some(Value::Table(profiles)) = table.get("profile") {
        sealed.profiles.push((file.into(), profiles.clone()));
    }
    flags(table, file, sealed);
}

/// `rustflags` stand under `build` and under each target, and so do `rustdocflags`.
fn flags(table: &mut Table, file: &str, sealed: &mut Sealed) {
    for (key, value) in table.iter_mut() {
        if let Value::Table(inner) = value {
            flags(inner, file, sealed);
        } else if key == "rustflags" {
            let words = words(value);
            let unchecked = build_settings::of_flags(&words).into_iter();
            let passes = |flag| format!("{file} passes `{flag}` to the compiler");
            sealed.unchecked.extend(unchecked.map(passes));
            let kept = keep(&words, file, sealed);
            *value = Value::Array(kept.into_iter().map(Value::String).collect());
        } else if key == "rustdocflags" {
            let kept = without_tests(&words(value), file, sealed);
            *value = Value::Array(kept.into_iter().map(Value::String).collect());
        }
    }
}

/// rustdoc's flags without those of its tests, which choose the examples that it compiles and the
/// program that does so, and without a file of more flags.
fn without_tests(flags: &[String], file: &str, sealed: &mut Sealed) -> Vec<String> {
    let mut kept = Vec::new();
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        let is_of_tests = flag.starts_with("--test-");
        if !is_of_tests && !flag.starts_with('@') {
            kept.push(flag.clone());
            continue;
        }
        let mut words = vec![flag.as_str()];
        if is_of_tests && !flag.contains('=') {
            words.extend(flags.next().map(String::as_str));
        }
        sealed.tests.push(format!(
            "{file} passes `{}` to rustdoc, which dod does not follow",
            words.join(" ")
        ));
    }
    kept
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
