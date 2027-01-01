//! What the rules on tests, skips, silenced checks and coverage ask of Python.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use dod_core::{Hits, Language, Layer};
use serde::Deserialize;

use crate::changed_lines::Edited;
use crate::command_line::is_at;
use crate::coverage::{COVERAGE_PY, Edit, Project, RULE, Ran, files_of};
use crate::coverage_words::release;
use crate::languages;
use crate::marks::Source;
use crate::pins::{self, State};
use crate::python::{Python, clean};
use crate::python_source::{self, Statement, is_stub};
use crate::python_watch::Watch;
use crate::report::Fix;
use crate::sides::Sides;
use crate::sources::Files;
use crate::tested::{Generated, Notes, Noting, Read, Reader, Reading, Tested, Words};
use crate::tests_run::Noted;
use crate::toolchain::text;

const RAN: &str = include_str!("python_ran.py");
/// Each release from this one on takes every setting of dod's. 7.10 has some that know no `fork`.
const OLDEST: (u32, u32) = (7, 11);

pub static PYTHON: Tested = Tested {
    language: Language::Python,
    command,
    skip: "`@pytest.mark.skipif(sys.platform == \"win32\", reason=\"needs a pipe\")`",
    comment: "#",
    generated: Generated {
        none: "write them with Hypothesis, or have each take dod's seeds by \
               `@pytest.mark.parametrize(\"seed\", range(1, 257))`, or move them to another layer",
        none_of_fuzz: "write them with Hypothesis on `st.binary()`, or have each take dod's seeds \
                       by `@pytest.mark.parametrize(\"seed\", range(1, 257))`, or move them to \
                       another layer",
        few: "take out what makes Hypothesis stop before that number, such as `max_examples` or \
              an `assume` that few inputs meet, and give each test that takes dod's seeds all of \
              `range(1, 257)`",
    },
    own_layers: 0,
    notes_itself: true,
    ends_at_a_command: false,
    is_script: true,
    ships_scripts: true,
    is_told_by_tests: false,
    is_unit: is_at,
    words: Words {
        tool: COVERAGE_PY,
        runner: "a layer's command runs",
        counts: || {
            "whatever mark it carries and whatever the project's own settings of coverage.py say"
                .into()
        },
        reader: "Python",
        unreported: "mend what the log names. Where that is coverage.py itself, install it anew",
    },
    hint: |_, _| String::new(),
    reader: |code| {
        let python = code.python.as_ref()?;
        Some(Reader {
            pinned: &pins::PYTHON,
            tool: "Python",
            version: python.tools.python_version(),
        })
    },
    read,
    settle: |_: &mut Files, _| {},
    edits,
    noting,
};

fn command(layer: Layer) -> &'static str {
    match layer {
        Layer::Integration => "pytest tests/integration",
        Layer::Property => "pytest tests/property",
        Layer::EndToEnd => "pytest tests/e2e",
        Layer::Fuzz => "pytest tests/fuzz",
        Layer::Smoke => "pytest tests/smoke",
        Layer::ProgramContract => "pytest tests/contract",
        _ => "pytest tests/unit",
    }
}

fn read(reading: &mut Reading, files: Vec<(String, String)>) -> Vec<Read> {
    let (code, tree) = (reading.code, reading.tree);
    let Some(python) = &code.python else {
        return Vec::new();
    };
    // What a name says of a file is a part of what is read, so one text may be read for two names.
    let key = |(name, text): &(String, String)| (Language::Python, name.clone(), text.clone());
    let new = files
        .iter()
        .filter(|file| !reading.known.contains_key(&key(file)));
    let new: Vec<&(String, String)> = new.collect();
    let names: Vec<&str> = new.iter().map(|(name, _)| name.as_str()).collect();
    // Python starts once for all of them.
    let read = python_source::read(&python.tools, &tree.root, &names);
    let sources: Vec<Result<Source, String>> = match read {
        Ok(all) => {
            let named = all.into_iter().zip(&names);
            named.map(|(one, name)| Ok(one?.source(name))).collect()
        }
        Err(why) => names.iter().map(|_| Err(why.clone())).collect(),
    };
    for (file, source) in new.into_iter().zip(sources) {
        reading.known.insert(key(file), source);
    }
    let files = files.into_iter().map(|(name, text)| {
        let known = (Language::Python, name.clone(), text.clone());
        let source = reading.known.get(&known).cloned();
        (name, text, source.unwrap_or_else(|| Ok(Source::default())))
    });
    files.collect()
}

fn edits(project: &Project, sides: &Sides, edited: &mut Vec<Edited>) -> Vec<Result<Edit, Fix>> {
    let Some(python) = &project.code.python else {
        return Vec::new();
    };
    let own = files_of(Language::Python, project);
    let is_own = |one: &mut Edited| own.contains(&one.name) && !is_stub(&one.name);
    let taken: Vec<Edited> = edited.extract_if(.., is_own).collect();
    let names: Vec<&str> = taken.iter().map(|one| one.name.as_str()).collect();
    let read = match python_source::read(&python.tools, &sides.change.tree.root, &names) {
        Ok(read) => read,
        Err(why) => names.iter().map(|_| Err(why.clone())).collect(),
    };
    let edits = taken.into_iter().zip(read).map(|(one, read)| {
        let is_test = read
            .as_ref()
            .is_ok_and(|read| read.counts_as_test(&one.name));
        let lines = read.map(|read| read.lines());
        Edit::new(Language::Python, one.name, &one.lines, is_test, lines)
    });
    edits.collect()
}

/// What notes the lines of Python that the tests run.
struct Traced<'a> {
    python: &'a Python,
    watch: Watch,
    state: State,
    root: PathBuf,
    /// Every statement of every file, for a line that coverage.py names stands for a whole one.
    statements: BTreeMap<String, Vec<Statement>>,
    /// The lines of the files that the change leaves as they are, for the project's own figure.
    others: Vec<Edit>,
}

fn noting<'a>(
    project: &Project<'a>,
    sides: &'a Sides,
    edits: &[Edit],
) -> Result<Box<dyn Noting + 'a>, String> {
    let python = project.code.python.as_ref();
    let python = &python.ok_or("no Python file is tracked")?.tools;
    let tree = &sides.change.tree;
    let installed = installed(python, &tree.root);
    let found = installed.as_ref().map(|one| one.version.clone());
    let found = found.map_err(String::clone);
    let mut state = pins::COVERAGE_PY.judge(&tree.root, project.tracked, found, RULE, COVERAGE_PY);
    let packages = match &installed {
        Ok(Installed { version, packages }) => {
            if state.fix.is_none() && is_too_old(version) {
                state.fix = Some(too_old(version));
            }
            Some(packages.as_path())
        }
        Err(_) => None,
    };
    let mut others = Vec::new();
    let mut statements = BTreeMap::new();
    if state.fix.is_none() {
        let files = languages::only(Language::Python, project.tracked);
        let is_there = |name: &str| {
            let kind = tree.root.join(name).symlink_metadata();
            !is_stub(name) && kind.is_ok_and(|kind| kind.is_file())
        };
        let names: Vec<&str> = files.iter().map(String::as_str).collect();
        let names: Vec<&str> = names.into_iter().filter(|name| is_there(name)).collect();
        let read = python_source::read(python, &tree.root, &names)?;
        for (name, read) in names.into_iter().zip(read) {
            // One that does not parse has the format check refuse.
            let Ok(read) = read else {
                continue;
            };
            if !edits.iter().any(|edit| edit.name == name) {
                others.push(Edit::unchanged(name.into(), read.lines()));
            }
            statements.insert(name.into(), read.statements);
        }
    }
    Ok(Box::new(Traced {
        python,
        watch: Watch::new(project.root, tree, packages)?,
        state,
        root: tree.root.clone(),
        statements,
        others,
    }))
}

#[derive(Deserialize)]
struct Installed {
    version: String,
    /// The folder that holds it beside other packages.
    packages: PathBuf,
}

fn installed(python: &Python, at: &Path) -> Result<Installed, String> {
    const ASK: &str = "\
import sys
del sys.path[0]
import json, os, coverage
packages = os.path.dirname(os.path.dirname(os.path.abspath(coverage.__file__)))
print(json.dumps({'version': coverage.__version__, 'packages': packages}))";
    let out = asked(python, at, ASK, None)?;
    serde_json::from_str(&out).map_err(|why| why.to_string())
}

/// Has the Python that has coverage.py run a script, and gives what it prints.
fn asked(
    python: &Python,
    at: &Path,
    script: &str,
    folder: Option<&Path>,
) -> Result<String, String> {
    let mut command = Command::new(python.of_coverage()?);
    let out = clean(&mut command)
        .current_dir(at)
        .args(["-c", script])
        .args(folder)
        .output()
        .map_err(|why| format!("Python did not start: {why}"))?;
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        false => Err(text(&out)),
    }
}

fn is_too_old(version: &str) -> bool {
    let mut parts = version.split('.').map(|part| part.parse().unwrap_or(0));
    let found = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    found < OLDEST
}

fn too_old(found: &str) -> Fix {
    let oldest = release(OLDEST);
    Fix {
        saw: format!("dod needs {COVERAGE_PY} {oldest} or later, found {found}"),
        cause: "an older one loses the lines of a process that ends at once or turns into another \
                program"
            .into(),
        write: format!("install {COVERAGE_PY} {oldest} or later, and pin that release"),
    }
}

impl Noting for Traced<'_> {
    fn state(&self) -> &State {
        &self.state
    }

    fn note<'n>(&'n self, notes: &mut Notes<'n>) {
        notes.python = Some(&self.watch);
    }

    fn hits(&self, _: &[&Noted]) -> Ran {
        let said = asked(self.python, &self.root, RAN, Some(&self.watch.lines()))?;
        let ran: BTreeMap<PathBuf, Vec<usize>> =
            serde_json::from_str(&said).map_err(|why| why.to_string())?;
        let hits = self.statements.iter().map(|(name, statements)| {
            let ran = ran.get(&self.root.join(name));
            (
                name.clone(),
                hits_of(statements, ran.map_or(&[], |ran| ran)),
            )
        });
        Ok(hits.collect())
    }

    fn others(&self) -> Option<&[Edit]> {
        Some(&self.others)
    }
}

/// A statement ran where one line of it did: coverage.py names some of its lines and not others. Of
/// two that share a line, one that ran is enough.
fn hits_of(statements: &[Statement], ran: &[usize]) -> Hits {
    let mut hits = Hits::new();
    for Statement(.., own) in statements {
        let times = u64::from(own.iter().any(|line| ran.contains(line)));
        for line in own {
            let known = hits.entry(*line).or_insert(0);
            *known = times.max(*known);
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/design/checks.md: dod's settings of coverage.py need 7.11 or later.
    #[test]
    fn coverage_py_is_too_old_before_7_11() {
        for (version, is_old) in [
            ("7.10.7", true),
            ("6.5", true),
            ("7.11.0", false),
            ("8.0a1", false),
        ] {
            assert_eq!(is_too_old(version), is_old, "{version}");
        }
    }
}
