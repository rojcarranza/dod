//! Runs bashcov, which counts from Bash's trace how often each line ran.
//!
//! dod has it read the trace that the layers' own run left, and not run the tests. Under bashcov
//! each script would get this shell's options, the Bash of macOS would write its trace between what
//! a test prints, and a line of text in `$(...)` would count for another line of the file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use dod_core::Hits;
use serde_json::Value;

use crate::bash_trace::{OLDEST, Ran};
use crate::runners;
use crate::toolchain::{find, text};

/// Variables with which a shell has Ruby load more, or SimpleCov, in which bashcov counts, drop what
/// it counted.
const VARIABLES: [&str; 2] = ["RUBYOPT", "SIMPLECOV_"];
/// Hands bashcov the records of a file in the form it asks Bash for: `PS4` holds the mark that it
/// expects between two values.
const REPLAY: &str = r#"{ set +x; } 2>/dev/null
mark=${PS4#+BASHCOV>}
LC_ALL=C sed "s/"$'\037'"/${mark%%\$*}/g" "$1" >&"$BASH_XTRACEFD"
"#;
/// The file whose first line is the last record. Its hit shows that bashcov read them all.
const END: &str = "end";

pub struct Bashcov {
    program: Result<PathBuf, String>,
    bash: Result<PathBuf, String>,
    /// A folder that nothing else writes in.
    folder: PathBuf,
}

impl Bashcov {
    pub fn new(project: &Path, folder: PathBuf) -> Self {
        Self {
            program: find(project, "bashcov"),
            bash: find(project, "bash"),
            folder,
        }
    }

    fn command(&self) -> Result<Command, String> {
        std::fs::create_dir_all(&self.folder)
            .map_err(|why| format!("no temporary folder: {why}"))?;
        let mut command = runners::shell(self.program.as_ref()?, &self.folder);
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if VARIABLES.iter().any(|start| text.starts_with(start)) {
                command.env_remove(&name);
            }
        }
        // It reads no `.simplecov`, writes no page and filters no file.
        command.env("SIMPLECOV_NO_DEFAULTS", "1");
        Ok(command)
    }

    /// The version in the line `bashcov 4.0.3`.
    pub fn version(&self) -> Result<String, String> {
        let printed = printed(self.command()?.arg("--version"))?;
        let version = printed.trim().strip_prefix("bashcov ");
        version.map(String::from).ok_or(printed)
    }

    /// Why the Bash that would run the scripts cannot say which lines ran.
    pub fn too_old(&self) -> Option<String> {
        const ASK: &str = "echo \"${BASH_VERSINFO[0]} ${BASH_VERSINFO[1]}\"";
        let version = self.bash.clone().and_then(|bash| {
            let mut command = runners::shell(&bash, &self.folder);
            let printed = printed(command.args(["-c", ASK]))?;
            let mut numbers = printed.split_whitespace().map(str::parse);
            match (numbers.next(), numbers.next()) {
                (Some(Ok(major)), Some(Ok(minor))) => Ok((major, minor)),
                _ => Err(printed),
            }
        });
        match version {
            Ok(version) if version >= OLDEST => None,
            Ok((major, minor)) => Some(format!("Bash {major}.{minor}")),
            Err(why) => Some(why.trim().into()),
        }
    }

    /// How often each line of these files ran, as bashcov counts it.
    pub fn hits(&self, ran: &Ran) -> Result<BTreeMap<String, Hits>, String> {
        let failed = |why: std::io::Error| format!("no temporary folder: {why}");
        let mut command = self.command()?;
        let mut records = String::new();
        // bashcov leaves out what is no script, and marks lines of its own reading of one. So it
        // gets an empty script in place of each file, by a number.
        let mut stand_in = |name: &str, lines: &mut dyn Iterator<Item = usize>| {
            let place = self.folder.join(name).display().to_string();
            let mut last = 0;
            for line in lines {
                records.push_str(&format!(
                    "+BASHCOV>\u{1f}{line}\u{1f}{place}\u{1f}/\u{1f}\u{1f}\n"
                ));
                last = line;
            }
            std::fs::write(&place, format!("#!/bin/sh{}", "\n".repeat(last))).map_err(failed)
        };
        for (number, lines) in ran.values().enumerate() {
            stand_in(&number.to_string(), &mut lines.iter().copied())?;
        }
        stand_in(END, &mut std::iter::once(1))?;
        std::fs::write(self.folder.join("records"), records)
            .and_then(|()| std::fs::write(self.folder.join("replay.bash"), REPLAY))
            .map_err(failed)?;
        command
            .arg("--bash-path")
            .arg(self.bash.as_ref()?)
            .args(["--skip-uncovered", "--command-name", "dod", "--"])
            .args(["replay.bash", "records"]);
        let log = printed(&mut command)?;

        let file = self.folder.join("coverage/.resultset.json");
        let report = std::fs::read(&file).map_err(|why| format!("{log}{why}"))?;
        let report: Value = serde_json::from_slice(&report)
            .map_err(|why| format!("{log}the coverage file cannot be read: {why}"))?;
        let hits = |name: &str| {
            let place = self.folder.join(name).display().to_string();
            let lines = report["dod"]["coverage"][&place]["lines"].as_array()?;
            let lines = (1..).zip(lines);
            let hits = lines.filter_map(|(line, times)| Some((line, times.as_u64()?)));
            Some(hits.collect::<Hits>())
        };
        if !hits(END).is_some_and(|hits| hits.contains_key(&1)) {
            return Err(format!(
                "{log}the coverage file lacks the last line that ran"
            ));
        }
        let names = ran.keys().enumerate();
        Ok(names
            .filter_map(|(number, name)| Some((name.clone(), hits(&number.to_string())?)))
            .collect())
    }
}

fn printed(command: &mut Command) -> Result<String, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let out = command
        .output()
        .map_err(|why| format!("{program} did not start: {why}"))?;
    match out.status.success() {
        true => Ok(text(&out)),
        false => Err(text(&out)),
    }
}
