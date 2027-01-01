//! The format rule on Python files: Black where the project's own files name it, and ruff where they
//! name no other formatter. Each file is named to the formatter, so that no `exclude` takes one out.

use std::collections::BTreeMap;
use std::process::Output;

use dod_core::{File, Pin, ToolRun};

use crate::check::{Code, Outcome, Rule};
use crate::format::{self, Change, Formatted, Mains, quoted};
use crate::pins::Formatter;
use crate::python::Python;
use crate::python_settings::Tool;
use crate::report::{Check, Fix};
use crate::toolchain::text;
use crate::under_main::{Batch, ran};
use crate::{black, languages, pins, ruff, unified_diff};

/// What a formatter's command starts with.
struct Command {
    tool: Tool,
    name: &'static str,
    /// Lays the files out that are named after it.
    lays_out: &'static str,
}

const RUFF: Command = Command {
    tool: Tool::Ruff,
    name: "ruff",
    lays_out: "ruff format",
};

const BLACK: Command = Command {
    tool: Tool::Black,
    name: "black",
    lays_out: "black",
};

pub fn check(tracked: &[File], code: Option<&Code<Python>>, stop: Option<&Fix>) -> Check {
    let formatter = code.map_or(Formatter::Ruff, |python| {
        pins::python_formatter(&python.sides.change.tree.root, tracked)
    });
    match (formatter, code) {
        (Formatter::Black, _) => black::RULE.check(tracked, code, stop),
        (Formatter::Other(name), Some(python)) if stop.is_none() => {
            not_run(python, name, &other(name))
        }
        (Formatter::Unread(why), Some(python)) if stop.is_none() => {
            not_run(python, RUFF.name, &unread(why))
        }
        _ => ruff::FORMAT.check(tracked, code, stop),
    }
}

/// dod's own pick would overrule the team's.
fn other(name: &str) -> Fix {
    Fix {
        saw: format!("the project names {name}, which dod does not run"),
        cause: "the layout is judged by the project's own formatter, and dod runs ruff and Black"
            .into(),
        write: format!(
            "lay the code out with `ruff format` or Black, pin that one, and name it in place of \
             {name} in the project's files"
        ),
    }
}

fn unread(why: String) -> Fix {
    Fix {
        saw: why,
        cause: "that file may name the formatter that judges the layout, and no other file does"
            .into(),
        write: "mend that file and commit it".into(),
    }
}

fn not_run(python: &Code<Python>, tool: &'static str, fix: &Fix) -> Check {
    let status = python.status(Pin::Absent, None);
    Check {
        status,
        files: python.files.clone(),
        ..Check::refused(
            format::RULE,
            Some(languages::name(python.language)),
            tool,
            fix,
        )
    }
}

pub const fn rule(
    tool: &'static str,
    pinned: &'static pins::Pinned,
    version: fn(&Code<Python>) -> Result<String, String>,
    looser: fn(&Code<Python>) -> Vec<crate::report::Listed>,
    judge: fn(&Code<Python>, Pin) -> Outcome,
) -> Rule<Python> {
    Rule {
        name: format::RULE,
        language: dod_core::Language::Python,
        tool,
        pinned,
        version,
        looser,
        judge,
    }
}

pub fn judge(python: &Code<Python>, pin: Pin, tool: Tool) -> Outcome {
    let main = match &python.sides.main {
        Ok(main) => &main.side.tree,
        Err(why) => return python.no_main(pin, why),
    };
    let command = if tool == Tool::Black { BLACK } else { RUFF };
    let own = layout(&python.tools, &command, &[python.own()], true);
    // ruff is dod's own pick where a project names nothing, so it may not unsay main's Black.
    let is_swapped = tool == Tool::Ruff
        && matches!(
            pins::python_formatter(&main.root, &main.files()),
            Formatter::Black
        );
    if is_swapped {
        let version = (black::RULE.version)(python);
        let unpinned = python.unpinned(&pins::BLACK, version, format::RULE, BLACK.name);
        if let Some(mut stop) = unpinned {
            if let Some(fix) = &mut stop.fix {
                fix.cause = "main names Black, which judges this change too, so its pin can go in \
                             the next one"
                    .into();
            }
            return stop;
        }
    }
    let (mains_command, mains) = match is_swapped {
        true => (BLACK, python.all_under_main(Tool::Black)),
        false => (
            if tool == Tool::Black { BLACK } else { RUFF },
            python.under_main(tool),
        ),
    };
    let run = |batches: &[Batch]| layout(&python.tools, &mains_command, batches, false);
    let mains = ran(mains, run, Formatted::unavailable).map(|formatted| Mains {
        tool: mains_command.name,
        stops: mains_command.name,
        formatted,
    });
    format::judge(python, pin, command.name, own, mains, command.name)
}

/// `is_own` is false under main's settings, where a mistake counts for nothing, or no change could
/// mend main's.
fn layout(python: &Python, command: &Command, batches: &[Batch], is_own: bool) -> Formatted {
    let mut formatted = Formatted {
        run: ToolRun::Clean,
        would_change: Vec::new(),
        is_complete: true,
        commands: Vec::new(),
        changes: Vec::new(),
        log: String::new(),
    };
    for batch in batches {
        let outs = match command.tool {
            Tool::Black => black::diffs(python, batch),
            _ => ruff::diffs(python, batch),
        };
        let outs = match outs {
            Ok(outs) => outs,
            Err(why) => return Formatted::unavailable(why),
        };
        for out in outs {
            if is_own && passes_over(command.tool, &out) {
                return Formatted::unavailable(text(&out));
            }
            if let Err(why) = add(&mut formatted, command, batch, &out) {
                return Formatted::unavailable(why);
            }
        }
    }
    if !formatted.would_change.is_empty() {
        let files = quoted(&formatted.would_change);
        let commands = format!("`{} {files}`", command.lays_out);
        formatted.commands.push(commands);
    }
    formatted
}

/// Whether Black goes on without a setting that it does not know. ruff stops there.
fn passes_over(tool: Tool, out: &Output) -> bool {
    let said = String::from_utf8_lossy(&out.stderr);
    tool == Tool::Black
        && said
            .lines()
            .any(|line| line.starts_with("Invalid config keys"))
}

/// `Err` when the formatter did not judge the files. A file that it cannot parse is one that it
/// did.
fn add(
    formatted: &mut Formatted,
    command: &Command,
    batch: &Batch,
    out: &Output,
) -> Result<(), String> {
    if out.status.success() {
        return Ok(());
    }
    let mut changes: BTreeMap<String, Vec<format::Part>> = BTreeMap::new();
    for (file, part) in unified_diff::parts(&String::from_utf8_lossy(&out.stdout)) {
        let file = batch.in_change(&file);
        changes.entry(file).or_default().push(part);
    }
    let errors = String::from_utf8_lossy(&out.stderr);
    let unread = match command.tool {
        Tool::Black => errors.contains("cannot parse") || errors.contains("Cannot parse"),
        // Of its settings it says so too, in a line that starts otherwise.
        _ => errors
            .lines()
            .any(|line| line.starts_with("error: Failed to parse ")),
    };
    // Both exit in the same way for a layout and for a setting that they do not know.
    if changes.is_empty() && !unread {
        return Err(text(out));
    }
    formatted.run = ToolRun::Findings;
    formatted.is_complete &= !unread;
    formatted.log.push_str(&text(out));
    for (file, parts) in changes {
        formatted.changes.push(Change {
            parts,
            command: format!(
                "`{} {}`",
                command.lays_out,
                quoted(std::slice::from_ref(&file))
            ),
            file: file.clone(),
        });
        formatted.would_change.push(file);
    }
    Ok(())
}
