//! Projects that hold Python code, for the samples that change it.

use crate::common::{Sample, installed};
use crate::python_tools::python_pins;
use crate::shell_tools::{BATS_LAYERS, shell_pins};

pub const CLEAN: &str = "print(\"one\")\n";

/// A project on main and the branch's change to it. The pins match wherever the samples run.
pub fn project(main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    pinned(&python_pins(), main, change)
}

pub fn pinned(pins: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let mut all = vec![(".tool-versions", pins), ("AGENTS.md", BATS_LAYERS)];
    all.extend_from_slice(main);
    Sample::beside(&all, change)
}

const SCRIPT: &str = "#!/bin/bash\necho one\n";

/// The given code of Rust and of Python beside a script.
pub fn three_languages(rust: &str, python: &str) -> Sample {
    let pins = format!("rust {}\n{}{}", installed(), shell_pins(), python_pins());
    Sample::package(&[
        (".tool-versions", &pins),
        ("src/lib.rs", rust),
        ("run.sh", SCRIPT),
        ("app.py", python),
    ])
}
