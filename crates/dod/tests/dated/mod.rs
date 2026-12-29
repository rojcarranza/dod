//! Packages whose main was committed on a day that no run of the samples moves.

use std::process::Command;

use crate::common::{MANIFEST, Sample, installed};
use crate::shell_tools::{shell_pins, version};

/// Main's commit is of June 16 in UTC, years after any run of these samples. 180 days later is
/// December 13.
pub const AHEAD: &str = "2061-06-15T23:30:00-0200";
/// The same day, years before any run.
pub const PAST: &str = "2021-06-15T23:30:00-0200";

/// A package whose main was committed at `date`. The branch then adds `change`.
pub fn dated(date: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = format!(
        "rust {}\n{}bats {}\n",
        installed(),
        shell_pins(),
        version("bats")
    );
    let mut all = vec![(".tool-versions", pins.as_str())];
    if !main
        .iter()
        .chain(change)
        .any(|(name, _)| *name == "Cargo.toml")
    {
        all.push(("Cargo.toml", MANIFEST));
    }
    all.extend_from_slice(main);
    let sample = Sample::beside(&all, &[]);
    sample.git(&["switch", "--quiet", "main"]);
    let made = Command::new("git")
        .current_dir(&sample.root)
        .args([
            "-c",
            "user.name=Sample",
            "-c",
            "user.email=sample@example.com",
        ])
        .args(["-c", "commit.gpgsign=false", "commit", "--quiet", "--amend"])
        .args(["--no-edit", "--allow-empty"])
        .env("GIT_COMMITTER_DATE", date)
        .status();
    assert!(made.unwrap().success());
    sample.git(&["switch", "--quiet", "--force-create", "change"]);
    sample.commit(change);
    sample
}
