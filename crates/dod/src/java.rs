//! What the checks of Java code share: the programs they start, the Java that those run on, and the
//! settings of both sides.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use dod_core::{Language, Pin};

use crate::check::{Code, Outcome};
use crate::github::without_token;
use crate::java_settings::JavaSettings;
use crate::pins;
use crate::shell::LOCALE;
use crate::sides::Sides;
use crate::tlc;
use crate::toolchain::{find, text};
use crate::under_main::{Settled, Settles};

/// How many files one start of a tool is given, so that their names fit in one command.
pub const AT_ONCE: usize = 500;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Program {
    Maven,
    Gradle,
    GoogleJavaFormat,
    Pmd,
    Checkstyle,
}

struct Jdk {
    home: PathBuf,
    version: String,
}

pub struct Java {
    jdk: Result<Jdk, String>,
    maven: Result<PathBuf, String>,
    gradle: Result<PathBuf, String>,
    google_java_format: Result<PathBuf, String>,
    pmd: Result<PathBuf, String>,
    checkstyle: Result<PathBuf, String>,
    settled: Settled<JavaSettings>,
}

impl Settles for Java {
    type Of = JavaSettings;

    fn settled(&self) -> &Settled<JavaSettings> {
        &self.settled
    }
}

impl Java {
    pub fn gather(root: &Path, sides: &Sides, files: &[String]) -> Result<Self, String> {
        let mut settled: Settled<JavaSettings> = Settled::gather(Language::Java, sides, files)?;
        settled.change.with_sealed(&sides.change.sealed);
        Ok(Self {
            jdk: jdk(root),
            maven: find(root, "mvn"),
            gradle: find(root, "gradle"),
            google_java_format: find(root, "google-java-format"),
            pmd: find(root, "pmd"),
            checkstyle: checkstyle(root),
            settled,
        })
    }

    fn program(&self, program: Program) -> Result<&Path, String> {
        let found = match program {
            Program::Maven => &self.maven,
            Program::Gradle => &self.gradle,
            Program::GoogleJavaFormat => &self.google_java_format,
            Program::Pmd => &self.pmd,
            Program::Checkstyle => &self.checkstyle,
        };
        found.as_deref().map_err(String::clone)
    }

    /// Starts a tool with no variable of this shell that would set it otherwise, on the Java that the
    /// pins were judged by. What an account keeps for Maven and for Gradle in its home folder stays:
    /// a company's own package server and the sign-in to it are set there.
    pub fn command(&self, program: Program, at: &Path) -> Result<Command, String> {
        let path = self.program(program)?;
        let home = self.jdk.as_ref().map(|jdk| &jdk.home);
        let mut command = match (program, home) {
            (Program::Checkstyle, home) => {
                let mut java = Command::new(home.map_err(String::clone)?.join("bin/java"));
                java.arg("-jar").arg(path);
                java
            }
            _ => Command::new(path),
        };
        clean(&mut command).current_dir(at);
        if let Ok(home) = home {
            let path = std::env::var_os("PATH").unwrap_or_default();
            let folders = std::iter::once(home.join("bin")).chain(std::env::split_paths(&path));
            if let Ok(path) = std::env::join_paths(folders) {
                command.env("PATH", path);
            }
            command.env("JAVA_HOME", home);
        }
        Ok(command)
    }

    /// The version that a tool prints, each in a line of its own way.
    pub fn version(&self, program: Program, at: &Path) -> Result<String, String> {
        let (starts, ask) = match program {
            Program::Maven => ("Apache Maven ", "--version"),
            Program::Gradle => ("Gradle ", "--version"),
            Program::GoogleJavaFormat => ("google-java-format: Version ", "--version"),
            Program::Pmd => ("PMD ", "--version"),
            Program::Checkstyle => ("Checkstyle version: ", "--version"),
        };
        let out = self.command(program, at)?.arg(ask).output();
        let out = out.map_err(|why| format!("it did not start: {why}"))?;
        let printed = text(&out);
        let version = printed.lines().find_map(|line| {
            let version = line.trim().strip_prefix(starts)?;
            let version = version.split_whitespace().next()?;
            let is_one = version.starts_with(|first: char| first.is_ascii_digit());
            is_one.then(|| version.to_string())
        });
        match version {
            Some(version) if out.status.success() => Ok(version),
            _ => Err(printed.trim().into()),
        }
    }

    pub fn jdk_version(&self) -> Result<String, String> {
        let jdk = self.jdk.as_ref().map_err(String::clone)?;
        Ok(jdk.version.clone())
    }
}

/// Why a tool that runs on Java cannot be trusted, where that is not the pinned Java.
pub fn other_jdk(java: &Code<Java>, rule: &str) -> Option<Outcome> {
    let root = &java.sides.change.tree.root;
    let version = java.tools.jdk_version();
    let state = pins::JAVA.judge(root, java.tracked, version, rule, "Java");
    let fix = state.fix?;
    Some(Outcome {
        issues: state.issues,
        ..Outcome::refused(java.status(state.pin, None), fix, state.log)
    })
}

/// The version of one of them where the project's files are, for a rule.
pub fn version(java: &Code<Java>, program: Program) -> Result<String, String> {
    // A wrapper or a setting of the project's own has no say in the folder above the copies.
    java.tools.version(program, java.sides.above())
}

pub fn no_main(java: &Code<Java>, pin: Pin) -> Option<Outcome> {
    let why = java.sides.main.as_ref().err()?;
    Some(java.no_main(pin, why))
}

pub fn output(mut command: Command) -> Result<Output, String> {
    command
        .output()
        .map_err(|why| format!("the tool did not start: {why}"))
}

fn clean(command: &mut Command) -> &mut Command {
    const SETS: [&str; 8] = [
        "MAVEN_",
        "MVN",
        "GRADLE_",
        "ORG_GRADLE_",
        "PMD_",
        "CHECKSTYLE_",
        "JAVA_OPTS",
        "JAVACMD",
    ];
    /// Where Gradle keeps the packages that it fetched.
    const KEPT: &str = "GRADLE_USER_HOME";
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if text != KEPT && SETS.iter().any(|start| text.starts_with(start)) {
            command.env_remove(&name);
        }
    }
    for name in tlc::VARIABLES {
        command.env_remove(name);
    }
    without_token(command)
        // `/etc/mavenrc` and `~/.mavenrc` are scripts that would set the variables again.
        .env("MAVEN_SKIP_RC", "1")
        .env("LC_ALL", LOCALE)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
}

/// The first Java on the search path. What stands there may be a stand-in, as on macOS, so it is asked
/// where it is itself.
fn jdk(root: &Path) -> Result<Jdk, String> {
    let mut command = Command::new(find(root, "java")?);
    command.args(["-XshowSettings:properties", "-version"]);
    clean(&mut command).current_dir(root);
    let out = command.output();
    let out = out.map_err(|why| format!("Java did not start: {why}"))?;
    let printed = text(&out);
    let value = |name: &str| {
        let mut lines = printed.lines().filter_map(|line| line.split_once(" = "));
        let (_, value) = lines.find(|(of, _)| of.trim() == name)?;
        Some(value.trim())
    };
    match (value("java.home"), value("java.version")) {
        (Some(home), Some(version)) if out.status.success() => Ok(Jdk {
            home: home.into(),
            version: pins::java_version(version),
        }),
        _ => Err(printed.trim().into()),
    }
}

/// Checkstyle is no program but a file that Java opens, named by its release.
pub fn checkstyle(root: &Path) -> Result<PathBuf, String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let is_it = |name: &str| name.starts_with("checkstyle-") && name.ends_with("-all.jar");
    for folder in std::env::split_paths(&path) {
        let files = std::fs::read_dir(root.join(folder)).into_iter().flatten();
        let files = files.flatten().filter(|file| {
            let name = file.file_name();
            is_it(&name.to_string_lossy())
        });
        let mut jars: Vec<PathBuf> = files.map(|file| file.path()).collect();
        jars.sort();
        if let Some(jar) = jars.pop() {
            return Ok(jar);
        }
    }
    Err("checkstyle-<version>-all.jar is not on the search path".into())
}
