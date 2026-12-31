//! The format rule on Rust files. Each file is named to rustfmt, so that one no `mod` line
//! includes is judged too, which `cargo fmt` would pass over.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Output;

use dod_core::{Language, Pin, ToolRun};

use crate::check::{Code, Outcome, Rule};
use crate::format::{self, Change, Formatted, Part, quoted};
use crate::pins;
use crate::relaid;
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

fn judge(rust: &Code<Toolchain>, pin: Pin) -> Outcome {
    if let Err(why) = &rust.sides.main {
        return rust.no_main(pin, why);
    }
    let own = check(
        &rust.tools,
        &rust.sides.change.tree,
        &rust.files,
        &BTreeSet::new(),
    );
    let mains = rust
        .sides
        .under_main
        .as_ref()
        .filter(|under_main| under_main.format)
        .map(|under_main| check(&rust.tools, &under_main.tree, &rust.files, &rust.relaid));
    let stops = "rustfmt, or reading the edition it needs,";
    format::judge(rust, pin, "rustfmt", own, mains, stops)
}

/// The files that hold only main's code, laid out as the change's settings ask.
pub fn relaid(rust: &Code<Toolchain>) -> Result<BTreeSet<String>, String> {
    relaid::read(rust.sides, &rust.files, "rust-relaid", |tree, files| {
        for (edition, files) in by_edition(&tree.root, files).unwrap_or_default() {
            // One that rustfmt cannot read stays as main has it, so it is no layout of the
            // change's.
            let _ = rust
                .tools
                .command(&tree.root, "rustfmt")
                .args(["--quiet", "--edition", &edition])
                .args(["--config", "disable_all_formatting=false"])
                .args(files)
                .output();
        }
    })
}

/// The files that share an edition, as rustfmt takes them.
fn by_edition(root: &Path, files: &[String]) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut editions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in files {
        // The leading "./" keeps a name that starts with "-" from reading as an option.
        let named = format!("./{file}");
        let edition = edition(root, Path::new(file))?;
        editions.entry(edition).or_default().push(named);
    }
    Ok(editions)
}

/// `relaid` names the files that these settings do not judge. rustfmt follows a `mod` line to one
/// all the same.
fn check(
    toolchain: &Toolchain,
    tree: &Tree,
    files: &[String],
    relaid: &BTreeSet<String>,
) -> Formatted {
    let root = &tree.root;
    let judged: Vec<String> = files
        .iter()
        .filter(|file| !relaid.contains(*file))
        .cloned()
        .collect();
    let editions = match by_edition(root, &judged) {
        Ok(editions) => editions,
        Err(why) => return Formatted::unavailable(why),
    };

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
                    // The code that would change may hold the word too, and stands in the output.
                    let errors = String::from_utf8_lossy(&out.stderr);
                    let mut listed = listed(toolchain, root, &edition, &files);
                    formatted.is_complete &= !errors.contains("error") && !listed.is_empty();
                    listed.retain(|file| !relaid.contains(file));
                    formatted.run = ToolRun::Findings;
                    let of_relaid = |file: &str| {
                        let name = Path::new(file).strip_prefix(root).ok();
                        name.and_then(Path::to_str)
                            .is_some_and(|name| relaid.contains(name))
                    };
                    let (log, parts) = once(&text(&out), of_relaid);
                    formatted.log.push_str(&log);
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
fn once(log: &str, is_left_out: impl Fn(&str) -> bool) -> (String, Vec<(String, Part)>) {
    let mut kept = String::new();
    let mut parts: Vec<(String, Part)> = Vec::new();
    let mut open: Option<(String, Part)> = None;
    let mut close = |open: &mut Option<(String, Part)>, kept: &mut String| {
        let Some((file, part)) = open.take() else {
            return;
        };
        if !is_left_out(&file) && !parts.contains(&(file.clone(), part.clone())) {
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
