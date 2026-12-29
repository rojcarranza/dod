//! Takes out of a copy's own nextest configuration what would change which tests run, or would
//! count one that did not finish, and finds what would run a failed one again. The configuration of
//! the project wins over the one dod passes.

use std::collections::BTreeSet;

use toml::{Table, Value};

use crate::sides::{Tree, put};

const FILE: &str = ".config/nextest.toml";

/// Returns what was taken out, for the report, and adds each setting that retries to `retries`,
/// with its file.
pub fn seal(tree: &Tree, retries: &mut Vec<(String, String)>) -> Result<Vec<String>, String> {
    let folders = tree.folders();
    let files = folders
        .iter()
        .map(|folder| tree.root.join(folder).join(FILE));
    // A link may give one file more than one place.
    let names: BTreeSet<String> = files.filter_map(|file| tree.real_name(&file)).collect();
    let mut dropped = Vec::new();
    for name in &names {
        // A file that is no TOML stays as it is, and nextest refuses it.
        let text = std::fs::read_to_string(tree.root.join(name)).unwrap_or_default();
        let Ok(mut table) = text.parse::<Table>() else {
            continue;
        };
        let mut tries = Vec::new();
        find_retries(&table, "", &mut tries);
        let tries = tries.into_iter();
        retries.extend(tries.map(|setting| (name.clone(), setting)));
        let mut out = Vec::new();
        take_out(&mut table, &mut out);
        put(&tree.root, name, table.to_string())?;
        out.sort_unstable();
        out.dedup();
        dropped.extend(
            out.iter()
                .map(|key| format!("{name} sets {key}, which dod does not follow")),
        );
    }
    Ok(dropped)
}

/// A profile, each of its overrides and nextest's older names for one hold `retries`, which is a
/// count or a table with one.
fn find_retries(table: &Table, of: &str, tries: &mut Vec<String>) {
    for (key, value) in table {
        let key = if of.is_empty() {
            key.clone()
        } else {
            format!("{of}.{key}")
        };
        let entries = value.as_array().map_or(&[][..], Vec::as_slice);
        let tables = entries.iter().chain([value]).filter_map(Value::as_table);
        if !key.ends_with(".retries") {
            tables.for_each(|table| find_retries(table, &key, tries));
        } else if value.get("count").unwrap_or(value).as_integer() != Some(0) {
            tries.push(format!("{key} = {value}"));
        }
    }
}

fn take_out(table: &mut Table, out: &mut Vec<&'static str>) {
    // Both say where the report goes, which dod has to know.
    table.remove("store");
    let Some(Value::Table(profiles)) = table.get_mut("profile") else {
        return;
    };
    for profile in profiles.iter_mut().filter_map(|(_, it)| it.as_table_mut()) {
        settings(profile, out);
        for list in ["overrides", "scripts"] {
            let Some(Value::Array(entries)) = profile.get_mut(list) else {
                continue;
            };
            let entries = entries.iter_mut().filter_map(Value::as_table_mut);
            entries.for_each(|entry| settings(entry, out));
        }
    }
}

/// A profile and each of its overrides hold the same settings.
fn settings(table: &mut Table, out: &mut Vec<&'static str>) {
    table.remove("junit");
    // A wrapper is started in place of the test, and may pass without it.
    for key in ["default-filter", "run-wrapper", "list-wrapper"] {
        if table.remove(key).is_some() {
            out.push(key);
        }
    }
    // It may say that a test which ran out of time passed.
    if let Some(Value::Table(slow)) = table.get_mut("slow-timeout")
        && slow.remove("on-timeout").is_some()
    {
        out.push("slow-timeout.on-timeout");
    }
}
