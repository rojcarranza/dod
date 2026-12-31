//! The first stage on a change whose main has a fixed day, for the samples with an end date.

use std::process::Command;

use serde_json::Value;

use crate::project::Project;

/// Before every end date in the samples, and years after any run of them.
const MAINS_DAY: &str = "2061-06-15T12:00:00Z";

/// What the first stage says of a small package and a change to it. A text such as
/// `-> lib/one.sh` stands for a link to that place.
pub fn first(name: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Value {
    first_after(name, main, &[], change)
}

/// The same, where the change starts with these commands of Git, such as `mv one.sh two.sh`.
pub fn first_after(
    name: &str,
    main: &[(&str, &str)],
    commands: &[&str],
    change: &[(&str, &str)],
) -> Value {
    let shfmt = Command::new("shfmt").arg("--version").output().unwrap();
    let shfmt = String::from_utf8(shfmt.stdout).unwrap();
    let pin = format!("shfmt {}\n", shfmt.trim().trim_start_matches('v'));
    let project = Project::new(name, ".tool-versions", &pin);
    let git = |args: &[&str]| {
        let git = Command::new("git")
            .current_dir(&project.root)
            .args([
                "-c",
                "user.name=Sample",
                "-c",
                "user.email=sample@example.com",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .env("GIT_COMMITTER_DATE", MAINS_DAY)
            .status();
        assert!(git.unwrap().success(), "git {args:?}");
    };
    for (branch, commands, files) in [("main", &[][..], main), ("change", commands, change)] {
        git(&["switch", "--quiet", "--create", branch]);
        for command in commands {
            git(&command.split(' ').collect::<Vec<_>>());
        }
        for (file, text) in files {
            let file = project.root.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            match text.strip_prefix("-> ") {
                Some(place) => std::os::unix::fs::symlink(place, file).unwrap(),
                None => std::fs::write(file, text).unwrap(),
            }
        }
        git(&["add", "--all"]);
        git(&["commit", "--quiet", "--message", branch]);
    }
    let report = project.beside.join("report.json");
    let out = project.dod(&["check", "--static", "--json", report.to_str().unwrap()]);
    let report = std::fs::read_to_string(report).unwrap_or_else(|why| panic!("{why}: {out:?}"));
    serde_json::from_str(&report).unwrap()
}
