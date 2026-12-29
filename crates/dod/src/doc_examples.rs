//! Compiles the examples in the documentation of every library, which `cargo check` leaves out. It
//! runs none of them: that is no work of the first stage, and one may need a server or a device.

use std::path::Path;
use std::process::Output;

use dod_core::{Finding, ToolRun};

use crate::cargo::{self, Package};
use crate::lint::Found;
use crate::sides::Tree;
use crate::toolchain::{Toolchain, text};

/// rustdoc hands each program that it built to this one, which does nothing. It stands for every
/// platform, since a project may name another than this computer's.
const RUNNER: &str = "target.\"cfg(all())\".runner=\"true\"";

pub struct Examples {
    pub run: ToolRun,
    /// How many do not compile. One may have several errors.
    pub failed: usize,
    pub errors: Vec<Found>,
    pub log: String,
}

pub fn compile(toolchain: &Toolchain, tree: &Tree) -> Examples {
    let mut ran = Examples {
        run: ToolRun::Clean,
        failed: 0,
        errors: Vec::new(),
        log: String::new(),
    };
    let (workspaces, _) = cargo::workspaces(toolchain, tree);
    for (number, (workspace, packages)) in workspaces.into_iter().enumerate() {
        // Cargo refuses the command where there is none.
        if !packages.iter().any(Package::may_have_examples) {
            continue;
        }
        let mut command = toolchain.cargo(&workspace, "cargo");
        // `--doc` also takes a library whose manifest says `doctest = false`.
        command.args(["test", "--doc", "--workspace", "--no-fail-fast"]);
        command.args(["--config", RUNNER]);
        cargo::place(&mut command, tree, number, &workspace);
        match command.output() {
            Ok(out) => read(&out, tree, &workspace, &mut ran),
            Err(why) => {
                ran.run = ToolRun::Unavailable;
                ran.log.push_str(&format!("cargo did not start: {why}\n"));
            }
        }
    }
    ran.errors
        .sort_by_cached_key(|found| (found.finding.file.clone(), found.at));
    ran
}

/// One example that failed, as rustdoc prints it.
struct Failed<'a> {
    /// The file and the line that its code starts after.
    file: &'a str,
    line: usize,
    said: String,
}

fn read(out: &Output, tree: &Tree, workspace: &Path, ran: &mut Examples) {
    if out.status.success() {
        return;
    }
    let shown = String::from_utf8_lossy(&out.stdout);
    let failed = failed(&shown);
    // Each library that failed has a line of cargo's and a count of rustdoc's. A build that broke
    // off has neither, and rustdoc gives no count where it could not read the documentation.
    let of_cargo = String::from_utf8_lossy(&out.stderr);
    let of_cargo = of_cargo.matches(", to rerun pass ").count();
    let counted: Vec<usize> = shown.lines().filter_map(count).collect();
    if counted.is_empty()
        || of_cargo != counted.len()
        || counted.iter().sum::<usize>() != failed.len()
    {
        ran.run = ToolRun::Unavailable;
        ran.log.push_str(&text(out));
        return;
    }
    // This one compiled. It has to panic, and the program in its place does not.
    let compiled = |failed: &&Failed| failed.said.ends_with("it's marked `should_panic`.");
    for failed in failed.iter().filter(|failed| !compiled(failed)) {
        for error in errors(failed, tree, workspace) {
            ran.log
                .push_str(&format!("{}\n{}\n", error.place(), error.shown));
            ran.errors.push(error);
        }
        ran.failed += 1;
        if ran.run == ToolRun::Clean {
            ran.run = ToolRun::Findings;
        }
    }
}

/// The number in `test result: FAILED. 4 passed; 1 failed; 0 ignored`.
fn count(line: &str) -> Option<usize> {
    let counts = line.strip_prefix("test result: FAILED. ")?.split("; ");
    counts
        .filter_map(|count| count.strip_suffix(" failed"))
        .find_map(|count| count.parse().ok())
}

/// Each stands under a line such as `---- src/lib.rs - one (line 3) stdout ----`. The name of the
/// item is left out where the library itself has the example.
fn failed(shown: &str) -> Vec<Failed<'_>> {
    let mut all: Vec<Failed> = Vec::new();
    let mut is_open = false;
    for line in shown.lines() {
        let head = line
            .strip_prefix("---- ")
            .and_then(|line| line.strip_suffix(") stdout ----"))
            .and_then(|line| line.rsplit_once(" (line "))
            .and_then(|(name, line)| Some((name.split_once(" -")?.0, line.parse().ok()?)));
        if let Some((file, line)) = head {
            let said = String::new();
            all.push(Failed { file, line, said });
            is_open = true;
        } else if line == "failures:" {
            is_open = false;
        } else if let Some(last) = all.last_mut().filter(|_| is_open) {
            last.said.push_str(line);
            last.said.push('\n');
        }
    }
    for failed in &mut all {
        failed.said.truncate(failed.said.trim_end().len());
    }
    all
}

/// What the compiler says of an example, error by error, or what rustdoc says of one that compiled
/// and should not have.
fn errors(failed: &Failed, tree: &Tree, workspace: &Path) -> Vec<Found> {
    let starts = failed.said.match_indices("error").filter_map(|(at, _)| {
        let is_start = at == 0 || failed.said[..at].ends_with('\n');
        let (code, words) = failed.said[at..].lines().next()?.split_once(": ")?;
        (is_start && !words.starts_with("aborting due to")).then_some((at, code, words))
    });
    let starts: Vec<(usize, &str, &str)> = starts.collect();
    let mut ends = starts.iter().skip(1).map(|(at, ..)| *at);
    let mut all = Vec::new();
    for (at, code, words) in &starts {
        let shown = &failed.said[*at..ends.next().unwrap_or(failed.said.len())];
        let shown = shown.split("\nerror: aborting due to").next();
        let code = code
            .strip_prefix("error[")
            .and_then(|code| code.strip_suffix(']'));
        let place = Place::of(failed, shown.unwrap_or_default(), tree, workspace);
        all.push(place.found(code, words));
    }
    if all.is_empty() {
        let last = failed.said.lines().next_back().unwrap_or_default();
        all.push(Place::of(failed, last, tree, workspace).found(None, last));
    }
    all
}

/// Where an error stands in the project, and the code that the compiler shows of it.
struct Place {
    file: String,
    line: usize,
    column: Option<usize>,
    shown: String,
}

impl Place {
    /// rustdoc 1.100 is a line or more off for most errors and for some examples, and further off
    /// below a page that `include_str!` takes in. So the line is the nearest one that has the code
    /// the compiler shows, or else the mark that rustdoc names. Where none has it, dod names none.
    fn of(failed: &Failed, shown: &str, tree: &Tree, workspace: &Path) -> Self {
        let name = |file: &str| tree.real_name(&workspace.join(file));
        let quoted = shown.lines().find_map(|line| {
            let place = line.trim_start().strip_prefix("--> ")?;
            let mut parts = place.rsplitn(3, ':');
            let column: usize = parts.next()?.parse().ok()?;
            let counted: usize = parts.next()?.parse().ok()?;
            let file = name(parts.next()?)?;
            let gutter = format!("{counted} | ");
            let mut lines = shown.lines().map(str::trim_start);
            let code = lines.find_map(|line| line.strip_prefix(&*gutter))?;
            Some((file, counted, column, code))
        });
        let (file, counted, column, code) = quoted.unwrap_or_else(|| {
            let file = name(failed.file).unwrap_or_else(|| failed.file.into());
            (
                file,
                failed.line,
                1,
                shown.split('`').nth(1).unwrap_or_default(),
            )
        });
        let text = std::fs::read(tree.root.join(&file)).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let known = code.trim();
        let lines = (1..).zip(text.lines()).filter(|_| !known.is_empty());
        let places = lines.filter_map(|(line, whole)| Some((line, whole.split_once(known)?.0)));
        let nearest = places.min_by_key(|(line, _)| counted.abs_diff(*line));
        let Some((line, before)) = nearest else {
            return Self {
                file,
                line: 0,
                column: None,
                shown: shown.into(),
            };
        };
        // The compiler counts from where the code starts, and a comment has something before it.
        let indent = code.chars().take_while(|c| c.is_whitespace()).count();
        let column = (before.chars().count() + column).saturating_sub(indent);
        Self {
            file,
            line,
            column: Some(column),
            shown: renumbered(shown, counted, (line, column)),
        }
    }

    fn found(self, code: Option<&str>, words: &str) -> Found {
        Found {
            finding: Finding {
                check: code.unwrap_or(words).into(),
                file: self.file,
                line: String::new(),
            },
            is_named: code.is_some(),
            at: self.line,
            column: self.column,
            words: words.into(),
            code: cargo::excerpt(&self.shown),
            shown: self.shown,
        }
    }
}

/// What the compiler shows, with the line that it calls `counted` as `line` and the others by it.
fn renumbered(shown: &str, counted: usize, (line, column): (usize, usize)) -> String {
    let moved = |number: usize| (number + line).saturating_sub(counted);
    let renumber = |text: &str| {
        let number = text.trim_start();
        if let Some(place) = number.strip_prefix("--> ")
            && let Some((file, _)) = place.split_once(&format!(":{counted}:"))
        {
            let arrow = &text[..text.len() - place.len()];
            return format!("{arrow}{file}:{line}:{column}");
        }
        let after = number.trim_start_matches(|c: char| c.is_ascii_digit());
        let is_gutter = [" |", " +", " -", " ~"]
            .iter()
            .any(|start| after.starts_with(start));
        match number[..number.len() - after.len()].parse() {
            Ok(number) if is_gutter => {
                let width = text.len() - after.len();
                format!("{:>width$}{after}", moved(number))
            }
            _ => text.into(),
        }
    };
    let lines: Vec<String> = shown.lines().map(renumber).collect();
    lines.join("\n")
}
