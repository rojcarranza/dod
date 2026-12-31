//! The format rule on Python files where the project's own files name Black.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;

use crate::check::Rule;
use crate::python::Python;
use crate::python_format::Run;
use crate::python_settings::{Tool, speaks_to_black};
use crate::under_main::{Batch, Settles};
use crate::{pins, python_format};

/// The longest path of a temporary folder that Black is left with. Its processes meet at a socket
/// some 32 letters further down, and macOS takes 103 for the whole.
const LONGEST: usize = 60;

pub const RULE: Rule<Python> = python_format::rule(
    "black",
    &pins::BLACK,
    |python| {
        let root = &python.sides.change.tree.root;
        python.tools.version(Tool::Black, root)
    },
    |python| {
        let settings = &python.tools.settled().change;
        settings.looser_formats(Tool::Black)
    },
    |python, pin| python_format::judge(python, pin, Tool::Black),
);

/// Black on each file of a batch, where it prints what it would change or writes it. It takes one
/// settings file for all that it is given, and which one that is depends on what else it is given,
/// so dod names it the nearest above each file.
pub fn format(python: &Python, batch: &Batch, run: Run) -> Result<Vec<Output>, String> {
    let mut by_settings: BTreeMap<PathBuf, Vec<&String>> = BTreeMap::new();
    for place in batch.files.keys() {
        let settings = settings(python, batch.root, place);
        by_settings.entry(settings).or_default().push(place);
    }
    let is_long = std::env::temp_dir().as_os_str().len() > LONGEST;
    let mut outs = Vec::new();
    for (settings, files) in by_settings {
        outs.extend(python.run(Tool::Black, batch, &files, |command| {
            command
                // It leaves out what this matches, even a file that is named to it.
                .args(["--quiet", "--force-exclude", "", "--config"])
                .arg(&settings);
            if run == Run::Prints {
                command.args(["--check", "--diff", "--no-color"]);
            }
            if is_long {
                command.env("TMPDIR", "/tmp");
            }
        })?);
    }
    Ok(outs)
}

/// The nearest `pyproject.toml` that speaks to Black. The one at the root counts even when it does
/// not, since Black reads there which Python the code is for.
fn settings(python: &Python, root: &Path, file: &str) -> PathBuf {
    let folders = Path::new(file).ancestors().skip(1);
    let mut above = folders.map(|folder| root.join(folder).join("pyproject.toml"));
    let nearest = above.find(|path| path.is_file() && speaks_to_black(path));
    let of_root = || Some(root.join("pyproject.toml")).filter(|path| path.is_file());
    let nearest = nearest.or_else(of_root);
    nearest.unwrap_or_else(|| python.empty().join("pyproject.toml"))
}
