//! Reads what a Python file holds: its skips, the checks that it silences, its tests and its
//! statements. Python's own syntax tree says it, so a text or a comment never counts as code.

use std::path::Path;

use serde::Deserialize;

use crate::code_lines::{Lines, Range};
use crate::marks::{Function, Place, Source};
use crate::python::Python;
use crate::python_settings::is_looser_type;
use crate::test_facts::is_of_tests;

const SCRIPT: &str = include_str!("python_source.py");
const MYPY: &str = "mypy:";

#[derive(Deserialize)]
enum Answer {
    #[serde(rename = "read")]
    Read(Read),
    #[serde(rename = "error")]
    Error(String),
}

/// What a file holds.
#[derive(Deserialize)]
pub struct Read {
    skips: Vec<Held>,
    retries: Vec<Held>,
    silenced: Vec<Held>,
    functions: Vec<Does>,
    pub statements: Vec<Statement>,
}

/// The first and the last line of a statement, and those of its lines that no other one within it
/// holds.
#[derive(Clone, Deserialize)]
pub struct Statement(pub usize, pub usize, pub Vec<usize>);

#[derive(Deserialize)]
struct Held {
    what: String,
    at: usize,
    on: String,
    lacks: Option<String>,
}

#[derive(Deserialize)]
struct Does {
    path: Vec<String>,
    at: usize,
    is_test: bool,
    asserts: bool,
    checks: bool,
    mentions: Vec<String>,
    sleeps: Vec<usize>,
    starts: Vec<usize>,
}

/// Reads each of these files, or says why it cannot be read.
pub fn read(
    python: &Python,
    root: &Path,
    files: &[&str],
) -> Result<Vec<Result<Read, String>>, String> {
    let answers = python.read::<Answer>(SCRIPT, root, files)?.into_iter();
    let read = answers.map(|answer| match answer {
        Answer::Read(read) => Ok(read),
        Answer::Error(why) => Err(why),
    });
    Ok(read.collect())
}

/// Whether a file is there for the tests alone, by its name.
pub fn is_for_tests(name: &str) -> bool {
    is_of_tests(name) || name.rsplit('/').next() == Some("conftest.py")
}

/// Whether no line of a file runs: it holds types alone.
pub fn is_stub(name: &str) -> bool {
    name.ends_with(".pyi")
}

impl Read {
    /// Whether the lines of a file count once any layer runs them, as a test's own do. A name such
    /// as `openapi_spec.py` or a folder `spec` may as well hold the product, so there the file
    /// also has to hold a test.
    pub fn counts_as_test(&self, name: &str) -> bool {
        let (folders, file) = name.rsplit_once('/').unwrap_or(("", name));
        let of_tests = ["__tests__", "benches", "e2e", "test", "tests"];
        let in_tests = folders.split('/').any(|folder| of_tests.contains(&folder));
        let holds_test = || self.functions.iter().any(|one| one.is_test);
        in_tests || file == "conftest.py" || is_for_tests(name) && holds_test()
    }

    pub fn source(&self, name: &str) -> Source {
        let places = |held: &[Held]| held.iter().map(Held::place).collect();
        let functions = self.functions.iter().map(|one| Function {
            path: one.path.clone(),
            at: one.at,
            is_test: one.is_test && is_of_tests(name),
            is_for_tests: is_for_tests(name),
            checks: one.checks,
            asserts: one.asserts,
            mentions: one.mentions.iter().cloned().collect(),
            sleeps: one.sleeps.clone(),
            starts: one.starts.clone(),
            ..Function::default()
        });
        let silenced = self.silenced.iter().filter(|held| held.silences());
        Source {
            skips: places(&self.skips),
            retries: places(&self.retries),
            silenced: silenced.map(Held::place).collect(),
            functions: functions.collect(),
            ..Source::default()
        }
    }

    pub fn lines(&self) -> Lines {
        let mut lines = Lines::default();
        for Statement(first, last, own) in &self.statements {
            let statement: Range = (*first, *last);
            own.iter().for_each(|line| lines.around(*line, statement));
        }
        lines.written = lines.statements.keys().copied().collect();
        lines
    }
}

impl Held {
    fn place(&self) -> Place {
        Place {
            what: self.what.clone(),
            at: self.at,
            on: self.on.clone(),
            lacks: self.lacks.as_deref().map(|lacks| match lacks {
                "a reason" => "a reason",
                _ => "a condition",
            }),
        }
    }

    /// A comment to mypy may ask for more too, as in `# mypy: disallow-any-expr`.
    fn silences(&self) -> bool {
        let Some((_, said)) = self.what.split_once(MYPY) else {
            return true;
        };
        let (key, value) = said.split_once('=').unwrap_or((said, "true"));
        let key = key.trim().replace('-', "_");
        let is_name = ["no_implicit_", "no_site_packages", "no_silence_"];
        let is_name = is_name.iter().any(|start| key.starts_with(start));
        match key.strip_prefix("no_").filter(|_| !is_name) {
            Some(turned) => is_looser_type(turned, "false"),
            None => is_looser_type(&key, value.trim()),
        }
    }
}
