//! The Rust toolchain on the search path: which release it is, and how a program of it is started.

use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::github::without_token;
use crate::llvm_cov;

pub struct Toolchain {
    path: OsString,
}

impl Toolchain {
    /// The toolchain that runs in the project itself. Its own programs come first on the search
    /// path from then on: in a copy of main, rustup would run whatever main's toolchain file
    /// names, and mise would refuse a configuration it was never told to trust.
    pub fn of(root: &Path) -> Self {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let found = Self { path };
        let programs = found
            .command(root, "rustc")
            .args(["--print", "sysroot"])
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| Path::new(String::from_utf8_lossy(&out.stdout).trim()).join("bin"))
            .filter(|programs| programs.join("rustc").is_file());
        let Some(programs) = programs else {
            return found;
        };
        let folders = std::iter::once(programs).chain(std::env::split_paths(&found.path));
        std::env::join_paths(folders).map_or(found, |path| Self { path })
    }

    pub fn command(&self, at: &Path, tool: &str) -> Command {
        let mut command = Command::new(tool);
        // dod installs nothing, and rustup would fetch a toolchain that the project pins.
        without_token(&mut command)
            .current_dir(at)
            .env("PATH", &self.path)
            .env("RUSTUP_AUTO_INSTALL", "0")
            .stdin(Stdio::null());
        command
    }

    /// Cargo and what it starts, with no setting of this shell: one commit has to get one verdict,
    /// whatever `RUSTFLAGS` says here. What cargo needs to reach a registry stays.
    pub fn cargo(&self, at: &Path, program: &str) -> Command {
        const KEPT: [&str; 4] = ["CARGO_HOME", "CARGO_HTTP_", "CARGO_NET_", "CARGO_REGISTR"];
        let mut command = self.command(at, program);
        for (name, _) in std::env::vars_os() {
            let name_text = name.to_string_lossy();
            let sets = ["CARGO", "CLIPPY_", "RUSTC", "RUSTDOC", "RUSTFLAGS"];
            if (sets.iter().chain(&llvm_cov::VARIABLES)).any(|start| name_text.starts_with(start))
                && !KEPT.iter().any(|start| name_text.starts_with(start))
            {
                command.env_remove(&name);
            }
        }
        // `build.warnings = "deny"` would fail the build for what Lint judges.
        command
            .env("CARGO_BUILD_WARNINGS", "warn")
            .env("CARGO_INCREMENTAL", "0");
        command
    }

    /// The Rust release that every one of the programs belongs to, such as `1.97.0`.
    ///
    /// rustfmt and clippy number themselves apart from Rust, so the release is that of the rustc
    /// beside them, and only when both name one commit. A rustup proxy with no program behind it
    /// exits 1, as a finding does, so this also has to succeed before the tool judges a file.
    pub fn release(&self, at: &Path, programs: &[&str]) -> Result<String, String> {
        let programs = programs
            .iter()
            .map(|program| Ok((*program, self.version(at, program)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let (release, beside) = self.version(at, "rustc")?;
        for (program, (number, built)) in programs {
            // Cargo is built from a repository of its own, and takes Rust's number.
            if program == "cargo" && number != release {
                return Err(format!("cargo is {number} and rustc is {release}"));
            }
            // The two shorten the hash to different lengths.
            if program != "cargo" && !built.starts_with(&beside) && !beside.starts_with(&built) {
                return Err(format!(
                    "{program} was built from commit {built} and rustc from {beside}"
                ));
            }
        }
        Ok(release)
    }

    /// The number and the commit a tool prints, as in `rustc 1.97.0 (8bab26f4f ...)`.
    fn version(&self, at: &Path, tool: &str) -> Result<(String, String), String> {
        let out = self
            .command(at, tool)
            .arg("--version")
            .output()
            .map_err(|why| format!("{tool} did not start: {why}"))?;
        if !out.status.success() {
            return Err(text(&out).trim().to_string());
        }
        let printed = String::from_utf8_lossy(&out.stdout);
        let mut words = printed.split_whitespace().skip(1);
        let number = words.next();
        let commit = words.next().and_then(|word| word.strip_prefix('('));
        match (number, commit) {
            (Some(number), Some(commit)) if !commit.is_empty() => {
                Ok((number.into(), commit.into()))
            }
            _ => Err(format!("{tool} names no commit: {}", printed.trim())),
        }
    }
}

/// The first file of this name on the search path, seen from the project's root.
fn first(root: &Path, name: &str, is_it: fn(&Path) -> bool) -> Result<PathBuf, String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|folder| root.join(folder).join(name))
        .find(|path| is_it(path))
        .ok_or_else(|| format!("{name} is not on the search path"))
}

/// Finds a file that another program opens, and that nobody can start by itself.
pub fn find_file(root: &Path, name: &str) -> Result<PathBuf, String> {
    first(root, name, Path::is_file)
}

/// Finds a program from the project's root.
pub fn find(root: &Path, program: &str) -> Result<PathBuf, String> {
    let found = first(root, program, |path| {
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })?;
    // mise may put a link to itself there in place of each tool. That one takes the version from
    // the folder it runs in, so on the copy of main it could start another than was checked, and
    // dod never runs the tool manager.
    match found.canonicalize() {
        Ok(real) if real.file_name().is_some_and(|name| name == "mise") => Err(format!(
            "{program} on the search path is mise's stand-in for it. `mise exec -- dod check` puts \
             the tools themselves there"
        )),
        _ => Ok(found),
    }
}

/// Runs a program on a text. It has to read the whole before it writes, or the two wait for each
/// other.
pub fn on_text(program: &mut Command, text: &[u8]) -> std::io::Result<Output> {
    let mut run = program
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let given = run.stdin.take().map(|mut input| input.write_all(text));
    let out = run.wait_with_output()?;
    given.transpose().map(|_| out)
}

pub fn text(out: &Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    text
}
