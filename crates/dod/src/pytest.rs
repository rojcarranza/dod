//! Runs pytest on a copy of the change, with a plug-in of dod's own beside the project's, and reads
//! the JUnit report that it writes of each test.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use dod_core::{File, Layer, Test, is_generated};
use serde::Deserialize;

use crate::alone;
use crate::command_line::tests_at;
use crate::github::without_token;
use crate::pins::{self, State};
use crate::python::{Python, clean};
use crate::python_watch::Watch;
use crate::report::Listed;
use crate::runners::{CASES, Ran, SEED, Undone};
use crate::sides::Tree;
use crate::tested::Notes;
use crate::tests_run::RULE;
use crate::toolchain::text;

/// Starts pytest as its own program does, which puts no folder on the search path of modules. Only
/// the settings of the project say what stands there.
const START: &str = "\
import sys
del sys.path[0]
sys.argv[0] = 'pytest'
import pytest
sys.exit(pytest.main())";
/// Asks for the versions of Python and pytest, and of each plug-in that pytest loads by itself. A
/// folder of this computer that is installed as it stands has no version that a lock could name.
const ASK: &str = "\
import sys
del sys.path[0]
import json
from importlib import metadata
v = sys.version_info
said = {
    'python': '.'.join(map(str, v[:3])) + ('' if v[3] == 'final' else v[3] + str(v[4])),
    'pytest': metadata.version('pytest'),
    'plugins': {},
}
for one in metadata.distributions():
    if any(entry.group == 'pytest11' for entry in one.entry_points):
        if 'dir_info' not in json.loads(one.read_text('direct_url.json') or '{}'):
            said['plugins'].setdefault(one.metadata['Name'], one.version)
print(json.dumps(said))";
/// The plug-ins that run a failed test again.
const RERUNS: [&str; 4] = [
    "no:rerunfailures",
    "no:flaky",
    "no:pytest-retry",
    "no:pytest_retry",
];
/// It gives the tests another order in each run, unless it is told one.
const SHUFFLES: &str = "pytest-randomly";
/// The codes that pytest ends with when a test failed, and when it found none.
const FAILED: i32 = 1;
const NO_TESTS: i32 = 5;

/// Which tests a layer's command chooses. What would change how a test counts is refused.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Selection {
    options: Vec<String>,
    /// Files and folders, and tests in them as pytest names them.
    named: Vec<String>,
    /// The files and folders alone.
    paths: Vec<String>,
}

impl Selection {
    /// `words` are those after `pytest`.
    pub fn parse(words: &[String]) -> Result<Self, String> {
        const FLAGS: [&str; 5] = [
            "--doctest-modules",
            "--strict",
            "--strict-config",
            "--strict-markers",
            "-s",
        ];
        const VALUED: [&str; 6] = ["-k", "-m", "-W", "--import-mode", "--tb", "--capture"];
        // How much it prints, which dod sets.
        const PRINTS: [&str; 6] = ["-q", "-qq", "--quiet", "-v", "-vv", "--verbose"];
        let mut selection = Self::default();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            let (name, value) = match word.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (word.as_str(), None),
            };
            if !name.starts_with('-') {
                let (path, test) = match word.split_once("::") {
                    Some((path, test)) => (tests_at(path)?, format!("::{test}")),
                    None => (tests_at(word)?, String::new()),
                };
                selection.named.push(format!("{path}{test}"));
                selection.paths.push(path);
            } else if FLAGS.contains(&word.as_str()) {
                selection.options.push(word.clone());
            } else if VALUED.contains(&name) {
                let value = value.or_else(|| words.next().cloned());
                let value = value.ok_or_else(|| format!("{name} has no value"))?;
                selection.options.extend([name.to_string(), value]);
            } else if !PRINTS.contains(&word.as_str()) {
                return Err(format!("{name} is not among the options dod passes on"));
            }
        }
        if selection.paths.is_empty() {
            return Err("it names no file or folder of tests".into());
        }
        Ok(selection)
    }

    pub fn paths(&self) -> &[String] {
        &self.paths
    }
}

/// What dod's plug-in leaves of a run.
#[derive(Deserialize)]
struct Told {
    /// The tests that pytest was to run.
    found: Vec<String>,
    /// The files that pytest could not read, each with why.
    unread: Vec<(String, String)>,
    /// What pytest read and then counts for no test, each with why.
    passed_over: Vec<(String, String)>,
    failed: Vec<String>,
    /// What a `conftest.py` leaves out, which ran all the same.
    restored: Vec<String>,
}

#[derive(Deserialize)]
struct Versions {
    python: String,
    pytest: String,
    plugins: BTreeMap<String, String>,
}

pub struct Pytest<'a> {
    project: &'a Path,
    python: &'a Python,
    tree: &'a Tree,
    notes: Notes<'a>,
}

impl<'a> Pytest<'a> {
    pub fn new(project: &'a Path, python: &'a Python, tree: &'a Tree, notes: Notes<'a>) -> Self {
        Self {
            project,
            python,
            tree,
            notes,
        }
    }

    /// The Python of the tests, with no setting of this shell.
    fn command(&self) -> Result<Command, String> {
        let mut command = Command::new(self.python.of_tests()?);
        clean(&mut command);
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            let sets = ["COVERAGE_", "COV_CORE_", "HYPOTHESIS_", "PYTEST_"];
            if sets.iter().any(|start| text.starts_with(start)) {
                command.env_remove(&name);
            }
        }
        without_token(&mut command).current_dir(&self.tree.root);
        Ok(command)
    }

    fn versions(&self) -> Result<Versions, String> {
        let out = started(self.command()?.args(["-c", ASK]))?;
        let printed = String::from_utf8_lossy(&out.stdout);
        let versions = serde_json::from_str(printed.trim());
        versions.map_err(|_| {
            // The last line of a traceback says what is missing.
            let said = text(&out);
            said.trim().lines().last().unwrap_or_default().into()
        })
    }

    /// How Python, pytest and its plug-ins stand against their pins, up to the first that differs.
    pub fn state(&self, tracked: &[File]) -> State {
        let root = &self.tree.root;
        let judge = |pinned: &pins::Pinned, found, tool: &str| {
            pinned.judge(root, tracked, found, RULE, tool)
        };
        let versions = match self.versions() {
            Ok(versions) => versions,
            Err(why) => return judge(&pins::PYTEST, Err(why), "pytest"),
        };
        let state = judge(&pins::PYTHON, Ok(versions.python), "Python");
        if state.fix.is_some() {
            return state;
        }
        let state = judge(&pins::PYTEST, Ok(versions.pytest), "pytest");
        if state.fix.is_some() {
            return state;
        }
        let plugins = versions.plugins.into_iter().map(|(name, version)| {
            let name = crate::python_packages::plain(&name);
            judge(&pins::plugin(&name, &[&name]), Ok(version), &name)
        });
        let unpinned = plugins.filter(|state| state.fix.is_some()).take(1);
        unpinned.last().unwrap_or(state)
    }

    /// What of a command the change has. pytest ends at a path that is gone, where dod has to say
    /// that no test is there.
    fn there<'s>(&self, selection: &'s Selection) -> Vec<&'s String> {
        let named = selection.named.iter().zip(&selection.paths);
        named
            .filter(|(_, path)| self.tree.root.join(path).exists())
            .map(|(named, _)| named)
            .collect()
    }

    /// pytest with dod's plug-in, on the tests that a command chooses. What it leaves goes to
    /// `store`.
    fn asked(&self, selection: &Selection, watch: &Watch, store: &Path) -> Result<Command, String> {
        std::fs::remove_dir_all(store).ok();
        std::fs::create_dir_all(store).map_err(|why| format!("no temporary folder: {why}"))?;
        let mut command = self.command()?;
        watch.start(&mut command);
        command
            .env("DOD_NOTES", store.join(NOTES))
            .env("DOD_SEED", SEED.to_string())
            .env("DOD_CASES", CASES.to_string())
            .args(["-c", START, "-p", "dod_pytest"])
            .args(RERUNS.iter().flat_map(|plugin| ["-p", plugin]))
            .arg("--rootdir")
            .arg(&self.tree.root)
            .arg("-o")
            .arg(format!("cache_dir={}", store.join("cache").display()))
            // A test given no case would be skipped, with no issue and no end date.
            .args(["-o", "empty_parameter_set_mark=fail_at_collect"])
            .args(["-o", "junit_family=xunit1", "--junitxml"])
            .arg(store.join(REPORT))
            .args(["--continue-on-collection-errors", "--color=no"])
            // What a setting puts in `addopts` stands before these, and pytest takes the last: so
            // no `-k` or `-m` but the command's own holds.
            .args(["-k", "", "-m", ""])
            .args(&selection.options);
        if self.versions()?.plugins.contains_key(SHUFFLES) {
            command.args(["-p", "randomly", &format!("--randomly-seed={SEED}")]);
        }
        command.args(self.there(selection));
        Ok(command)
    }

    /// Coverage may have made the folder already, which then tells where coverage.py stands too.
    fn watched<Of>(&self, of: impl FnOnce(&Watch) -> Result<Of, String>) -> Result<Of, String> {
        match self.notes.python {
            Some(watch) => of(watch),
            None => of(&Watch::new(self.project, self.tree, None)?),
        }
    }

    /// The tests that a command would run.
    pub fn list(&self, selection: &Selection) -> Result<Vec<String>, String> {
        if self.there(selection).is_empty() {
            return Ok(Vec::new());
        }
        let store = self.tree.target().join("pytest-list");
        // The lines that reading the files runs count for nothing.
        let out = self.watched(|watch| {
            let mut command = self.asked(selection, watch, &store)?;
            started(command.args(["--collect-only", "-q"]))
        })?;
        let told = told(&store).filter(|told| told.unread.is_empty());
        let has_ended = [Some(0), Some(NO_TESTS)].contains(&out.status.code());
        let told = told.filter(|_| has_ended).ok_or_else(|| text(&out))?;
        Ok(told.found.iter().map(|test| named(test)).collect())
    }

    pub fn run(&self, selection: &Selection, layer: Layer) -> (Result<Ran, Undone>, String) {
        let store = self.tree.target().join(format!("report-{layer:?}"));
        self.ran(selection, layer, &store, |command, watch| {
            if self.notes.python.is_some() {
                watch.note(command);
            }
            if let Some(shell) = self.notes.shell {
                shell.follow(command);
            }
            started(command)
        })
    }

    /// Runs the same tests with no program on their search path but the most common ones, as the
    /// scripts of a project need them. The lines that this run reaches count for no coverage.
    pub fn alone(&self, selection: &Selection, limit: Duration) -> (Result<Ran, Undone>, String) {
        let folder = self.tree.root.with_extension("alone-pytest");
        let path = match alone::common(self.project, &folder) {
            Ok(path) => path,
            Err(why) => return (Err(None), why),
        };
        self.ran(
            selection,
            Layer::Unit,
            &folder.join("report"),
            |command, _| alone::within(limit, command.env("PATH", path)),
        )
    }

    fn ran(
        &self,
        selection: &Selection,
        layer: Layer,
        store: &Path,
        start: impl FnOnce(&mut Command, &Watch) -> Result<Output, String>,
    ) -> (Result<Ran, Undone>, String) {
        if self.there(selection).is_empty() {
            return (Ok(Ran::none()), String::new());
        }
        let timer = Instant::now();
        let ended = self.watched(|watch| {
            watch.forget()?;
            let out = start(&mut self.asked(selection, watch, store)?, watch)?;
            Ok((out, watch.outside()?))
        });
        let (out, outside) = match ended {
            Ok(ended) => ended,
            Err(why) => return (Err(None), why),
        };
        let milliseconds = timer.elapsed().as_millis() as u64;
        let mut log = text(&out);
        let Some(told) = told(store) else {
            return (Err(None), log);
        };
        if !outside.is_empty() {
            log.push_str("\nfiles of the project that ran from outside dod's copy:\n");
            log.extend(outside.iter().map(|(name, at)| format!("{name}: {at}\n")));
            return (Err(Some(from_outside(outside.keys()))), log);
        }
        if !told.unread.is_empty() {
            return (Err(Some(unread(&told.unread))), log);
        }
        if !told.passed_over.is_empty() {
            return (Err(Some(passed_over(&told.passed_over))), log);
        }
        let code = out.status.code();
        if code == Some(NO_TESTS) && told.found.is_empty() {
            let ran = Ran::none().beside(&told);
            return (
                Ok(Ran {
                    milliseconds,
                    ..ran
                }),
                log,
            );
        }
        let Some((ran, named)) = report(store, layer, &told) else {
            return (Err(None), log);
        };
        let has_failed = ran.tests.iter().any(|(_, test)| !test.passed);
        let agrees = code.is_some_and(|code| ran.agrees(code, FAILED));
        let silent: BTreeSet<&String> = told.found.iter().collect();
        let silent: Vec<&str> = silent
            .into_iter()
            .filter(|id| !named.contains(*id))
            .map(String::as_str)
            .collect();
        // A failed test says more than those that the run then left out.
        if !silent.is_empty() && !(agrees && has_failed) {
            return (Err(Some(never_ran(&silent))), log);
        }
        let ran = agrees.then(|| Ran {
            milliseconds,
            ..ran.beside(&told)
        });
        (ran.ok_or(None), log)
    }
}

const NOTES: &str = "notes.json";
const REPORT: &str = "report.xml";

fn started(command: &mut Command) -> Result<Output, String> {
    command
        .output()
        .map_err(|why| format!("Python did not start: {why}"))
}

fn told(store: &Path) -> Option<Told> {
    let text = std::fs::read(store.join(NOTES)).ok()?;
    serde_json::from_slice(&text).ok()
}

/// A test as dod names it in every language: its file, a space and its own name.
fn named(id: &str) -> String {
    id.replacen("::", " ", 1)
}

fn from_outside<'n>(names: impl Iterator<Item = &'n String>) -> (String, String) {
    let names: Vec<&str> = names.map(String::as_str).collect();
    (
        format!(
            "the tests import the project from outside dod's copy of the change: {}",
            names.join(", ")
        ),
        "have pytest find the code beside the tests, such as by `pythonpath = [\"src\"]` under \
         `[tool.pytest.ini_options]` in pyproject.toml, or `[\".\"]` where no `src` holds it. An \
         installed copy, an editable one too, is not the change that dod judges"
            .into(),
    )
}

fn unread(unread: &[(String, String)]) -> (String, String) {
    let files: Vec<&str> = unread.iter().map(|(file, _)| file.as_str()).collect();
    (
        format!("pytest could not read {}", files.join(", ")),
        "mend what the log names. Where a file does not find the project's own code, name its \
         folder in pytest's `pythonpath` setting"
            .into(),
    )
}

fn passed_over(tests: &[(String, String)]) -> (String, String) {
    let each = tests.iter().map(|(test, why)| format!("{test}: {why}"));
    let each: Vec<String> = each.collect();
    (
        format!("written as tests that never run: {}", each.join("; ")),
        "write each so that pytest collects it and runs its body, or take it out".into(),
    )
}

/// The whole list may be long, and the first ones tell where the run ended.
fn never_ran(tests: &[&str]) -> (String, String) {
    const SHOWN: usize = 10;
    let mut names = tests[..tests.len().min(SHOWN)].join(", ");
    if tests.len() > SHOWN {
        names.push_str(&format!(" and {} more", tests.len() - SHOWN));
    }
    (
        format!("pytest found tests that it then did not run: {names}"),
        "take out what ends the run or drops tests from it, such as `pytest.exit` in a fixture or \
         a hook of a `conftest.py`"
            .into(),
    )
}

/// One test as the report has it.
struct Case {
    name: String,
    /// The test without the case that it was given, and how many inputs it ran on.
    whole: String,
    test: Test,
    said: String,
}

/// Every test that ran, and the name of each that the report holds. One that was skipped did not run,
/// nor did one that failed as it is expected to.
fn report(store: &Path, layer: Layer, told: &Told) -> Option<(Ran, BTreeSet<String>)> {
    let text = std::fs::read(store.join(REPORT)).ok()?;
    let text = String::from_utf8_lossy(&text);
    let report = roxmltree::Document::parse(&text).ok()?;
    let mut cases: Vec<Case> = Vec::new();
    let mut names = BTreeSet::new();
    // By the test and its parameter.
    let mut seeds: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for case in report.descendants().filter(|n| n.has_tag_name("testcase")) {
        let property = |name: &str| {
            let all = case.descendants().filter(|n| n.has_tag_name("property"));
            let mut own = all.filter(|n| n.attribute("name") == Some(name));
            own.next()?.attribute("value")
        };
        let faults = ["failure", "error", "rerunFailure", "flakyFailure"];
        let faults = case
            .children()
            .filter(|n| faults.contains(&n.tag_name().name()));
        let said: Vec<&str> = faults.map(|n| n.text().unwrap_or_default()).collect();
        let id = property("dod-name");
        names.extend(id.map(String::from));
        // A skipped test whose teardown failed has both.
        if said.is_empty() && case.children().any(|n| n.has_tag_name("skipped")) {
            continue;
        }
        let id = id?;
        let whole = named(property("dod-test").unwrap_or(id));
        for given in property("dod-seeds").unwrap_or_default().split(' ') {
            if let Some((parameter, seed)) = given.split_once('=') {
                let seeds = seeds.entry((whole.clone(), parameter.into())).or_default();
                seeds.insert(seed.into());
            }
        }
        let inputs = property("dod-inputs").and_then(|inputs| inputs.parse().ok());
        let own = Case {
            name: named(id),
            whole,
            test: Test::new(said.is_empty(), inputs.unwrap_or(0)),
            said: said.join("\n"),
        };
        match cases.last_mut() {
            // A test that failed in its body and again in its teardown stands there twice.
            Some(last) if last.name == own.name => {
                last.test.passed &= own.test.passed;
                last.said = [&*last.said, &own.said].join("\n");
            }
            _ => cases.push(own),
        }
    }
    for case in &mut cases {
        let own = seeds.iter().filter(|((whole, _), _)| *whole == case.whole);
        let most = own.map(|(_, seeds)| seeds.len()).max();
        case.test.cases = case.test.cases.max(most.unwrap_or(0));
    }
    // What failed and then ran again stands there as passed.
    let failed: Vec<String> = told.failed.iter().map(|id| named(id)).collect();
    for case in &mut cases {
        if case.test.passed && failed.contains(&case.name) {
            case.test.passed = false;
            case.said = "it failed, and it may have run again".into();
        }
    }
    Some((gathered(cases, layer), names))
}

/// The cases of a parametrized test are its inputs in a layer that asks for inputs, so they are one
/// test there.
fn gathered(cases: Vec<Case>, layer: Layer) -> Ran {
    let mut ran = Ran::none();
    let mut at = BTreeMap::new();
    for case in cases {
        let name = match is_generated(layer) {
            true => case.whole,
            false => case.name.clone(),
        };
        if !case.test.passed {
            let said = ran.said.entry(name.clone()).or_default();
            if said.is_empty() {
                said.push_str(&case.said);
            }
        }
        let known = is_generated(layer)
            .then(|| at.get(&name).copied())
            .flatten();
        match known {
            Some(known) => {
                let (_, test): &mut (String, Test) = &mut ran.tests[known];
                test.passed &= case.test.passed;
                test.cases = test.cases.max(case.test.cases);
            }
            None => {
                at.insert(name.clone(), ran.tests.len());
                ran.tests.push((name, case.test));
            }
        }
    }
    ran
}

impl Ran {
    fn beside(mut self, told: &Told) -> Self {
        if !told.restored.is_empty() {
            self.noted.push(Listed {
                saw: format!(
                    "tests that the project's own code keeps from pytest, and that dod ran: {}",
                    told.restored.join(", ")
                ),
                write: "take that code out, or mark each such test as a skip".into(),
            });
        }
        self
    }
}
