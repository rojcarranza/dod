//! Runs cargo-nextest on a copy of the change, and reads the report it writes of each test.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use dod_core::{Layer, Test};
use serde_json::Value;

use crate::llvm_cov::LlvmCov;
use crate::sides::Tree;
use crate::toolchain::{Toolchain, find, text};

/// What proptest writes for each generated input that held, at the level of detail dod sets.
const CASE_PASSED: &str = "proptest: Test case passed";
/// What it writes beside that, which would fill the log.
const CASE_INPUT: &str = "proptest: Next test input:";
/// The inputs of each property test, which is proptest's own default, and where they start.
const CASES: &str = "256";
const SEED: &str = "1";

/// Which tests a layer's command chooses. What would change how a test counts is refused.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Selection {
    options: Vec<String>,
    /// How many tests run at once, which only a run asks for.
    threads: Vec<String>,
    filters: Vec<String>,
    manifest: Option<String>,
}

impl Selection {
    /// `words` are those after `cargo nextest run`.
    pub fn parse(words: &[String]) -> Result<Self, String> {
        const FLAGS: [&str; 15] = [
            "--lib",
            "--bins",
            "--tests",
            "--examples",
            "--benches",
            "--all-targets",
            "--workspace",
            "--all",
            "--all-features",
            "--no-default-features",
            "--release",
            "-r",
            "--locked",
            "--frozen",
            "--offline",
        ];
        const VALUED: [&str; 17] = [
            "--test",
            "--bin",
            "--example",
            "--bench",
            "-p",
            "--package",
            "--exclude",
            "-F",
            "--features",
            "--cargo-profile",
            "--build-jobs",
            "-P",
            "--profile",
            "-E",
            "--filterset",
            "--run-ignored",
            "--manifest-path",
        ];
        let mut selection = Self::default();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            if word == "--" {
                selection.filters.push(word.clone());
                selection.filters.extend(words.cloned());
                break;
            }
            let (name, value) = match word.split_once('=') {
                Some((name, value)) if word.starts_with("--") => (name, Some(value.to_string())),
                _ => (word.as_str(), None),
            };
            let is_threads = ["-j", "--test-threads"].contains(&name);
            if !name.starts_with('-') {
                selection.filters.push(word.clone());
            } else if name == "--no-fail-fast" {
                // dod asks for it in every run.
            } else if FLAGS.contains(&name) && value.is_none() {
                selection.options.push(word.clone());
            } else if VALUED.contains(&name) || is_threads {
                let value = value.or_else(|| words.next().cloned());
                let value = value.ok_or_else(|| format!("{name} has no value"))?;
                if name == "--manifest-path" {
                    let path = Path::new(&value);
                    if path.is_absolute() || path.components().any(|part| part.as_os_str() == "..")
                    {
                        return Err(format!("{value} leads out of the project"));
                    }
                    selection.manifest = Some(value.clone());
                }
                let options = if is_threads {
                    &mut selection.threads
                } else {
                    &mut selection.options
                };
                options.extend([name.to_string(), value]);
            } else {
                return Err(format!("{name} is not among the options dod passes on"));
            }
        }
        Ok(selection)
    }

    pub fn manifest(&self) -> Option<&str> {
        self.manifest.as_deref()
    }

    /// The options of cargo-llvm-cov that name the profile the tests are built with.
    pub fn build(&self) -> Vec<String> {
        let mut options = self.options.iter();
        while let Some(option) = options.next() {
            if ["--release", "-r"].contains(&option.as_str()) {
                return vec!["--release".into()];
            }
            if option == "--cargo-profile" {
                return ["--profile".into()]
                    .into_iter()
                    .chain(options.next().cloned())
                    .collect();
            }
        }
        Vec::new()
    }

    /// The nearest `Cargo.lock`, by its name from the root.
    pub fn lock(&self, tracked: &[String]) -> Option<String> {
        let manifest = Path::new(self.manifest.as_deref().unwrap_or("Cargo.toml"));
        let mut folders = manifest.ancestors().skip(1);
        folders.find_map(|folder| {
            let lock = folder.join("Cargo.lock").to_string_lossy().into_owned();
            let lock = lock.trim_start_matches("./").to_string();
            tracked.contains(&lock).then_some(lock)
        })
    }
}

pub struct Nextest<'a> {
    program: Result<PathBuf, String>,
    toolchain: &'a Toolchain,
    tree: &'a Tree,
    /// What notes the lines that the tests run, where coverage is judged.
    notes: Option<&'a LlvmCov<'a>>,
}

/// A run that left a report which agrees with how it ended.
pub struct Ran {
    /// Each test by the names of its target and its own.
    pub tests: Vec<(String, Test)>,
    pub milliseconds: u64,
}

impl<'a> Nextest<'a> {
    pub fn new(
        project: &Path,
        toolchain: &'a Toolchain,
        tree: &'a Tree,
        notes: Option<&'a LlvmCov<'a>>,
    ) -> Self {
        Self {
            program: find(project, "cargo-nextest"),
            toolchain,
            tree,
            notes,
        }
    }

    /// cargo-nextest with no setting of this shell or of this computer's own nextest file. One
    /// commit has to get one verdict.
    fn command(&self) -> Result<Command, String> {
        let program = self.program.as_ref()?.to_string_lossy();
        let mut command = self.toolchain.cargo(&self.tree.root, &program);
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if text.starts_with("NEXTEST") || text.starts_with("PROPTEST_") {
                command.env_remove(&name);
            }
        }
        let target = self.tree.tests();
        command
            .env("NEXTEST_USER_CONFIG_FILE", "none")
            .env("CARGO_TARGET_DIR", &target)
            .env("CARGO_BUILD_BUILD_DIR", &target)
            .arg("nextest");
        Ok(command)
    }

    /// The same for the tests of one selection, whose builds and runs note the lines they reach.
    /// Where cargo-llvm-cov does not work the tests run without it, and Coverage says why.
    fn noting(&self, selection: &Selection) -> Result<Command, String> {
        let mut command = self.command()?;
        let variables = self
            .notes
            .map(|notes| notes.variables(selection.manifest()));
        command.envs(variables.and_then(Result::ok).unwrap_or_default());
        Ok(command)
    }

    /// The version in a line such as `cargo-nextest 0.9.136 (4f3d6bf6a 2026-05-01)`.
    pub fn version(&self) -> Result<String, String> {
        let out = started(self.command()?.arg("--version"))?;
        let printed = text(&out);
        match printed.split_whitespace().nth(1) {
            Some(version) if out.status.success() => Ok(version.into()),
            _ => Err(printed.trim().into()),
        }
    }

    /// The arguments that a run and a list of the same tests share, but for the filters.
    fn choose(&self, command: &mut Command, selection: &Selection) {
        command
            .args(["--color", "never", "--cargo-quiet"])
            .args(&selection.options);
        let locked = ["--locked", "--frozen"];
        if selection.lock(&self.tree.tracked).is_some()
            && !selection.options.iter().any(|o| locked.contains(&&**o))
        {
            command.arg("--locked");
        }
    }

    /// The tests a command would run.
    pub fn list(&self, selection: &Selection) -> Result<Vec<String>, String> {
        let mut command = self.noting(selection)?;
        command.args(["list", "--message-format", "json"]);
        self.choose(&mut command, selection);
        let out = started(command.args(&selection.filters))?;
        let log = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() {
            return if has_no_target(&log) {
                Ok(Vec::new())
            } else {
                Err(log.into())
            };
        }
        let list: Value = serde_json::from_slice(&out.stdout).map_err(|why| why.to_string())?;
        let suites = list["rust-suites"].as_object();
        let suites = suites.ok_or("cargo-nextest gave no list that dod can read")?;
        let mut tests = Vec::new();
        for (target, suite) in suites {
            for (test, facts) in suite["testcases"].as_object().into_iter().flatten() {
                if facts["filter-match"]["status"] == "matches" {
                    tests.push(format!("{target} {test}"));
                }
            }
        }
        Ok(tests)
    }

    /// Runs every test that the command chooses, once each, and stops at none. `Err` holds the log
    /// of a run that did not do its work.
    pub fn run(&self, selection: &Selection, layer: Layer) -> (Result<Ran, ()>, String) {
        let store = self.tree.target().join(format!("report-{layer:?}"));
        match self.start(selection, layer, &store) {
            Err(why) => (Err(()), why),
            Ok(out) => {
                let log = plain(&String::from_utf8_lossy(&out.stderr));
                let ran = match out.status.code() {
                    // Both say that the command chose no test at all.
                    Some(NO_TESTS) => Some(Ran::none()),
                    Some(NOT_BUILT) if has_no_target(&log) => Some(Ran::none()),
                    Some(code) => report(&store).filter(|ran| ran.agrees(code)),
                    None => None,
                };
                (ran.ok_or(()), log)
            }
        }
    }

    fn start(&self, selection: &Selection, layer: Layer, store: &Path) -> Result<Output, String> {
        let config = store.with_extension("toml");
        let folder = toml::Value::from(store.to_string_lossy().into_owned());
        let settings = format!(
            "[store]\ndir = {folder}\n[profile.default.junit]\npath = \"{REPORT}\"\n\
             store-success-output = true\nstore-failure-output = true\n"
        );
        std::fs::create_dir_all(store)
            .and_then(|()| std::fs::write(&config, settings))
            .map_err(|why| format!("no temporary folder: {why}"))?;

        let mut command = self.noting(selection)?;
        command.env("PROPTEST_CASES", CASES);
        command.env("PROPTEST_RNG_SEED", SEED);
        if layer == Layer::Property {
            command.env("PROPTEST_VERBOSE", "2");
        }
        command
            .args(["run", "--retries", "0", "--no-fail-fast"])
            .args(["--failure-output", "immediate", "--success-output", "never"])
            .args(["--status-level", "fail", "--final-status-level", "fail"])
            .args(["--show-progress", "none", "--tool-config-file"])
            .arg(format!("dod:{}", config.display()));
        self.choose(&mut command, selection);
        started(command.args(&selection.threads).args(&selection.filters))
    }
}

const REPORT: &str = "dod.xml";
/// The codes cargo-nextest ends with.
const PASSED: i32 = 0;
const FAILED: i32 = 100;
const NO_TESTS: i32 = 4;
const NOT_BUILT: i32 = 101;

fn started(command: &mut Command) -> Result<Output, String> {
    command
        .output()
        .map_err(|why| format!("cargo-nextest did not start: {why}"))
}

/// Whether cargo says that no target has the name or the kind asked for. Where its words change,
/// the layer reads as not run in place of failed, and is refused just the same.
fn has_no_target(log: &str) -> bool {
    log.lines()
        .any(|line| line.starts_with("error: no ") && line.contains(" target"))
}

/// The log without proptest's line for each input.
fn plain(log: &str) -> String {
    let is_case = |line: &&str| {
        let line = line.trim_start();
        !line.starts_with(CASE_PASSED) && !line.starts_with(CASE_INPUT)
    };
    log.lines().filter(is_case).collect::<Vec<_>>().join("\n")
}

/// Reads the report of the one profile that ran.
fn report(store: &Path) -> Option<Ran> {
    let mut profiles = std::fs::read_dir(store).ok()?.flatten();
    let text = profiles.find_map(|profile| {
        let file = profile.path().join(REPORT);
        std::fs::read_to_string(file).ok()
    })?;
    let report = roxmltree::Document::parse(&text).ok()?;
    let seconds: f64 = report.root_element().attribute("time")?.parse().ok()?;
    let mut tests = Vec::new();
    for case in report.descendants().filter(|n| n.has_tag_name("testcase")) {
        let target = case.parent()?.attribute("name")?;
        // It stands beside the tests, and is none.
        if target.starts_with("@setup-script:") {
            continue;
        }
        let part = |name| case.children().find(move |n| n.has_tag_name(name));
        let passed = ["failure", "error", "skipped"]
            .iter()
            .all(|fault| part(*fault).is_none());
        let printed = part("system-err").and_then(|n| n.text()).unwrap_or("");
        let cases = printed.lines().filter(|line| line.trim() == CASE_PASSED);
        let name = format!("{target} {}", case.attribute("name")?);
        let cases = cases.count();
        tests.push((name, Test { passed, cases }));
    }
    Some(Ran {
        tests,
        milliseconds: (seconds * 1000.0) as u64,
    })
}

impl Ran {
    fn none() -> Self {
        Self {
            tests: Vec::new(),
            milliseconds: 0,
        }
    }

    /// A report that says another thing than the exit code is no proof of either.
    fn agrees(&self, code: i32) -> bool {
        let all_passed = self.tests.iter().all(|(_, test)| test.passed);
        code == PASSED && all_passed || code == FAILED && !all_passed
    }
}
