//! The lint rule on Shell files: shellcheck on the change and on main, and on the change once more
//! under main's settings where they differ.

use std::collections::HashSet;

use dod_core::{Finding, Language, Pin};
use serde::Deserialize;

use crate::check::{Code, Outcome, Rule};
use crate::lint::{self, Beside, Found, Linted, Words, marked};
use crate::pins;
use crate::report::Listed;
use crate::shell::Shell;
use crate::shell_settings::Tool;
use crate::toolchain::text;
use crate::under_main::{Batch, Settles, named};

pub const RULE: Rule<Shell> = Rule {
    name: lint::RULE,
    language: Language::Shell,
    tool: "shellcheck",
    pinned: &pins::SHELLCHECK,
    version: |shell| {
        let root = &shell.sides.change.tree.root;
        shell.tools.version(Tool::Shellcheck, root)
    },
    looser: |shell| shell.tools.settled().change.looser_lints(),
    judge,
};

/// Findings that say shellcheck read no further: a script it cannot parse, or one for a shell it
/// does not know.
const STOPS: [u32; 6] = [1070, 1071, 1072, 1073, 1088, 1089];

#[derive(Deserialize)]
struct Printed {
    comments: Vec<Comment>,
}

#[derive(Deserialize)]
struct Comment {
    file: String,
    line: usize,
    column: usize,
    #[serde(rename = "endLine")]
    end_line: usize,
    #[serde(rename = "endColumn")]
    end_column: usize,
    level: String,
    code: u32,
    message: String,
}

fn judge(shell: &Code<Shell>, pin: Pin) -> Outcome {
    let main = match &shell.sides.main {
        Ok(main) => main,
        Err(why) => return shell.no_main(pin, why),
    };
    let shellcheck = |batches: &[Batch]| check(&shell.tools, batches);
    let mut on_main = shellcheck(&[shell.on_main(main)]);
    lint::rename(&mut on_main.found, &main.renames);
    let mains = shell.under_main(Tool::Shellcheck);

    let words = Words {
        tool: "shellcheck",
        passed: format!("Shell files read by shellcheck: {}", shell.files.len()),
        unread: "a script is missing, does not parse, or is for a shell that shellcheck does not \
                 know, which needs an ending of its own such as `.zsh`",
        main_unread: Listed {
            saw: "shellcheck cannot read every script of main, so a finding main has there reads \
                  as new"
                .into(),
            write: "mend that script on main in a change of its own, if such a finding refuses \
                    this one"
                .into(),
        },
    };
    let beside = Beside {
        files: shell.files.clone(),
        own: shellcheck(&[shell.own()]),
        mains: (!mains.is_empty()).then(|| shellcheck(&mains)),
        main: on_main,
    };
    lint::judge(shell, pin, beside, words)
}

fn check(shell: &Shell, batches: &[Batch]) -> Linted {
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    for batch in batches.iter().filter(|batch| !batch.files.is_empty()) {
        if let Err(why) = read(shell, batch, &mut linted) {
            linted.is_complete = false;
            linted.log.push_str(&why);
        }
    }
    linted
        .found
        .sort_by_cached_key(|found| (found.finding.file.clone(), found.at, found.shown.clone()));
    linted
}

fn read(shell: &Shell, batch: &Batch, linted: &mut Linted) -> Result<(), String> {
    let mut command = shell.command(Tool::Shellcheck, batch.root)?;
    if !batch.sources.is_empty() {
        let sources: Vec<&str> = batch.sources.iter().map(String::as_str).collect();
        command.args(["--source-path", &sources.join(":")]);
    }
    // It follows a script into another only when both are named.
    let out = command
        .arg("--format=json1")
        .args(batch.beside.iter().map(|place| named(place)))
        .output()
        .map_err(|why| format!("shellcheck did not start: {why}"))?;
    let printed: Printed = serde_json::from_slice(&out.stdout).map_err(|_| text(&out))?;
    if !matches!(out.status.code(), Some(0 | 1)) {
        linted.is_complete = false;
        linted.log.push_str(&String::from_utf8_lossy(&out.stderr));
    }

    // Older releases print a finding twice when two scripts read one file.
    let mut seen = HashSet::new();
    for comment in printed.comments {
        let place = comment.file.strip_prefix("./").unwrap_or(&comment.file);
        let from_root = batch.root.join(place);
        // A fault in a settings file stands under its whole path.
        let place = from_root
            .strip_prefix(batch.root)
            .map_or(place.into(), |name| name.to_string_lossy());
        let name = match batch.files.get(&*place) {
            Some(name) => name.clone(),
            // It is judged at another place.
            None if batch.beside.iter().any(|beside| *beside == place) => continue,
            None => place.to_string(),
        };
        let end = (comment.end_line, comment.end_column);
        let at = (comment.line, comment.column);
        if !seen.insert((comment.code, name.clone(), at, end)) {
            continue;
        }
        let whole = line(&from_root, comment.line);
        let line = whole.trim().to_string();
        let check = format!("SC{}", comment.code);
        let shown = format!(
            "{name}:{}:{}: {check} ({}): {}\n    {line}\n",
            comment.line, comment.column, comment.level, comment.message
        );
        if STOPS.contains(&comment.code) {
            linted.is_complete = false;
            linted.log.push_str(&shown);
        }
        linted.found.push(Found {
            finding: Finding {
                check,
                file: name,
                line,
            },
            is_named: true,
            at: comment.line,
            column: Some(comment.column),
            words: comment.message,
            code: marked(&whole, comment.line, comment.column),
            shown,
        });
    }
    Ok(())
}

/// The text of one line, counted from 1.
fn line(file: &std::path::Path, number: usize) -> String {
    let text = std::fs::read(file).unwrap_or_default();
    let mut lines = text.split(|byte| *byte == b'\n');
    let line = lines.nth(number.saturating_sub(1)).unwrap_or_default();
    String::from_utf8_lossy(line).into_owned()
}
