//! Gives bolero's tests their inputs, and reads what they print. bolero draws its own inputs anew
//! in each run, and one commit has to get one verdict. So it is told to draw none, and dod writes
//! them as files where the test looks for the ones that a project keeps.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::inputs;
use crate::sides::put;

/// What each group of inputs is called in the line that a test ends with.
const COUNTS: [&str; 2] = ["corpus inputs: ", "exhaustive inputs: "];
/// Stands above what a test says of an input that it fails on.
const FAILURE: &str = " Test Failure ";

/// Has a test run on the files that it finds and on nothing else, for as long as they take. Both
/// variables win over what the test sets itself.
pub fn only_files(command: &mut Command) {
    const HOUR: &str = "3600000";
    command
        .env("BOLERO_RANDOM_ITERATIONS", "0")
        .env("BOLERO_RANDOM_TEST_TIME_MS", HOUR);
}

/// Has each test print where it looks for its files, in place of running.
pub fn ask(command: &mut Command) {
    command.env("CARGO_BOLERO_SELECT", "all");
}

/// The files that dod wrote for the tests of one run, which go when it ends.
pub struct Files(Vec<PathBuf>);

impl Files {
    /// `printed` is what the tests answered. Nothing is written outside the copy at `root`,
    /// whatever a test prints.
    pub fn write<'t>(root: &Path, printed: impl Iterator<Item = &'t str>) -> Result<Self, String> {
        let folders: BTreeSet<String> = printed
            .flat_map(str::lines)
            .filter_map(|line| folder(root, line))
            .collect();
        let mut files = Self(Vec::new());
        let inputs = inputs::bytes();
        for folder in folders {
            let folder = format!("{folder}/corpus");
            std::fs::create_dir_all(root.join(&folder))
                .map_err(|why| format!("{folder}: {why}"))?;
            for (number, input) in inputs.iter().enumerate() {
                let name = format!("{folder}/dod-{number:03}");
                put(root, &name, input)?;
                files.0.push(root.join(name));
            }
        }
        Ok(files)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        for file in &self.0 {
            std::fs::remove_file(file).ok();
        }
    }
}

/// The folder of a test by its name from the root, from the line that answers `ask`.
fn folder(root: &Path, line: &str) -> Option<String> {
    let answer: Value = serde_json::from_str(line).ok()?;
    answer.get("__bolero_target")?;
    let folder = Path::new(answer.get("work_dir")?.as_str()?);
    let name = folder.strip_prefix(root).ok()?;
    let is_plain = |part: Component| matches!(part, Component::Normal(_));
    let name = name.components().all(is_plain).then_some(name)?;
    Some(name.to_str()?.into())
}

/// How many inputs a test says that it ran on.
pub fn count(printed: &str) -> usize {
    let lines = printed.lines().filter(|line| line.contains("run time: "));
    let parts = lines.flat_map(|line| line.split(" | "));
    let counts = parts.filter_map(|part| {
        let mut counts = COUNTS.iter();
        let count = counts.find_map(|name| part.strip_prefix(name))?;
        count.trim().parse::<usize>().ok()
    });
    counts.sum()
}

/// What a test says of the input that it fails on, with the place first, as other tests give it.
pub fn failure(printed: &str) -> Option<String> {
    let (_, block) = printed.split_once(FAILURE)?;
    let (_, block) = block.split_once("Input: \n")?;
    let (input, error) = block.split_once("\nError: \n")?;
    let error = error.split("\n====").next().unwrap_or(error);
    let is_kept = |line: &&str| !line.starts_with("note: run with `RUST_BACKTRACE");
    let error: Vec<&str> = error.lines().filter(is_kept).collect();
    let error = error.join("\n");
    // A test that returns `false` or an error names no place.
    let said = if error.starts_with("panicked at ") {
        "the test "
    } else {
        ""
    };
    Some(format!(
        "{said}{}\nInput:\n{}",
        error.trim_end(),
        input.trim_end()
    ))
}
