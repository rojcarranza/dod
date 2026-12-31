//! The rule that fixes bring tests: a change to code that changes no test is listed.

use std::collections::{HashMap, HashSet};

use dod_core::{Language, Status, fixes_status, is_rust};

use crate::check::Outcome;
use crate::contents::{Content, Contents, File, Main, Reader};
use crate::files::Project;
use crate::report::{Check, Listed, timed};
use crate::sources::Sources;
use crate::test_facts::is_of_tests;
use crate::{languages, tlc};

pub const RULE: &str = "fixes bring tests";

pub fn check(project: &Project, contents: &Contents, sources: &Sources) -> Result<Check, String> {
    let (judged, ran) = timed(|| match &contents.main {
        Ok(main) => judge(project, contents, main, sources),
        Err(why) => Ok((Outcome::no_main(fixes_status(None), why), Vec::new())),
    });
    let (outcome, files) = judged?;
    let version = Some(env!("CARGO_PKG_VERSION").into());
    Ok(outcome.check(RULE, ("dod", version), files, Some(ran)))
}

/// A file that the change adds, edits or deletes.
struct Touched {
    name: String,
    is_code: bool,
    /// Whether it is a file of tests, and more of it changes than comments.
    is_test: bool,
}

fn judge(
    project: &Project,
    contents: &Contents,
    main: &Main,
    sources: &Sources,
) -> Result<(Outcome, Vec<String>), String> {
    let touched = touched(project, contents, main, sources)?;
    let is_code: Vec<bool> = touched.iter().map(|file| file.is_code).collect();
    let status = fixes_status(Some(&is_code));
    let names = touched.iter().map(|file| file.name.clone()).collect();
    if status == Status::DoesNotApply {
        return Ok((
            Outcome::new(status, "the change edits no code".into()),
            names,
        ));
    }
    let code = touched.iter().filter(|file| file.is_code);
    let (tests, code): (Vec<_>, Vec<_>) = code.partition(|file| is_of_tests(&file.name));
    let changed = touched.iter().filter(|file| file.is_test).count() + rust_tests(sources);
    let mut outcome = Outcome::new(
        status,
        format!(
            "code files that the change edits: {}, changed tests: {changed}",
            code.len() + tests.len()
        ),
    );
    if changed == 0 && !code.is_empty() {
        let code: Vec<&str> = code.iter().map(|file| file.name.as_str()).collect();
        outcome.listed.push(Listed {
            saw: format!("a change to code that changes no test: {}", code.join(", ")),
            write: "add a test that fails without the change, or say in the change why it needs \
                    none"
                .into(),
        });
    }
    Ok((outcome, names))
}

fn touched(
    project: &Project,
    contents: &Contents,
    main: &Main,
    sources: &Sources,
) -> Result<Vec<Touched>, String> {
    let on_main: HashMap<&str, &File> = main.files.iter().map(|f| (f.name.as_str(), f)).collect();
    let mut reader = Reader::open(project)?;
    let mut touched = Vec::new();
    let mut kept = HashSet::new();
    for file in &contents.change {
        let old = main.moved.get(&file.name).unwrap_or(&file.name);
        let old = on_main.get(old.as_str()).copied();
        kept.extend(old.map(|old| old.name.as_str()));
        if file.content != Content::Edited && old.is_some_and(|old| old.content == file.content) {
            continue;
        }
        let content = reader.read(file)?;
        let old = old.map(|old| reader.read(old)).transpose()?;
        if old.as_ref() == Some(&content) {
            continue;
        }
        let read = sources.change.get(&file.name);
        let is_rust = is_rust(&file.name) || read.is_some_and(|r| r.language == Language::Rust);
        let is_changed = code(is_rust, &content) != code(is_rust, &old.unwrap_or_default());
        touched.push(Touched {
            name: file.name.clone(),
            is_code: languages::is_code(&file.name, &content) || read.is_some(),
            is_test: is_changed && is_test(&file.name, &content),
        });
    }
    for file in main.files.iter().filter(|file| !kept.contains(&*file.name)) {
        touched.push(Touched {
            name: file.name.clone(),
            is_code: languages::is_code(&file.name, &reader.read(file)?)
                || sources.main.contains_key(&file.name),
            is_test: false,
        });
    }
    Ok(touched)
}

/// The lines of a file that hold more than a comment, so that a comment alone is no changed test.
fn code(is_rust: bool, content: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(content);
    let lines = text.lines().map(str::trim).filter(|line| {
        let is_comment = line.starts_with("//") || line.starts_with('#') && !is_rust;
        !line.is_empty() && !is_comment
    });
    lines.map(String::from).collect()
}

fn is_test(name: &str, content: &[u8]) -> bool {
    is_of_tests(name) && !is_prose(name) || tlc::is_config(name, content)
}

fn is_prose(name: &str) -> bool {
    [".adoc", ".md", ".rst"]
        .iter()
        .any(|end| name.ends_with(end))
}

/// The tests that stand beside the code they test and that main has not as they are.
fn rust_tests(sources: &Sources) -> usize {
    let main = sources.main.values().flat_map(|read| read.source.tests());
    let main: HashSet<&str> = main.map(|test| test.code.as_str()).collect();
    let files = sources.change.iter().filter(|(file, _)| !is_of_tests(file));
    let tests = files.flat_map(|(_, read)| read.source.tests());
    tests
        .filter(|test| !test.code.is_empty() && !main.contains(&*test.code))
        .count()
}
