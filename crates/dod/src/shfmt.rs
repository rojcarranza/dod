//! The format rule on Shell files. Each script is named to shfmt, so that no `ignore` in an
//! `.editorconfig` takes one out.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use dod_core::{Language, Pin, ToolRun};

use crate::check::{Code, Outcome, Rule};
use crate::format::{self, Change, Formatted, Part, quoted};
use crate::pins;
use crate::relaid;
use crate::shell::Shell;
use crate::shell_settings::{ShellSettings, Tool};
use crate::shell_tree;
use crate::sides::put;
use crate::toolchain::text;
use crate::under_main::{Batch, Settles, make_way, named};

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
    let sides = shell.sides;
    let Some(mains_settings) = shell.tools.settled().settings_on_main() else {
        return Ok(BTreeSet::new());
    };
    let settled = shell.tools.settled();
    let laid_out = with_settings(&sides.above().join("laid-out"), &settled.change, "")?;
    let lay_out = |name: &str, text: &[u8]| {
        place(&laid_out, name, text).ok()?;
        let mut shfmt = shell.tools.command(Tool::Shfmt, &laid_out).ok()?;
        let out = shfmt.arg(named(name)).output().ok()?;
        out.status.success().then_some(out.stdout)
    };
    // In another dialect shfmt takes `((` for two subshells, so main's settings, which name the
    // dialect of its code, read both texts. With `simplify` shfmt would first write one arithmetic
    // for both, and `minify` brings that along.
    let as_written = "\n[*]\nsimplify = false\nminify = false\n";
    let read = with_settings(&sides.above().join("read"), mains_settings, as_written)?;
    let is_same_code = |old: &str, mains: &[u8], own: &[u8]| {
        let commands = |text| shell_tree::commands(&shell.tools, &read, old, text);
        // shfmt drops some and writes a space for others, and bash hands each to the command.
        let has_returns = mains.contains(&b'\r');
        !has_returns && commands(mains).is_ok_and(|mains| commands(own) == Ok(mains))
    };
    let on_main = shell
        .tools
        .settled()
        .files_on_main()
        .iter()
        .cloned()
        .collect();
    Ok(relaid::read(
        sides,
        &shell.files,
        &on_main,
        lay_out,
        is_same_code,
    ))
}

/// A new folder that holds nothing but these settings, each at its place, and more at the end of
/// each file, where it counts before what stands above it.
fn with_settings(root: &Path, settings: &ShellSettings, more: &str) -> Result<PathBuf, String> {
    std::fs::create_dir(root).map_err(|why| format!("no temporary folder: {why}"))?;
    for (name, file) in settings.of(Tool::Shfmt) {
        place(root, name, &[&file.text, more.as_bytes()].concat())?;
    }
    Ok(root.into())
}

fn place(root: &Path, name: &str, text: &[u8]) -> Result<(), String> {
    make_way(root, name).map_err(|why| format!("{name}: {why}"))?;
    put(root, name, text)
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
