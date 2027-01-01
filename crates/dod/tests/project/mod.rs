//! A project of one document, for which dod answers with no tool to run and no network.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "../stand_in/mod.rs"]
mod stands_in;

use stands_in::stand_in;

/// Its folders go with it.
pub struct Project {
    pub root: PathBuf,
    /// What stands beside it: the stand-ins for curl and git with the answers they give, and dod's cache.
    pub beside: PathBuf,
}

impl Project {
    /// `name` keeps the projects of tests that run at the same time apart.
    pub fn new(name: &str, file: &str, content: &str) -> Self {
        // Two runs of the tests may share the folder of cargo.
        let name = format!("{name}-{}", std::process::id());
        let beside = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::remove_dir_all(&beside).ok();
        let root = beside.join("project");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(file), content).unwrap();
        for args in [["init", "--quiet"], ["add", file]] {
            let git = Command::new("git").current_dir(&root).args(args).status();
            assert!(git.unwrap().success(), "git {args:?}");
        }
        // The stand-ins then answer as with no network, so that no test asks GitHub.
        for program in ["curl", "git"] {
            stand_in(&beside, program);
        }
        std::fs::write(beside.join("offline"), "").unwrap();
        Self { root, beside }
    }

    pub fn dod(&self, args: &[&str]) -> Output {
        let path = std::env::var_os("PATH").unwrap();
        let path = [self.beside.clone()]
            .into_iter()
            .chain(std::env::split_paths(&path));
        Command::new(env!("CARGO_BIN_EXE_dod"))
            .current_dir(&self.root)
            .args(args)
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("XDG_CACHE_HOME", self.beside.join("cache"))
            .output()
            .unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.beside).ok();
    }
}
