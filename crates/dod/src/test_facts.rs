//! What the sources say of the tests in them: which check nothing, which wait a fixed time, and
//! which unit tests start a program. A name stands for every function that has it, so one that is
//! told wrongly is left out rather than named.

use std::collections::BTreeSet;

use dod_core::Language;

use crate::languages;
use crate::marks::Function;
use crate::sources::{Files, Read, Sources};

/// A test by its file, its line and its name.
pub fn named(file: &str, test: &Function) -> String {
    format!("{file}:{} {}", test.at, test.path.join("::"))
}

/// Each test of main, with the file of main that holds it and the test that it is in the change. One
/// of the same name that is new in another file is the same test, moved.
pub fn paired<'a>(sources: &'a Sources) -> Vec<(&'a Read, &'a Function, Option<Placed<'a>>)> {
    let mut new: Vec<Placed> = Vec::new();
    for (file, read) in &sources.change {
        let old = sources.main.get(file);
        let is_old = |test: &Function| {
            old.is_some_and(|old| old.source.tests().any(|one| one.path == test.path))
        };
        let added = read.source.tests().filter(|test| !is_old(test));
        new.extend(added.map(|test| (file.as_str(), test)));
    }
    let mut paired = Vec::new();
    for (file, read) in &sources.main {
        let own = sources.change.get(file);
        for test in read.source.tests() {
            let mut same = own.into_iter().flat_map(|own| own.source.tests());
            let same = same.find(|one| one.path == test.path);
            let moved = || {
                let at = new.iter().position(|(_, one)| one.name() == test.name())?;
                Some(new.remove(at))
            };
            let now = same.map(|one| (file.as_str(), one)).or_else(moved);
            paired.push((read, test, now));
        }
    }
    paired
}

/// A test, and the file it stands in.
type Placed<'a> = (&'a str, &'a Function);

/// The tests that main has pass when they do not panic, and the change when they do.
pub fn turned_to_panic(sources: &Sources) -> Vec<String> {
    let pairs = paired(sources).into_iter();
    let turned = pairs
        .filter_map(|(_, old, new)| new.filter(|(_, new)| new.should_panic && !old.should_panic));
    turned.map(|(file, test)| named(file, test)).collect()
}

/// Whether a file stands where tests do, by its path alone.
pub fn is_of_tests(path: &str) -> bool {
    const FOLDERS: [&str; 7] = [
        "__tests__",
        "benches",
        "e2e",
        "spec",
        "specs",
        "test",
        "tests",
    ];
    const ENDS: [&str; 8] = [
        "_test", "_tests", ".test", "-test", "_spec", ".spec", "Test", "Tests",
    ];
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let is_named = name.ends_with(".bats")
        || stem.starts_with("test_")
        || ["test", "tests"].contains(&stem)
        || ENDS.iter().any(|end| stem.ends_with(end));
    is_named || folders.split('/').any(|folder| FOLDERS.contains(&folder))
}

/// The tests that nothing can fail but a crash of the code.
pub fn check_nothing(files: &Files) -> Vec<String> {
    let mut nothing = Vec::new();
    for language in languages::TESTED {
        let functions = || of(files, language);
        let own: BTreeSet<&str> = functions().map(|(_, one)| one.name()).collect();
        // Any other command of a Shell test ends it when it fails.
        let is_command = |name: &str| language == Language::Shell && !own.contains(name);
        let by_itself = |file: &str, one: &Function| {
            let is_of_tests = one.is_for_tests || is_of_tests(file) || language == Language::Shell;
            one.asserts || one.checks && is_of_tests || one.mentions.iter().any(|m| is_command(m))
        };
        let checking = reached(functions, by_itself);
        let tests = functions().filter(|(_, one)| one.is_test);
        let unchecked = tests.filter(|(file, one)| {
            let calls_one = one.mentions.iter().any(|name| checking.contains(&**name));
            !by_itself(file, one) && !calls_one
        });
        nothing.extend(unchecked.map(|(file, one)| named(file, one)));
    }
    nothing
}

/// The names of the functions that do something, or that call one that does.
fn reached<'f, I: Iterator<Item = (&'f str, &'f Function)>>(
    functions: impl Fn() -> I,
    does: impl Fn(&str, &Function) -> bool,
) -> BTreeSet<&'f str> {
    let helpers = || functions().filter(|(_, one)| !one.is_test);
    let by_itself = helpers().filter(|(file, one)| does(file, one));
    let mut reached: BTreeSet<&str> = by_itself.map(|(_, one)| one.name()).collect();
    loop {
        let calls_one = |one: &Function| one.mentions.iter().any(|name| reached.contains(&**name));
        let more: Vec<&str> = helpers()
            .filter(|(_, one)| !reached.contains(one.name()) && calls_one(one))
            .map(|(_, one)| one.name())
            .collect();
        if more.is_empty() {
            return reached;
        }
        reached.extend(more);
    }
}

/// Where test code waits a fixed time.
pub fn sleeps(files: &Files) -> Vec<String> {
    let mut sleeps = Vec::new();
    for (file, read) in files {
        let functions = read.source.functions.iter();
        let of_tests = functions.filter(|one| one.is_for_tests || is_of_tests(file));
        let lines: BTreeSet<usize> = of_tests
            .flat_map(|one| one.sleeps.iter().copied())
            .collect();
        sleeps.extend(lines.iter().map(|line| format!("{file}:{line}")));
    }
    sleeps
}

/// The unit tests whose source starts a program: those of Rust that stand beside the code, and
/// those of bats in the files and folders that the unit layer runs.
pub fn starting(files: &Files, unit: &[String]) -> Vec<String> {
    let mut starting = Vec::new();
    for (file, read) in files
        .iter()
        .filter(|(file, read)| is_unit(file, read, unit))
    {
        let functions = || read.source.functions.iter().map(|one| (file.as_str(), one));
        let helpers = reached(functions, |_, one| {
            one.is_for_tests && !one.starts.is_empty()
        });
        let tests = read.source.tests();
        let starts = tests.filter(|one| {
            let calls_one = one.mentions.iter().any(|name| helpers.contains(&**name));
            !one.starts.is_empty() || calls_one
        });
        starting.extend(starts.map(|one| named(file, one)));
    }
    starting
}

fn is_unit(file: &str, read: &Read, unit: &[String]) -> bool {
    match read.language {
        Language::Rust => !file
            .split('/')
            .any(|folder| ["benches", "examples", "tests"].contains(&folder)),
        Language::Shell | Language::Python => unit.iter().any(|path| {
            let path = path.trim_start_matches("./").trim_end_matches('/');
            let below = file.strip_prefix(path);
            path == "." || below.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        }),
    }
}

fn of(files: &Files, language: Language) -> impl Iterator<Item = (&str, &Function)> {
    let files = files
        .iter()
        .filter(move |(_, read)| read.language == language);
    files.flat_map(|(file, read)| read.source.functions.iter().map(|one| (file.as_str(), one)))
}
