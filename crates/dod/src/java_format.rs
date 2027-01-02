//! The format rule on Java files: the formatter that the project's Spotless setup names, run by the
//! project's own build, and google-java-format where the project names none. dod's own pick never
//! overrules the team's.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use dod_core::{File, Language, Pin, ToolRun};

use crate::check::{Code, Outcome, Rule};
use crate::format::{self, Change, Formatted, Part, quoted};
use crate::java::Java;
use crate::java_build::Build;
use crate::languages;
use crate::report::{Check, Fix, Listed};
use crate::spotless_setup::{self, Formatter};
use crate::under_main::{Batch, Settles};
use crate::{google_java_format, spotless, unified_diff};

pub const SPOTLESS: &str = "spotless";

pub fn check(tracked: &[File], code: Option<&Code<Java>>, stop: Option<&Fix>) -> Check {
    let Some(java) = code.filter(|_| stop.is_none()) else {
        return google_java_format::RULE.check(tracked, code, stop);
    };
    let settings = &java.tools.settled().change;
    // A project with no build of either kind may name a formatter in neither.
    let build = Build::of(java);
    let named = build
        .as_ref()
        .map(|build| (spotless_setup::formatter(settings, *build), *build));
    match named {
        Ok((Formatter::Google, _)) => google_java_format::RULE.check(tracked, code, stop),
        Ok((Formatter::Spotless(_), Build::Maven)) => spotless::MAVEN.check(tracked, code, stop),
        Ok((Formatter::Spotless(_), Build::Gradle)) => spotless::GRADLE.check(tracked, code, stop),
        Ok((Formatter::Other(name), _)) => not_run(java, "google-java-format", &other(&name)),
        Ok((Formatter::Unread(why), _)) => not_run(java, SPOTLESS, &why),
        Err(fix) if spotless_setup::is_there(settings) => not_run(java, SPOTLESS, fix),
        Err(_) => google_java_format::RULE.check(tracked, code, stop),
    }
}

fn other(name: &str) -> Fix {
    Fix {
        saw: format!("the build sets up {name}, which dod does not run"),
        cause: "the layout is judged by the project's own formatter, and dod runs the one of a \
                Spotless setup or google-java-format"
            .into(),
        write: format!(
            "set that formatter up in Spotless, with the version of each, in place of {name}"
        ),
    }
}

fn not_run(java: &Code<Java>, tool: &'static str, fix: &Fix) -> Check {
    Check {
        status: java.status(Pin::Absent, None),
        files: java.files.clone(),
        ..Check::refused(
            format::RULE,
            Some(languages::name(java.language)),
            tool,
            fix,
        )
    }
}

pub const fn rule(
    tool: &'static str,
    pinned: &'static crate::pins::Pinned,
    version: fn(&Code<Java>) -> Result<String, String>,
    looser: fn(&Code<Java>) -> Vec<Listed>,
    judge: fn(&Code<Java>, Pin) -> Outcome,
) -> Rule<Java> {
    Rule {
        name: format::RULE,
        language: Language::Java,
        tool,
        pinned,
        version,
        looser,
        judge,
    }
}

/// What a formatter made of a copy, beside the files that it was given. `read` are the places that it
/// read, and `log` is not empty where it could not read one of them.
pub fn formatted(
    batch: &Batch,
    laid_out: &Path,
    read: &BTreeSet<String>,
    lays_out: impl Fn(&[String]) -> String,
    log: String,
) -> Result<Formatted, String> {
    let mut changes = Vec::new();
    for (place, name) in batch
        .files
        .iter()
        .filter(|(place, _)| read.contains(*place))
    {
        let parts = difference(&batch.root.join(place), &laid_out.join(place))?;
        if !parts.is_empty() {
            changes.push(Change {
                file: name.clone(),
                parts,
                command: lays_out(std::slice::from_ref(name)),
            });
        }
    }
    let would_change: Vec<String> = changes.iter().map(|change| change.file.clone()).collect();
    let is_complete = log.is_empty();
    Ok(Formatted {
        run: match would_change.is_empty() && is_complete {
            true => ToolRun::Clean,
            false => ToolRun::Findings,
        },
        commands: match would_change.is_empty() {
            true => Vec::new(),
            false => vec![lays_out(&would_change)],
        },
        would_change,
        is_complete,
        changes,
        log,
    })
}

/// What differs between two files, as Git shows it. Each carriage return and each byte counts.
fn difference(now: &Path, laid_out: &Path) -> Result<Vec<Part>, String> {
    let read = |path: &Path| {
        std::fs::read(path).map_err(|why| format!("{} cannot be read: {why}", path.display()))
    };
    if read(now)? == read(laid_out)? {
        return Ok(Vec::new());
    }
    let out = Command::new("git")
        .args([
            "diff",
            "--no-index",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--text",
        ])
        .args([now, laid_out])
        .output()
        .map_err(|why| format!("git did not start: {why}"))?;
    let parts = unified_diff::parts(&String::from_utf8_lossy(&out.stdout));
    let parts: Vec<Part> = parts.into_iter().map(|(_, part)| part).collect();
    match parts.is_empty() {
        true => Err(format!("git shows no difference in {}", now.display())),
        false => Ok(parts),
    }
}

/// A command with the files that it lays out.
pub fn on_files(command: &str, files: &[String]) -> String {
    format!("`{command} {}`", quoted(files))
}
