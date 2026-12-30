//! The format rule on Shell files. Each script is named to shfmt, so that no `ignore` in an
//! `.editorconfig` takes one out.

use std::collections::BTreeSet;

use dod_core::{Language, Pin, ToolRun};

use crate::check::{Code, Outcome, Rule};
use crate::format::{self, Change, Formatted, Part, quoted};
use crate::pins;
use crate::relaid;
use crate::shell::Shell;
use crate::shell_settings::Tool;
use crate::sides::Tree;
use crate::toolchain::text;
use crate::under_main::{Batch, Settles, named};

pub const RULE: Rule<Shell> = Rule {
    name: format::RULE,
    language: Language::Shell,
    tool: "shfmt",
    pinned: &pins::SHFMT,
    version,
    looser: |shell| shell.tools.settled().change.looser_formats(),
    judge,
};

pub fn version(shell: &Code<Shell>) -> Result<String, String> {
    let root = &shell.sides.change.tree.root;
    shell.tools.version(Tool::Shfmt, root)
}

fn judge(shell: &Code<Shell>, pin: Pin) -> Outcome {
    if let Err(why) = &shell.sides.main {
        return shell.no_main(pin, why);
    }
    let own = check(&shell.tools, &[shell.own()]);
    let mut mains = shell.under_main(Tool::Shfmt);
    for batch in &mut mains {
        batch.files.retain(|_, name| !shell.is_relaid(name));
    }
    mains.retain(|batch| !batch.files.is_empty());
    let mains = (!mains.is_empty()).then(|| check(&shell.tools, &mains));
    format::judge(shell, pin, "shfmt", own, mains, "shfmt")
}

/// The scripts that hold only main's code, laid out as the change's settings ask.
pub fn relaid(shell: &Code<Shell>) -> Result<BTreeSet<String>, String> {
    let on_main = shell
        .tools
        .settled()
        .files_on_main()
        .iter()
        .cloned()
        .collect();
    let format = |tree: &Tree, files: &[String]| {
        // One that is not laid out stays as main has it, so it is no layout of the change's. That
        // is so for a script that shfmt cannot read, too.
        let files = files.iter().filter(|name| shell.tools.keeps_dialect(name));
        let places: Vec<String> = files.map(|place| named(place)).collect();
        // Without a name shfmt would read what it is given to read.
        if let (Ok(mut shfmt), false) = (
            shell.tools.command(Tool::Shfmt, &tree.root),
            places.is_empty(),
        ) {
            let _ = shfmt.arg("-w").args(places).output();
        }
    };
    relaid::read(shell.sides, &shell.files, &on_main, "shell-relaid", format)
}

fn check(shell: &Shell, batches: &[Batch]) -> Formatted {
    let mut formatted = Formatted {
        run: ToolRun::Clean,
        would_change: Vec::new(),
        is_complete: true,
        commands: Vec::new(),
        changes: Vec::new(),
        log: String::new(),
    };
    for batch in batches {
        let run = |option: &str| {
            shell
                .command(Tool::Shfmt, batch.root)?
                .arg(option)
                .args(batch.files.keys().map(|place| named(place)))
                .output()
                .map_err(|why| format!("shfmt did not start: {why}"))
        };
        let out = match run("-l") {
            Ok(out) => out,
            Err(why) => return Formatted::unavailable(why),
        };
        // Older releases exit 0 with a file in the list, so the list says more than the code.
        let listed = String::from_utf8_lossy(&out.stdout);
        if out.status.success() && listed.is_empty() {
            continue;
        }
        let errors = String::from_utf8_lossy(&out.stderr);
        if listed.is_empty() && errors.is_empty() || !matches!(out.status.code(), Some(0 | 1)) {
            return Formatted::unavailable(text(&out));
        }
        formatted.run = ToolRun::Findings;
        formatted.is_complete &= errors.is_empty();
        let in_change = |line: &str| {
            let place = line.strip_prefix("./").unwrap_or(line);
            let name = batch.files.get(place);
            name.map_or(place, String::as_str).to_string()
        };
        // The names alone are in the list. This prints what would change, and the errors again.
        match run("-d") {
            Ok(out) => {
                let parts = parts(&String::from_utf8_lossy(&out.stdout));
                formatted.log.push_str(&text(&out));
                for place in listed.lines() {
                    let file = in_change(place);
                    let own = parts.iter().filter(|(named, _)| in_change(named) == file);
                    formatted.changes.push(Change {
                        parts: own.map(|(_, part)| part.clone()).collect(),
                        command: format!("`shfmt -w {}`", quoted(std::slice::from_ref(&file))),
                        file: file.clone(),
                    });
                    formatted.would_change.push(file);
                }
            }
            Err(why) => return Formatted::unavailable(why),
        }
    }
    if !formatted.would_change.is_empty() {
        let files = quoted(&formatted.would_change);
        formatted.commands.push(format!("`shfmt -w {files}`"));
    }
    formatted
}

/// What would change in each file, as `shfmt -d` prints it. Every line of a script stands behind
/// a space, a `+` or a `-`, so one that starts with `diff` is the title of the next file.
fn parts(diff: &str) -> Vec<(String, Part)> {
    let mut parts: Vec<(String, Part)> = Vec::new();
    let mut file = String::new();
    let mut lines = diff.lines();
    while let Some(line) = lines.next() {
        if line.starts_with("diff ") {
            let names = [lines.next(), lines.next()];
            let name = names[1].and_then(|name| name.strip_prefix("+++ "));
            file = name.unwrap_or_default().into();
        } else if let Some(at) = line.strip_prefix("@@ -") {
            let start = at.split([',', ' ']).next().and_then(|at| at.parse().ok());
            let part = Part {
                start: start.unwrap_or(1),
                lines: Vec::new(),
            };
            parts.push((file.clone(), part));
        } else if let Some((_, part)) = parts.last_mut() {
            part.lines.push(line.into());
        }
    }
    parts
}
