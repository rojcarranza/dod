//! The pins of the tools for Java, for the samples that hold a Java file.

use std::process::Command;

/// The version of a tool on this computer's search path.
pub fn version(tool: &str) -> String {
    // Checkstyle is a file that Java opens, and its name holds its release.
    if tool == "checkstyle" {
        let path = std::env::var_os("PATH").unwrap();
        let files = std::env::split_paths(&path).flat_map(std::fs::read_dir);
        let mut names = files
            .flatten()
            .map(|file| file.unwrap().file_name().into_string().unwrap());
        let release = names.find_map(|name| {
            let release = name.strip_prefix("checkstyle-")?;
            Some(release.strip_suffix("-all.jar")?.to_string())
        });
        return release.expect("the samples need Checkstyle's file on the search path");
    }
    let out = Command::new(tool).arg("--version").output();
    let out = out.unwrap_or_else(|why| panic!("the samples need {tool} on the search path: {why}"));
    let printed = [out.stdout, out.stderr].concat();
    let printed = String::from_utf8(printed).unwrap();
    let starts = [
        "Apache Maven ",
        "Gradle ",
        "google-java-format: Version ",
        "PMD ",
    ];
    let mut lines = printed.lines();
    let release = lines.find_map(|line| starts.iter().find_map(|start| line.strip_prefix(start)));
    let release = release.unwrap_or_else(|| panic!("{tool} names no version: {printed}"));
    release.split(' ').next().unwrap().to_string()
}

pub const MAVEN: &str = "mvn";
pub const GRADLE: &str = "gradle";

/// A pin of Maven or of Gradle, for `.tool-versions`.
pub fn build_pin(build: &str) -> String {
    let name = if build == MAVEN { "maven" } else { build };
    format!("{name} {}\n", version(build))
}

/// The pins of every tool that dod runs on Java, for `.tool-versions`.
pub fn java_pins(build: &str) -> String {
    format!("{}{}", build_pin(build), lint_pins())
}

/// The same for a sample that no build has to read.
pub fn lint_pins() -> String {
    format!(
        "google-java-format {}\npmd {}\ncheckstyle {}\n",
        version("google-java-format"),
        version("pmd"),
        version("checkstyle")
    )
}
