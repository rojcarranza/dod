//! What the checks of Python code share: the Python of the project, the programs they start, and the
//! settings of both sides.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use dod_core::Language;
use serde::de::DeserializeOwned;

use crate::python_settings::{PythonSettings, Tool};
use crate::shell::LOCALE;
use crate::sides::{Sides, put};
use crate::toolchain::{find, text};
use crate::under_main::{Batch, Settled, Settles, named};

/// Where uv, Poetry and the editors put a project's own packages.
const OWN: &str = ".venv/bin";
/// Why no program starts where Git tracks `.venv`: what it holds is then the change's own, and a
/// script there could print the pinned version and report nothing.
const TRACKED: &str = "Git tracks `.venv`, so its programs are the change's own and dod starts none \
                       of them: take it out with `git rm -r --cached .venv`";
/// For a project with no settings of ruff. ruff takes the folder of its settings as the root of the
/// project, and tells the project's own modules from others' by what stands there. These are the
/// roots of the copies, and the `src` of each.
const RUFF: &str = "src = [\"change\", \"change/src\", \"main\", \"main/src\", \"under-main\", \
                    \"under-main/src\"]\n";
/// How many files one start of a tool is given, so that their names fit in one command.
const AT_ONCE: usize = 500;

pub struct Python {
    /// The Python that has the project's packages, with its version.
    python: Result<(PathBuf, String), String>,
    ruff: Result<PathBuf, String>,
    black: Result<PathBuf, String>,
    mypy: Result<PathBuf, String>,
    /// The Python that has pytest, and the one that has coverage.py.
    tests: Result<PathBuf, String>,
    coverage: Result<PathBuf, String>,
    /// A folder with no settings in it, which holds what a tool keeps for its next run.
    home: PathBuf,
    /// Settings that say nothing, for a tool whose project has none.
    empty: PathBuf,
    settled: Settled<PythonSettings>,
}

impl Settles for Python {
    type Of = PythonSettings;

    fn settled(&self) -> &Settled<PythonSettings> {
        &self.settled
    }
}

impl Python {
    pub fn gather(root: &Path, sides: &Sides, files: &[String]) -> Result<Self, String> {
        let above = sides.above();
        // Each tool looks for its settings in the folders above the project too, and stops at the
        // first that it finds.
        put(above, "ruff.toml", RUFF)?;
        put(above, "mypy.ini", "[mypy]\n")?;
        put(above, "pyproject.toml", "[tool.black]\n")?;
        let home = above.join("python-home");
        std::fs::create_dir_all(&home).map_err(|why| format!("no temporary folder: {why}"))?;
        let is_tracked = sides
            .change
            .tree
            .tracked
            .iter()
            .any(|name| is_of_venv(name));
        let started = match is_tracked {
            true => Err(TRACKED.into()),
            false => start(root),
        };
        let beside = started.as_ref().ok();
        let tool = |name| match is_tracked {
            true => Err(TRACKED.into()),
            false => tool(root, beside, name),
        };
        Ok(Self {
            ruff: tool("ruff"),
            black: tool("black"),
            mypy: tool("mypy"),
            tests: testing(root, &started),
            coverage: measuring(root, &started),
            python: started.map(|one| (one.itself, one.version)),
            home,
            empty: above.into(),
            settled: Settled::gather(Language::Python, sides, files)?,
        })
    }

    pub fn python(&self) -> Result<&Path, String> {
        Ok(&self.python.as_ref()?.0)
    }

    /// The Python that runs the tests.
    pub fn of_tests(&self) -> Result<&Path, String> {
        Ok(self.tests.as_ref()?)
    }

    pub fn of_coverage(&self) -> Result<&Path, String> {
        Ok(self.coverage.as_ref()?)
    }

    pub fn python_version(&self) -> Result<String, String> {
        Ok(self.python.as_ref()?.1.clone())
    }

    /// Has the project's Python run a script of dod's, which reads the names of files and prints a line
    /// of JSON for each, in their order.
    pub fn read<Answer: DeserializeOwned>(
        &self,
        script: &str,
        root: &Path,
        files: &[&str],
    ) -> Result<Vec<Answer>, String> {
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let mut command = Command::new(self.python()?);
        let mut asked = clean(&mut command)
            .current_dir(root)
            // The first two keep the project's own modules from standing in for Python's.
            .args(["-I", "-S", "-W", "ignore", "-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|why| format!("Python did not start: {why}"))?;
        let names: String = files
            .iter()
            .map(|name| format!("{}\0", named(name)))
            .collect();
        if let Some(mut input) = asked.stdin.take() {
            // It reads every name before it answers. One that ended early says why itself.
            input.write_all(names.as_bytes()).ok();
        }
        let out = asked
            .wait_with_output()
            .map_err(|why| format!("Python did not end: {why}"))?;
        let printed = String::from_utf8_lossy(&out.stdout);
        let answers: Option<Vec<Answer>> = printed
            .lines()
            .map(|line| serde_json::from_str(line).ok())
            .collect();
        let answers = answers.filter(|all| all.len() == files.len() && out.status.success());
        answers.ok_or_else(|| text(&out))
    }

    /// The folder whose settings files say nothing.
    pub fn empty(&self) -> &Path {
        &self.empty
    }

    /// Starts a tool with no setting from outside the project, so that one commit gets one verdict.
    pub fn command(&self, tool: Tool, at: &Path) -> Result<Command, String> {
        let program = match tool {
            Tool::Ruff => &self.ruff,
            Tool::Black => &self.black,
            Tool::Mypy => &self.mypy,
        };
        let mut command = Command::new(program.as_ref()?);
        clean(&mut command);
        command
            .current_dir(at)
            .env("XDG_CONFIG_HOME", &self.home)
            .env("XDG_CACHE_HOME", &self.home)
            .env("BLACK_CACHE_DIR", &self.home);
        // Packages that were installed for this account stand below the home folder: those that mypy
        // asks Python for, and those that Black and mypy are made of. Both are given a settings
        // file, so they look for none there.
        if tool == Tool::Ruff {
            command.env("HOME", &self.home);
        }
        Ok(command)
    }

    /// The version a tool prints: `ruff 0.17.8`, `black, 26.12.0 (compiled: no)` or `mypy 2.5.0
    /// (compiled: yes)`.
    pub fn version(&self, tool: Tool, at: &Path) -> Result<String, String> {
        let out = self
            .command(tool, at)?
            .arg("--version")
            .output()
            .map_err(|why| format!("it did not start: {why}"))?;
        let printed = text(&out);
        let version = printed.lines().next().and_then(|line| {
            let mut words = line.split_whitespace();
            words.find(|word| word.starts_with(|letter: char| letter.is_ascii_digit()))
        });
        match version {
            Some(version) if out.status.success() => Ok(version.into()),
            _ => Err(printed.trim().into()),
        }
    }

    /// Starts a tool on the files of a batch, a part of them at a time. `more` gives the arguments
    /// before the names.
    pub fn run(
        &self,
        tool: Tool,
        batch: &Batch,
        files: &[&String],
        more: impl Fn(&mut Command),
    ) -> Result<Vec<Output>, String> {
        let runs = files.chunks(AT_ONCE).map(|files| {
            let mut command = self.command(tool, batch.root)?;
            more(&mut command);
            command
                .args(files.iter().map(|place| named(place)))
                .output()
                .map_err(|why| format!("the tool did not start: {why}"))
        });
        runs.collect()
    }
}

/// No setting of this shell, and what is read and printed is UTF-8.
pub fn clean(command: &mut Command) -> &mut Command {
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        let sets = ["PYTHON", "MYPY", "RUFF_", "BLACK_"];
        let colors = ["FORCE_COLOR", "CLICOLOR_FORCE"];
        if sets.iter().any(|start| text.starts_with(start)) || colors.contains(&&*text) {
            command.env_remove(&name);
        }
    }
    command
        .env("LC_ALL", LOCALE)
        .env("PYTHONUTF8", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
}

/// A disk of macOS opens `.VENV` as `.venv`.
fn is_of_venv(name: &str) -> bool {
    let first = name.split('/').next().unwrap_or_default();
    first.eq_ignore_ascii_case(".venv")
}

struct Started {
    /// The file that was started.
    asked: PathBuf,
    /// The one that ran, which a stand-in such as pyenv's leads to.
    itself: PathBuf,
    version: String,
}

/// The Python of the project's own `.venv`, whether or not this shell uses it, and otherwise the
/// first on the search path.
fn start(root: &Path) -> Result<Started, String> {
    const ASK: &str = "import sys\nv = sys.version_info\n\
        print('.'.join(map(str, v[:3])) + ('' if v[3] == 'final' else v[3] + str(v[4])))\n\
        print(sys.executable)";
    let own = root.join(OWN).join("python");
    let asked = match own.is_file() {
        true => own,
        false => find(root, "python3").or_else(|why| find(root, "python").map_err(|_| why))?,
    };
    let mut command = Command::new(&asked);
    let out = clean(&mut command)
        .current_dir(root)
        .args(["-I", "-S", "-c", ASK])
        .output()
        .map_err(|why| format!("Python did not start: {why}"))?;
    let printed = String::from_utf8_lossy(&out.stdout);
    let mut lines = printed.lines();
    match (lines.next(), lines.next()) {
        (Some(version), Some(itself)) if out.status.success() => Ok(Started {
            version: version.into(),
            itself: itself.into(),
            asked,
        }),
        _ => Err(text(&out).trim().into()),
    }
}

/// A tool from the project's own `.venv`, and otherwise the first on the search path.
fn tool(root: &Path, python: Option<&Started>, name: &str) -> Result<PathBuf, String> {
    let own = root.join(OWN).join(name);
    if own.is_file() {
        return Ok(own);
    }
    let found = find(root, name)?;
    // pyenv puts a stand-in beside its stand-in for Python. It takes the version from the folder it
    // runs in, so on the copy of main it could start another tool than was checked.
    let itself = python.and_then(|python| {
        let is_beside = found.parent() == python.asked.parent();
        let itself = python.itself.with_file_name(name);
        (is_beside && itself.is_file()).then_some(itself)
    });
    Ok(itself.unwrap_or(found))
}

/// The Python that the tests run on: that of the project's own `.venv`, and otherwise the one that
/// pytest runs under. A program that mise or pipx installed has a Python of its own.
fn testing(root: &Path, python: &Result<Started, String>) -> Result<PathBuf, String> {
    let started = python.as_ref()?;
    if started.asked.starts_with(root.join(OWN)) {
        return Ok(started.asked.clone());
    }
    let beside = tool(root, Some(started), "pytest").ok().and_then(under);
    Ok(beside.unwrap_or_else(|| started.itself.clone()))
}

/// The Python that has coverage.py, which may stand apart from the one of the tests.
fn measuring(root: &Path, python: &Result<Started, String>) -> Result<PathBuf, String> {
    let started = python.as_ref()?;
    let beside = tool(root, Some(started), "coverage").ok().and_then(under);
    beside.map_or_else(|| testing(root, python), Ok)
}

/// The Python of the environment that a program is installed in.
fn under(program: PathBuf) -> Option<PathBuf> {
    // The program of an environment is a file there, and a tool manager links to it from elsewhere.
    let program = program.canonicalize().ok()?;
    let mut pythons = ["python3", "python"]
        .iter()
        .map(|name| program.with_file_name(name));
    pythons.find(|python| python.is_file())
}

/// The folder that a file is imported from as mypy has it: the one that holds its outermost package,
/// or its own where it is in none.
pub fn import_folder<'f>(root: &Path, file: &'f str) -> &'f str {
    let above = |path: &'f str| path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let is_package = |folder: &&str| {
        let init = |name: &&str| root.join(folder).join(name).is_file();
        !folder.is_empty() && ["__init__.py", "__init__.pyi"].iter().any(init)
    };
    let own = above(file);
    let folders = std::iter::successors(Some(own), |folder| {
        (!folder.is_empty()).then(|| above(folder))
    });
    // A folder with no such file within a package is a part of it too, unless no `import` could
    // name it.
    let may_be_named = |folder: &&str| {
        let name = folder.rsplit('/').next().unwrap_or_default();
        !name.starts_with(|first: char| first.is_ascii_digit())
            && name.chars().all(|one| one.is_alphanumeric() || one == '_')
    };
    let folders = folders.take_while(|folder| is_package(folder) || may_be_named(folder));
    let outermost = folders.filter(is_package).last();
    outermost.map_or(own, above)
}
