//! The format rule on Rust files. Each file is named to rustfmt, so that one no `mod` line
//! includes is judged too, which `cargo fmt` would pass over.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Output;

use dod_core::{Language, Pin, ToolRun};

use crate::check::{Code, Outcome, Rule};
use crate::format::{self, Change, Formatted, Mains, Part, quoted};
use crate::pins;
use crate::settings::RUSTFMT;
use crate::sides::Tree;
use crate::toml_text::table;
use crate::toolchain::{Toolchain, text};

pub const RULE: Rule<Toolchain> = Rule {
    name: format::RULE,
    language: Language::Rust,
    tool: "rustfmt",
    pinned: &pins::RUST,
    version: |rust| {
        rust.tools
            .release(&rust.sides.change.tree.root, &["rustfmt"])
    },
    looser: |rust| rust.sides.change.settings.looser_formats(),
    judge,
};

/// What may keep rustfmt from its work.
const STOPS: &str = "rustfmt, or reading the edition it needs,";

fn judge(rust: &Code<Toolchain>, pin: Pin) -> Outcome {
    if let Err(why) = &rust.sides.main {
        return rust.no_main(pin, why);
    }
    let own = check(&rust.tools, &rust.sides.change.tree, &rust.files);
    let mains = rust
        .sides
        .under_main
        .as_ref()
        .filter(|under_main| under_main.format)
        .map(|under_main| Mains {
            tool: "rustfmt",
            stops: STOPS,
            formatted: check(&rust.tools, &under_main.tree, &rust.files),
        });
    format::judge(rust, pin, "rustfmt", own, mains, STOPS)
}

fn check(toolchain: &Toolchain, tree: &Tree, files: &[String]) -> Formatted {
    let root = &tree.root;
    let mut editions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in files {
        match edition(root, Path::new(file)) {
            // The leading "./" keeps a name that starts with "-" from reading as an option.
            Ok(edition) => editions
                .entry(edition)
                .or_default()
                .push(format!("./{file}")),
            Err(why) => return Formatted::unavailable(why),
        }
    }

    // A project's own settings may turn formatting off, and the command would then do nothing.
    let off = RUSTFMT.iter().any(|name| {
        std::fs::read_to_string(root.join(name))
            .is_ok_and(|text| text.contains("disable_all_formatting"))
    });
    let config = if off {
        " --config disable_all_formatting=false"
    } else {
        ""
    };
    let mut formatted = Formatted {
        run: ToolRun::Clean,
        would_change: Vec::new(),
        is_complete: true,
        commands: Vec::new(),
        changes: Vec::new(),
        log: String::new(),
    };
    for (edition, files) in editions {
        match run(toolchain, root, &edition, &files, &[]) {
            Ok(out) => match out.status.code() {
                Some(0) => {}
                Some(1) => {
                    let log = text(&out);
                    formatted.run = ToolRun::Findings;
                    formatted.is_complete &= !log.contains("error");
                    let (log, parts) = once(&log);
                    formatted.log.push_str(&log);
                    let listed = listed(toolchain, root, &edition, &files);
                    if !listed.is_empty() {
                        formatted.commands.push(format!(
                            "`rustfmt --edition {edition}{config} {}`",
                            quoted(&listed)
                        ));
                        formatted.changes.extend(listed.iter().map(|file| Change {
                            file: file.clone(),
                            parts: of_file(root, file, &parts),
                            command: format!(
                                "`rustfmt --edition {edition}{config} {}`",
                                quoted(std::slice::from_ref(file))
                            ),
                        }));
                        formatted.would_change.extend(listed);
                    }
                }
                _ => return Formatted::unavailable(text(&out)),
            },
            Err(why) => return Formatted::unavailable(format!("rustfmt did not start: {why}")),
        }
    }
    formatted
}

fn run(
    toolchain: &Toolchain,
    root: &Path,
    edition: &str,
    files: &[String],
    more: &[&str],
) -> std::io::Result<Output> {
    // The project's own rustfmt.toml may turn every file off, and a check that read nothing
    // would pass.
    toolchain
        .command(root, "rustfmt")
        .args(["--check", "--color", "never", "--edition", edition])
        .args(["--config", "disable_all_formatting=false"])
        .args(more)
        .args(files)
        .output()
}

/// The log with each difference once, and what would change in each file as rustfmt names it. It
/// follows a `mod` line to a file that it was given by name too, and then prints that one twice.
fn once(log: &str) -> (String, Vec<(String, Part)>) {
    let mut kept = String::new();
    let mut parts: Vec<(String, Part)> = Vec::new();
    let mut open: Option<(String, Part)> = None;
    let mut close = |open: &mut Option<(String, Part)>, kept: &mut String| {
        let Some((file, part)) = open.take() else {
            return;
        };
        if !parts.contains(&(file.clone(), part.clone())) {
            let lines = part.lines.join("\n");
            kept.push_str(&format!("Diff in {file}:{}:\n{lines}\n", part.start));
            parts.push((file, part));
        }
    };
    for line in log.lines() {
        if let Some((file, start)) = titled(line) {
            close(&mut open, &mut kept);
            let lines = Vec::new();
            open = Some((file.into(), Part { start, lines }));
        } else if let (Some((_, part)), true) = (&mut open, line.starts_with([' ', '+', '-'])) {
            part.lines.push(line.into());
        } else {
            close(&mut open, &mut kept);
            kept.push_str(&format!("{line}\n"));
        }
    }
    close(&mut open, &mut kept);
    (kept, parts)
}

/// The file and the line in `Diff in <file>:<line>:`.
fn titled(line: &str) -> Option<(&str, usize)> {
    let place = line.strip_prefix("Diff in ")?.strip_suffix(':')?;
    let (file, start) = place.rsplit_once(':')?;
    Some((file, start.parse().ok()?))
}

fn of_file(root: &Path, file: &str, parts: &[(String, Part)]) -> Vec<Part> {
    let path = root.join(file);
    let own = parts.iter().filter(|(named, _)| Path::new(named) == path);
    own.map(|(_, part)| part.clone()).collect()
}

/// The files rustfmt would change, each once and from the root. One it cannot read is in no list.
fn listed(toolchain: &Toolchain, root: &Path, edition: &str, files: &[String]) -> Vec<String> {
    let prefix = format!("{}/", root.display());
    run(toolchain, root, edition, files, &["--files-with-diff"])
        .map(|out| {
            let mut files: Vec<String> = Vec::new();
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let file = line.strip_prefix(&prefix).map(String::from);
                files.extend(file.filter(|file| !files.contains(file)));
            }
            files
        })
        .unwrap_or_default()
}

/// The edition of the package that holds the file. rustfmt alone assumes 2015, which refuses
/// newer syntax.
fn edition(root: &Path, file: &Path) -> Result<String, String> {
    let mut inherited = false;
    for folder in file.ancestors().skip(1) {
        let manifest = root.join(folder).join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        let shown = manifest.display();
        let table = std::fs::read_to_string(&manifest)
            .map_err(|why| why.to_string())
            .and_then(|text| table(&text))
            .map_err(|why| format!("{shown}: {why}"))?;
        let field = |outer: &str| table.get(outer)?.get("package")?.get("edition");
        let package = table.get("package").and_then(|p| p.get("edition"));
        if inherited {
            if let Some(edition) = field("workspace").and_then(|e| e.as_str()) {
                return Ok(edition.into());
            }
        } else if let Some(edition) = package.and_then(|e| e.as_str()) {
            return Ok(edition.into());
        } else if package.is_some() {
            // `edition.workspace = true`: the value stands in a manifest further up, or here.
            if let Some(edition) = field("workspace").and_then(|e| e.as_str()) {
                return Ok(edition.into());
            }
            inherited = true;
        } else if table.contains_key("package") {
            break;
        }
    }
    Ok("2015".into())
}
