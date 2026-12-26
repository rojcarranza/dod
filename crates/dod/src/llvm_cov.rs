//! Runs cargo-llvm-cov, which has the layers' own test run note the lines it reached, and reads
//! what it says of them.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use dod_core::Hits;

use crate::nextest::Selection;
use crate::sides::Tree;
use crate::toolchain::{Toolchain, find, text};

/// Variables that have a program note, elsewhere or not at all, what it ran.
pub const VARIABLES: [&str; 3] = ["LLVM_", "CARGO_LLVM_COV", "__CARGO_LLVM_COV"];

type Variables = Vec<(String, String)>;

pub struct LlvmCov<'a> {
    program: Result<PathBuf, String>,
    toolchain: &'a Toolchain,
    tree: &'a Tree,
    /// What the tests of each manifest run under. It names the packages of one workspace.
    known: RefCell<BTreeMap<Option<String>, Result<Variables, String>>>,
}

impl<'a> LlvmCov<'a> {
    pub fn new(project: &Path, toolchain: &'a Toolchain, tree: &'a Tree) -> Self {
        Self {
            program: find(project, "cargo-llvm-cov"),
            toolchain,
            tree,
            known: RefCell::default(),
        }
    }

    fn command(&self) -> Result<Command, String> {
        let program = self.program.as_ref()?.to_string_lossy();
        let mut command = self.toolchain.cargo(&self.tree.root, &program);
        let target = self.tree.tests();
        command
            .env("CARGO_TARGET_DIR", &target)
            .env("CARGO_BUILD_BUILD_DIR", &target)
            // It would fetch a part of the toolchain that is missing.
            .env("CARGO_LLVM_COV_SETUP", "no")
            .arg("llvm-cov");
        Ok(command)
    }

    /// The version in a line such as `cargo-llvm-cov 0.8.7`.
    pub fn version(&self) -> Result<String, String> {
        let printed = printed(self.command()?.arg("--version"))?;
        let version = printed.split_whitespace().nth(1);
        version.map(String::from).ok_or(printed)
    }

    /// The variables that have the tests of a manifest note what they ran, or why there are none.
    pub fn variables(&self, manifest: Option<&str>) -> Result<Variables, String> {
        let mut known = self.known.borrow_mut();
        let variables = known.entry(manifest.map(String::from));
        variables.or_insert_with(|| self.ask(manifest)).clone()
    }

    fn ask(&self, manifest: Option<&str>) -> Result<Variables, String> {
        let mut command = self.command()?;
        // Under `cfg(coverage)` the tests would run other code than the project ships.
        command.args(["show-env", "--no-cfg-coverage"]);
        if let Some(manifest) = manifest {
            command.args(["--manifest-path", manifest]);
        }
        let out = command
            .output()
            .map_err(|why| format!("cargo-llvm-cov did not start: {why}"))?;
        if !out.status.success() {
            return Err(text(&out).trim().into());
        }
        let shown = String::from_utf8_lossy(&out.stdout);
        let variables: Variables = shown.lines().filter_map(variable).collect();
        if !variables
            .iter()
            .any(|(name, _)| name == "LLVM_PROFILE_FILE")
        {
            return Err(format!(
                "cargo-llvm-cov names no file to write in: {}",
                text(&out)
            ));
        }
        Ok(variables)
    }

    /// The lines of each tracked file that the tests of these commands reached or could have.
    pub fn hits(&self, commands: &[Selection]) -> Result<BTreeMap<String, Hits>, String> {
        let mut builds: Vec<(Option<&str>, Vec<String>)> = Vec::new();
        for command in commands {
            let build = (command.manifest(), command.build());
            if !builds.contains(&build) {
                builds.push(build);
            }
        }
        let mut hits = BTreeMap::new();
        for (manifest, build) in builds {
            let file = self.tree.tests().join("dod.lcov");
            let mut command = self.command()?;
            command
                .envs(self.variables(manifest)?)
                .args(["report", "--lcov", "--output-path"])
                .arg(&file)
                // It leaves the tests' own code out otherwise.
                .arg("--no-default-ignore-filename-regex")
                .args(build);
            if let Some(manifest) = manifest {
                command.args(["--manifest-path", manifest]);
            }
            printed(&mut command)?;
            let report = std::fs::read_to_string(&file)
                .map_err(|why| format!("the coverage file cannot be read: {why}"))?;
            read(&report, self.tree, &mut hits)?;
        }
        Ok(hits)
    }
}

fn printed(command: &mut Command) -> Result<String, String> {
    let out = command
        .output()
        .map_err(|why| format!("cargo-llvm-cov did not start: {why}"))?;
    match out.status.success() {
        true => Ok(text(&out)),
        false => Err(text(&out).trim().into()),
    }
}

/// Reads `NAME=value`, whose value stands in single quotes where it needs any.
fn variable(line: &str) -> Option<(String, String)> {
    let (name, value) = line.split_once('=')?;
    let bare = value
        .strip_prefix('\'')
        .and_then(|value| value.strip_suffix('\''));
    let value = bare.map_or(value.into(), |bare| bare.replace(r"'\''", "'"));
    Some((name.into(), value))
}

/// Adds the hits of a report to those known. A file outside the project counts for nothing, such
/// as one of a package that it names or one that a build script wrote.
fn read(report: &str, tree: &Tree, hits: &mut BTreeMap<String, Hits>) -> Result<(), String> {
    let mut file = None;
    for line in report.lines() {
        if let Some(path) = line.strip_prefix("SF:") {
            let path = tree.root.join(path).canonicalize().ok();
            let name = path.as_ref().and_then(|p| p.strip_prefix(&tree.root).ok());
            file = name.map(|name| name.to_string_lossy().into_owned());
        } else if let Some(line) = line.strip_prefix("DA:") {
            let Some(file) = &file else { continue };
            let mut numbers = line.split(',');
            let mut next = || numbers.next();
            let (Some(at), Some(times)) = (
                next().and_then(|at| at.parse().ok()),
                next().and_then(|times| times.parse::<u64>().ok()),
            ) else {
                return Err(format!("the coverage file is not read: DA:{line}"));
            };
            let known = hits.entry(file.clone()).or_default().entry(at).or_insert(0);
            *known = known.saturating_add(times);
        }
    }
    Ok(())
}
