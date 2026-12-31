//! The pins of the tools for Python, for the samples that hold a Python file.

use std::process::Command;

/// The version of a tool on this computer's search path.
pub fn version(tool: &str) -> String {
    let out = Command::new(tool).arg("--version").output();
    let out = out.unwrap_or_else(|why| panic!("the samples need {tool} on the search path: {why}"));
    let printed = String::from_utf8(out.stdout).unwrap();
    // `Python 3.12.16`, `ruff 0.17.8`, `black, 26.12.0 (compiled: yes)`, `mypy 2.5.0 (compiled: yes)`
    printed.split_whitespace().nth(1).unwrap().to_string()
}

/// Every tool that dod runs on Python but Black, which only some projects pin.
pub fn python_pins() -> String {
    let (python, ruff, mypy) = (version("python3"), version("ruff"), version("mypy"));
    format!("python {python}\nruff {ruff}\npipx:mypy {mypy}\n")
}
