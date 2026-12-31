//! Runs bats on a copy of the change, and reads the JUnit report it writes of each test.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use dod_core::{Layer, Test};

use crate::alone;
use crate::command_line::tests_at;
use crate::runners::{self, Ran, Undone};
use crate::sides::Tree;
use crate::tested::Notes;
use crate::toolchain::{find, text};

/// The name bats gives the report of a formatter that is not its own.
const REPORT: &str = "report.log";
/// Starts bats' own JUnit formatter in the C locale, and has it name each file from `/`. It pipes
/// the report through `tr`, and that of macOS stops at a byte that is no UTF-8 in a UTF-8 locale.
const FORMATTER: &str = "\
#!/bin/sh
exec env LC_ALL=C bats-format-junit --base-path /
";
/// The code bats ends with when a test failed.
const FAILED: i32 = 1;
/// What it prints first when a command chose no test.
const NO_TESTS: &str = "1..0";
/// Where bats keeps the tests it is about to run, one a line: the file, a tab and the function.
const CHOSEN: &str = "test_list_file.txt";

/// Which tests a layer's command chooses. What would change how a test counts is refused.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Selection {
    options: Vec<String>,
    /// How many tests run at once, which only a run asks for.
    jobs: Vec<String>,
    /// Files, and folders of them.
    paths: Vec<String>,
}

impl Selection {
    /// `words` are those after `bats`.
    pub fn parse(words: &[String]) -> Result<Self, String> {
        const VALUED: [&str; 4] = ["-f", "--filter", "--negative-filter", "--filter-tags"];
        const SERIAL: [&str; 2] = [
            "--no-parallelize-across-files",
            "--no-parallelize-within-files",
        ];
        let mut selection = Self::default();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            let is_jobs = ["-j", "--jobs"].contains(&word.as_str());
            if !word.starts_with('-') {
                selection.paths.push(tests_at(word)?);
            } else if word == "--print-output-on-failure" {
                // dod asks for it in every run.
            } else if ["-r", "--recursive"].contains(&word.as_str()) {
                selection.options.push(word.clone());
            } else if SERIAL.contains(&word.as_str()) {
                selection.jobs.push(word.clone());
            } else if VALUED.contains(&word.as_str()) || is_jobs {
                let value = words.next().ok_or_else(|| format!("{word} has no value"))?;
                let options = if is_jobs {
                    &mut selection.jobs
                } else {
                    &mut selection.options
                };
                options.extend([word.clone(), value.clone()]);
            } else {
                return Err(format!("{word} is not among the options dod passes on"));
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

pub struct Bats<'a> {
    project: &'a Path,
    program: Result<PathBuf, String>,
    tree: &'a Tree,
    notes: Notes<'a>,
}

impl<'a> Bats<'a> {
    pub fn new(project: &'a Path, tree: &'a Tree, notes: Notes<'a>) -> Self {
        Self {
            project,
            program: find(project, "bats"),
            tree,
            notes,
        }
    }

    /// bats with no setting of this shell. Its libraries, which `BATS_LIB_PATH` names, stay.
    fn command(&self) -> Result<Command, String> {
        let mut command = runners::shell(self.program.as_ref()?, &self.tree.root);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("BATS_") && name != "BATS_LIB_PATH" {
                command.env_remove(&name);
            }
        }
        Ok(command)
    }

    /// The version in the line `Bats 1.14.0`.
    pub fn version(&self) -> Result<String, String> {
        let out = started(self.command()?.arg("--version"))?;
        let printed = text(&out);
        match printed.trim().strip_prefix("Bats ") {
            Some(version) if out.status.success() => Ok(version.into()),
            _ => Err(printed.trim().into()),
        }
    }

    /// The files and folders of a command that the change has. bats reads one that is gone as an
    /// error, where dod has to say that no test is there.
    fn there<'s>(&self, selection: &'s Selection) -> Vec<&'s String> {
        let paths = selection.paths.iter();
        paths
            .filter(|path| self.tree.root.join(path).exists())
            .collect()
    }

    /// The tests a command would run. bats has no option that names them, so this has it count
    /// them, and reads the list that it counted.
    pub fn list(&self, selection: &Selection) -> Result<Vec<String>, String> {
        let there = self.there(selection);
        if there.is_empty() {
            return Ok(Vec::new());
        }
        // bats refuses a folder that is there before it starts.
        let folder = self.tree.target().join("bats-list");
        std::fs::remove_dir_all(&folder).ok();
        let mut command = self.command()?;
        command
            .args(["--count", "--no-tempdir-cleanup", "--tempdir"])
            .arg(&folder)
            .args(&selection.options)
            .args(there);
        let out = started(&mut command)?;
        if !out.status.success() {
            return Err(text(&out));
        }
        let chosen = std::fs::read_to_string(folder.join(CHOSEN)).unwrap_or_default();
        let tests: Vec<String> = chosen
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(file, function)| format!("{} {}", self.plain(file), function.trim()))
            .collect();
        let counted = String::from_utf8_lossy(&out.stdout);
        if counted.trim() != tests.len().to_string() {
            return Err(format!(
                "bats counted {} tests, and dod could read the names of {}",
                counted.trim(),
                tests.len()
            ));
        }
        Ok(tests)
    }

    /// A file by its name from the root of the change.
    fn plain<'p>(&self, file: &'p str) -> &'p str {
        let inside = Path::new(file).strip_prefix(&self.tree.root).ok();
        inside.and_then(Path::to_str).unwrap_or(file)
    }

    pub fn run(&self, selection: &Selection, layer: Layer) -> (Result<Ran, Undone>, String) {
        if self.there(selection).is_empty() {
            return (Ok(Ran::none()), String::new());
        }
        let store = self.tree.target().join(format!("report-{layer:?}"));
        let command = self.command().map(|mut command| {
            self.notes.follow(&mut command);
            command
        });
        self.ran(selection, &store, command, started)
    }

    /// Runs the same tests with no program on their search path but the most common ones, which
    /// bats itself needs. The lines that this run reaches count for no coverage.
    pub fn alone(&self, selection: &Selection, limit: Duration) -> (Result<Ran, Undone>, String) {
        let folder = self.tree.root.with_extension("alone-bats");
        let path = alone::common(self.project, &folder.join("path"));
        let command = path.and_then(|path| {
            let mut command = self.command()?;
            command.env("PATH", path);
            Ok(command)
        });
        let start = |command: &mut Command| alone::within(limit, command);
        self.ran(selection, &folder.join("report"), command, start)
    }

    fn ran(
        &self,
        selection: &Selection,
        store: &Path,
        command: Result<Command, String>,
        start: impl FnOnce(&mut Command) -> Result<Output, String>,
    ) -> (Result<Ran, Undone>, String) {
        let timer = Instant::now();
        let command = command.and_then(|command| asked(selection, store, command));
        match command.and_then(|mut command| start(&mut command)) {
            Err(why) => (Err(None), why),
            Ok(out) => {
                let milliseconds = timer.elapsed().as_millis() as u64;
                let printed = String::from_utf8_lossy(&out.stdout);
                let ran = match out.status.code() {
                    Some(_) if printed.lines().next() == Some(NO_TESTS) => Some(Ran::none()),
                    Some(code) => self
                        .report(&store.join(REPORT), milliseconds)
                        .filter(|ran| ran.agrees(code, FAILED)),
                    None => None,
                };
                (ran.ok_or(None), without_passed(&text(&out)))
            }
        }
    }

    /// The tests that ran, each by its file and its own name. One that was skipped did not run.
    fn report(&self, file: &Path, milliseconds: u64) -> Option<Ran> {
        let text = std::fs::read(file).ok()?;
        // It holds what a failed test printed, which may be any bytes.
        let text = String::from_utf8_lossy(&text);
        let report = roxmltree::Document::parse(&text).ok()?;
        let mut tests = Vec::new();
        let mut said = BTreeMap::new();
        for case in report.descendants().filter(|n| n.has_tag_name("testcase")) {
            let has = |name| case.children().any(|n| n.has_tag_name(name));
            if has("skipped") {
                continue;
            }
            let suite = case.parent()?.attribute("name")?;
            let file = Path::new("/").join(suite);
            // A setup that failed stands there as a test of no file.
            let suite = match file.to_str() {
                Some(name) if file.is_file() => self.plain(name),
                _ => suite,
            };
            let test = Test::new(!has("failure") && !has("error"), 0);
            let name = format!("{suite} {}", case.attribute("name")?);
            let faults = case.children().filter(|n| !test.passed && n.is_element());
            let faults: Vec<&str> = faults.filter_map(|fault| fault.text()).collect();
            if !faults.is_empty() {
                said.insert(name.clone(), faults.join("\n"));
            }
            tests.push((name, test));
        }
        Some(Ran {
            tests,
            said,
            milliseconds,
            ..Ran::none()
        })
    }
}

/// The command that runs the tests and leaves a report of them in `store`.
fn asked(selection: &Selection, store: &Path, mut command: Command) -> Result<Command, String> {
    let formatter = store.join("junit");
    std::fs::create_dir_all(store)
        .and_then(|()| std::fs::write(&formatter, FORMATTER))
        .and_then(|()| std::fs::set_permissions(&formatter, PermissionsExt::from_mode(0o700)))
        .map_err(|why| format!("no temporary folder: {why}"))?;
    command
        .args(["--formatter", "tap", "--print-output-on-failure"])
        .arg("--report-formatter")
        .arg(&formatter)
        .arg("--output")
        .arg(store)
        .args(&selection.options)
        .args(&selection.jobs)
        .args(&selection.paths);
    Ok(command)
}

fn started(command: &mut Command) -> Result<Output, String> {
    command
        .output()
        .map_err(|why| format!("bats did not start: {why}"))
}

/// The log without the line of each test that passed. bats writes `ok` for a skipped one too.
fn without_passed(log: &str) -> String {
    let passed = |line: &&str| line.starts_with("ok ") && !line.contains(" # skip");
    let lines = log.lines().filter(|line| !passed(line));
    lines.collect::<Vec<_>>().join("\n")
}
