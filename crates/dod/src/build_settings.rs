//! What a project's own files say of how cargo builds its tests that takes away what a debug build
//! checks: a test then no longer stops at an overflow or at a failed `debug_assert!`. A project may
//! want that, so each such setting is listed and refuses nothing.

use std::collections::BTreeSet;

use toml::{Table, Value};

use crate::report::Listed;
use crate::sides::Sides;

/// The `[profile]` table of a manifest or of cargo's configuration, with the file's name.
pub type Profiles = (String, Table);

/// The profiles whose own defaults check nothing of a debug build.
const RELEASE: [&str; 2] = ["release", "bench"];

/// Each setting of a profile that the tests are built with. Which file wins where two set one key
/// is left open, so each file counts by itself and none hides what another says.
pub fn of_profiles(files: &[Profiles]) -> Vec<String> {
    let reached = reached(files);
    let mut found = Vec::new();
    for (file, profiles) in files {
        for (name, profile) in profiles {
            if let (true, Some(profile)) = (reached.contains(name.as_str()), profile.as_table()) {
                let place = format!("{file} sets profile.{}", key(name));
                looser(&place, profile, &mut found);
            }
        }
    }
    found
}

/// Cargo builds tests with `test`, which rests on `dev` unless a file has it inherit another. A
/// profile for releases ends the way, since the line that names it is listed.
fn reached(files: &[Profiles]) -> BTreeSet<&str> {
    let mut reached = BTreeSet::new();
    let mut left = vec!["test", "dev"];
    while let Some(name) = left.pop() {
        if RELEASE.contains(&name) || !reached.insert(name) {
            continue;
        }
        let parents = files
            .iter()
            .filter_map(|(_, profiles)| profiles.get(name)?.get("inherits")?.as_str());
        left.extend(parents);
    }
    reached
}

/// `package.<name>` and `build-override` hold the same keys for a part of the build.
fn looser(place: &str, table: &Table, found: &mut Vec<String>) {
    for (name, value) in table {
        let is_looser = match name.as_str() {
            "overflow-checks" | "debug-assertions" => value.as_bool() == Some(false),
            "opt-level" => value.as_integer() != Some(0),
            "inherits" => value.as_str().is_some_and(|name| RELEASE.contains(&name)),
            _ => false,
        };
        let place = format!("{place}.{}", key(name));
        if is_looser {
            found.push(format!("{place} = {value}"));
        } else if let Value::Table(inner) = value {
            looser(&place, inner, found);
        }
    }
}

/// A key as TOML writes it, such as `"*"` for every package.
fn key(name: &str) -> String {
    let is_bare = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    if !name.is_empty() && name.chars().all(is_bare) {
        name.into()
    } else {
        Value::from(name).to_string()
    }
}

/// The same in flags of rustc. Every word is read as if it began an option, so none can stand where
/// dod takes it for the value of the one before.
pub fn of_flags(flags: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for (at, flag) in flags.iter().enumerate() {
        let next = || flags.get(at + 1).map_or("", String::as_str);
        let codegen = if let Some(rest) = flag.strip_prefix("--codegen") {
            Some(rest.strip_prefix('=').unwrap_or_else(next))
        } else if let Some(letters) = flag.strip_prefix('-') {
            // rustc takes letters together, as in `-gO` and `-gCopt-level=3`.
            let takes_none = |c: char| "gOvVh".contains(c);
            let rest = letters.trim_start_matches(takes_none);
            // Without another flag, this turns both checks off too.
            if letters[..letters.len() - rest.len()].contains('O') {
                found.push("-O".into());
            }
            let value = rest.strip_prefix('C');
            value.map(|value| if value.is_empty() { next() } else { value })
        } else {
            None
        };
        found.extend(
            codegen
                .filter(|set| unchecked(set))
                .map(|set| format!("-C {set}")),
        );
    }
    found
}

/// rustc reads `_` in an option's name as `-`.
fn unchecked(codegen: &str) -> bool {
    let (name, value) = codegen.split_once('=').unwrap_or((codegen, ""));
    match name.replace('_', "-").as_str() {
        "overflow-checks" | "debug-assertions" => ["n", "no", "off", "false"].contains(&value),
        "opt-level" => value != "0",
        _ => false,
    }
}

pub fn listed(sides: &Sides) -> Vec<Listed> {
    let main = sides.main.as_ref().ok().map(|main| &main.side.unchecked);
    let of_change = sides.change.unchecked.iter().map(|saw| {
        let beside = match main {
            None => "",
            Some(main) if main.contains(saw) => ", as on main",
            Some(_) => ", unlike on main",
        };
        Listed {
            saw: format!("{saw}{beside}, so a test that fails only in a debug build may pass"),
            write: "take that setting out, or see for yourself that the tests pass without it"
                .into(),
        }
    });
    of_change.collect()
}
