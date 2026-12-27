//! The result files that `dod join` reads: the JSON that `dod check` wrote on each system.

use std::fs;
use std::path::{Path, PathBuf};

use dod_core::SystemRun;

use crate::report::Report;
use crate::standard;

/// One file, and what it holds or why that is not known.
pub struct ResultFile {
    pub name: String,
    pub report: Result<Report, String>,
}

/// Every file that is named, and each `.json` in the folders that are, at any depth. One that is
/// not there gave no result, as a job that was skipped gives none.
pub fn read(paths: &[PathBuf]) -> Vec<ResultFile> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            walk(path, &mut files);
        } else if path.exists() {
            files.push(open(path));
        }
    }
    files
}

/// Follows no link, so that no loop of them keeps it from an end.
fn walk(folder: &Path, files: &mut Vec<ResultFile>) {
    let unread = |why: std::io::Error| ResultFile {
        name: folder.display().to_string(),
        report: Err(why.to_string()),
    };
    let entries = fs::read_dir(folder).and_then(Iterator::collect::<Result<Vec<_>, _>>);
    let mut entries = match entries {
        Ok(entries) => entries,
        Err(why) => return files.push(unread(why)),
    };
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&path, files),
            Ok(kind) if kind.is_file() && path.extension().is_some_and(|is| is == "json") => {
                files.push(open(&path));
            }
            Ok(_) => {}
            Err(why) => files.push(unread(why)),
        }
    }
}

fn open(path: &Path) -> ResultFile {
    let text = fs::read(path).map_err(|why| why.to_string());
    let report = text.and_then(|text| {
        // The reason could quote what the file holds, so only its place is told.
        serde_json::from_slice(&text).map_err(|why| {
            let (line, column) = (why.line(), why.column());
            format!("it is no result of this dod's check, by line {line}, column {column}")
        })
    });
    ResultFile {
        name: path.display().to_string(),
        report,
    }
}

impl Report {
    /// The operating system, as the rule file names it.
    pub fn os(&self) -> &str {
        self.system.split('-').next().unwrap_or_default()
    }

    /// What it says that it judged.
    pub fn run(&self) -> SystemRun<'_> {
        SystemRun {
            system: self.os(),
            commit: self.commit.as_deref(),
            main: self.main.as_deref(),
            is_whole: self.lacks().is_none(),
        }
    }

    /// Why it is no whole run of this dod on a commit.
    pub fn lacks(&self) -> Option<String> {
        let own = env!("CARGO_PKG_VERSION");
        if self.dod != own {
            return Some(format!("dod {} wrote it, and this is dod {own}", self.dod));
        }
        match self.stages.as_str() {
            "all" => {}
            "static" => return Some("it is of `dod check --static`, which is no gate".into()),
            _ => return Some("it is of `dod join`, and not of one system".into()),
        }
        if self.uncommitted {
            return Some("files differed from the commit while it ran".into());
        }
        let is_missing =
            |rule: &standard::Rule| !self.checks.iter().any(|check| check.rule == rule.name);
        let missing = standard::checked().into_iter().find(is_missing)?;
        Some(format!("it holds no check of {}", missing.name))
    }
}
