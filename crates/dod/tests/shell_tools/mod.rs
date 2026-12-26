//! The rule file's table and the pins of shfmt and shellcheck, for the samples that hold a script.

use std::process::Command;

/// One command for each test layer, as a project with no Rust names them.
pub const BATS_LAYERS: &str = "\
## Test layers

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `bats tests/unit` | gate |
| integration | `bats tests/integration` | gate |
| property | `dod prop tests/property` | gate |
| end-to-end | `bats tests/e2e` | gate |
| model | `tlc models` | after merge: models.yml |
| fuzz | `dod prop --bytes tests/fuzz` | gate |
| smoke | `bats tests/smoke` | gate |
| contract | `bats tests/contract` | gate |
";

/// The version of a tool on this computer's search path.
pub fn version(tool: &str) -> String {
    let out = Command::new(tool).arg("--version").output().unwrap();
    let printed = String::from_utf8(out.stdout).unwrap();
    let line = printed.lines().find_map(|l| l.strip_prefix("version: "));
    let version = line.unwrap_or(printed.trim());
    // bats and bashcov write their name before it.
    let name = ["Bats ", "bashcov "];
    let version = name
        .iter()
        .find_map(|name| version.strip_prefix(name))
        .unwrap_or(version);
    version.strip_prefix('v').unwrap_or(version).to_string()
}

pub fn shell_pins() -> String {
    let (shfmt, shellcheck) = (version("shfmt"), version("shellcheck"));
    format!("shfmt {shfmt}\nshellcheck {shellcheck}\n")
}
