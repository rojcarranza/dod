//! The steps of a workflow, run as they stand in its file, with a stand-in for each program that would
//! ask GitHub.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The script of the step whose text holds `mark`, without the spaces that YAML puts before it.
pub fn step(workflow: &str, mark: &str) -> String {
    let start = workflow.find(mark).expect("the step");
    let (_, script) = workflow[start..].split_once("run: |\n").unwrap();
    let spaces = script.len() - script.trim_start_matches(' ').len();
    let own = script
        .lines()
        .take_while(|line| line.is_empty() || line.len() - line.trim_start().len() >= spaces);
    let own: Vec<&str> = own.map(|line| line.get(spaces..).unwrap_or("")).collect();
    own.join("\n").trim_end().to_string() + "\n"
}

/// An empty folder for one test, with a program in `bin`. It goes with the test.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str, program: &str, text: &str) -> Self {
        // Two runs of the tests may share the folder of cargo.
        let name = format!("{name}-{}", std::process::id());
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let folder = Self(root);
        folder.program(program, text);
        folder
    }

    pub fn program(&self, name: &str, text: &str) {
        let program = self.0.join("bin").join(name);
        std::fs::write(&program, text).unwrap();
        std::fs::set_permissions(program, Permissions::from_mode(0o755)).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Runs the script as GitHub runs a step, with these variables and what every step has.
pub fn start(script: &str, root: &Path, set: &[(&str, &str)]) -> Output {
    let path = std::env::var("PATH").unwrap();
    Command::new("bash")
        .args([
            "--noprofile",
            "--norc",
            "-e",
            "-o",
            "pipefail",
            "-c",
            script,
        ])
        .current_dir(root)
        .env("PATH", format!("{}/bin:{path}", root.display()))
        .env("HOME", root)
        .env("RUNNER_TEMP", root)
        .env("GITHUB_STEP_SUMMARY", root.join("summary.md"))
        .env("GITHUB_OUTPUT", root.join("output"))
        .envs(set.iter().copied())
        .output()
        .unwrap()
}
