//! The build of a Java project: whether Maven or Gradle builds it, and how dod starts either one on a
//! copy of the project, with no setting that would let an error pass.

use std::path::{Path, PathBuf};
use std::process::Command;

use dod_core::File;

use crate::check::Code;
use crate::files::git;
use crate::java::{Java, Program, output};
use crate::java_settings::JavaSettings;
use crate::pins::{self, Pinned};
use crate::report::Fix;
use crate::sides::put;
use crate::toolchain::text;
use crate::under_main::Settings;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Build {
    Maven,
    Gradle,
}

/// What a build printed, and whether it ended well.
pub struct Built {
    pub root: PathBuf,
    pub is_done: bool,
    pub printed: String,
    /// What Maven said of its own work.
    pub steps: String,
}

/// What Maven prints without `-X`, and what it says with it. A line with no mark goes on with the one
/// above it, and a line that starts with `at` is a place in Maven's own code.
fn told_apart(printed: &str) -> (String, String) {
    let (mut plain, mut steps) = (String::new(), String::new());
    let mut is_step = false;
    for line in printed.lines() {
        if line.starts_with('[') {
            is_step = line.starts_with("[DEBUG]");
        } else if line.trim_start().starts_with("at ") {
            continue;
        }
        let said = if is_step { &mut steps } else { &mut plain };
        said.push_str(line);
        said.push('\n');
    }
    (plain, steps)
}

const INIT: &str = include_str!("dod.init.gradle");

impl Build {
    /// The one of the change.
    pub fn of(java: &Code<Java>) -> Result<Self, Fix> {
        Self::at(&java.sides.change.tree.root, java.tracked)
    }

    /// The one whose files stand at the root of a tree. Where both do, the one that is pinned there.
    pub fn at(root: &Path, tracked: &[File]) -> Result<Self, Fix> {
        const GRADLE: [&str; 4] = [
            "settings.gradle",
            "settings.gradle.kts",
            "build.gradle",
            "build.gradle.kts",
        ];
        let is_there = |name: &str| tracked.iter().any(|file| file.path == name);
        let is_pinned = |pinned: &Pinned| pinned.is_named(root, tracked);
        match (
            is_there("pom.xml"),
            GRADLE.iter().any(|name| is_there(name)),
        ) {
            (true, false) => Ok(Self::Maven),
            (false, true) => Ok(Self::Gradle),
            (true, true) => match (is_pinned(&pins::MAVEN), is_pinned(&pins::GRADLE)) {
                (true, false) => Ok(Self::Maven),
                (false, true) => Ok(Self::Gradle),
                _ => Err(Fix {
                    saw: "the project has a build of Maven and one of Gradle".into(),
                    cause: "dod takes the one that the project pins, and it pins both or neither"
                        .into(),
                    write: "pin the one that builds the project, and take out the pin of the other"
                        .into(),
                }),
            },
            (false, false) => Err(Fix {
                saw: "no pom.xml, settings.gradle or build.gradle stands at the root".into(),
                cause:
                    "dod has Maven or Gradle compile Java, which takes the project's own packages"
                        .into(),
                write: "have a build of Maven or Gradle at the root compile each Java file".into(),
            }),
        }
    }

    pub fn program(self) -> Program {
        match self {
            Self::Maven => Program::Maven,
            Self::Gradle => Program::Gradle,
        }
    }

    /// Starts it on a copy of `root` with the name `copy`. `settings` are those that the copy holds.
    pub fn run(
        self,
        java: &Code<Java>,
        root: &Path,
        settings: &JavaSettings,
        copy: &str,
        more: impl Fn(&mut Command),
    ) -> Result<Built, String> {
        let root = java.sides.scratch(root, copy)?;
        // The change may have deleted a module that main's settings name, and Maven stops at one that
        // is not there.
        for (name, file) in settings.files() {
            let path = root.join(name);
            if let (false, Some(folder)) = (path.exists(), path.parent()) {
                std::fs::create_dir_all(folder).map_err(|why| format!("{name}: {why}"))?;
                put(&root, name, &file.text)?;
            }
        }
        // Spotless takes the ends of lines from Git's attributes, which it reads in a repository alone.
        git(Some(&root), &["init", "--quiet", "--template="])?;
        // A build may read the last commit, and then it stops where there is none.
        let mut commit = vec!["-c", "user.name=dod", "-c", "user.email=dod@localhost"];
        commit.extend([
            "-c",
            "commit.gpgSign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ]);
        commit.extend(["commit", "--quiet", "--allow-empty", "--message=dod"]);
        git(Some(&root), &commit)?;
        let mut command = java.tools.command(self.program(), &root)?;
        match self {
            Self::Maven => {
                command.args(["--batch-mode", "--no-transfer-progress", "--fail-at-end"]);
                // With `-X` it says what each step is set to, whichever file or variable set it, and one
                // thread keeps what two steps say apart.
                command.args(["-Dstyle.color=never", "-X", "--threads", "1"]);
                command.env("MAVEN_OPTS", "-Duser.language=en");
            }
            Self::Gradle => {
                put(java.sides.above(), "dod.init.gradle", INIT)?;
                let init = java.sides.above().join("dod.init.gradle");
                command.args(["--no-daemon", "--console=plain", "--continue"]);
                command.args(["--no-build-cache", "--no-configuration-cache", "--no-scan"]);
                command.arg("--init-script").arg(init);
            }
        }
        more(&mut command);
        let out = output(command)?;
        let (printed, steps) = match self {
            Self::Maven => told_apart(&text(&out)),
            Self::Gradle => (text(&out), String::new()),
        };
        Ok(Built {
            root,
            is_done: out.status.success(),
            printed,
            steps,
        })
    }
}

impl Built {
    /// What dod's script printed under a name, in the order it came.
    pub fn said<'b>(&'b self, name: &'b str) -> impl Iterator<Item = &'b str> {
        let lines = self.printed.lines();
        lines.filter_map(move |line| {
            let (of, value) = line.strip_prefix("dod-")?.split_once('\t')?;
            (of == name).then_some(value)
        })
    }

    /// The name of a file from the root, for one that the build names whole.
    pub fn name(&self, path: &str) -> Option<String> {
        let path = Path::new(path.trim()).strip_prefix(&self.root).ok()?;
        Some(path.to_string_lossy().into_owned())
    }

    /// Every file of this name below the copy.
    pub fn files(&self, name: &str) -> Vec<PathBuf> {
        fn look(folder: &Path, name: &str, found: &mut Vec<PathBuf>) {
            let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
            for entry in entries {
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => look(&entry.path(), name, found),
                    Ok(_) if entry.file_name() == name => found.push(entry.path()),
                    _ => {}
                }
            }
        }
        let mut found = Vec::new();
        look(&self.root, name, &mut found);
        found.sort();
        found
    }
}
