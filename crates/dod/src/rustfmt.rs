//! The format rule on Rust files. Each file is named to rustfmt, so that one no `mod` line
//! includes is judged too, which `cargo fmt` would pass over.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Output;

use dod_core::{File, Language, Pin, ToolRun, mains_format};

use crate::check::{Code, Outcome, Rule};
use crate::format::{self, Change, Formatted, Part, quoted};
use crate::included::Included;
use crate::languages;
use crate::pins;
use crate::relaid;
use crate::settings::RUSTFMT;
use crate::sides::Tree;
use crate::toml_text::table;
use crate::toolchain::{Toolchain, text};

/// The project's own rustfmt.toml may turn every file off, and a check that read nothing would pass.
const ALL: &str = "disable_all_formatting=false";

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
    let own = check(&rust.tools, &rust.sides.change.tree, &rust.files, |_| false);
    let mains = rust
        .sides
        .under_main
        .as_ref()
        .filter(|under_main| under_main.format)
        .map(|under_main| {
            let is_relaid = |file: &str| rust.is_relaid(file);
            check(&rust.tools, &under_main.tree, &rust.files, is_relaid)
        });
    let stops = "rustfmt, or reading the edition it needs,";
    format::judge(rust, pin, "rustfmt", own, mains, stops)
}

/// The files that hold only main's code, laid out as the change's settings ask. rustfmt follows a
/// `mod` line to a file of any name, so one that the code takes in counts too. Such a line says the
/// whole name.
pub fn relaid(rust: &Code<Toolchain>) -> Result<BTreeSet<String>, String> {
    let Ok(main) = &rust.sides.main else {
        return Ok(BTreeSet::new());
    };
    let code = |tree: &Tree, tracked: &[File]| -> Vec<String> {
        let included = Included::in_tree(tree, tracked);
        let is_code = |file: &&File| {
            Language::Rust.holds(file) || included.how(&file.path).is_some_and(|how| how.is_certain)
        };
        let code = tracked.iter().filter(is_code);
        code.map(|file| file.path.clone()).collect()
    };
    let files = code(&rust.sides.change.tree, rust.tracked);
    let main = &main.side.tree;
    let on_main = code(main, &languages::read(&main.root, &main.tracked));
    let on_main = on_main.into_iter().collect();
    relaid::read(
        rust.sides,
        &files,
        &on_main,
        "rust-relaid",
        |tree, files| {
            for (edition, files) in by_edition(&tree.root, files).unwrap_or_default() {
                // One that rustfmt cannot read stays as main has it, so it is no layout of the
                // change's.
                let _ = rust
                    .tools
                    .command(&tree.root, "rustfmt")
                    .args(["--quiet", "--edition", &edition])
                    .args(["--config", ALL])
                    .args(files)
                    .output();
            }
        },
    )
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

/// `is_relaid` says which files these settings do not judge. rustfmt gets those too, since it may
/// follow a `mod` line of one to a file that they do judge.
fn check(
    toolchain: &Toolchain,
    tree: &Tree,
    files: &[String],
    is_relaid: impl Fn(&str) -> bool,
) -> Formatted {
    let root = &tree.root;
    let editions = match by_edition(root, files) {
        Ok(editions) => editions,
        Err(why) => return Formatted::unavailable(why),
    };

    // A project's own settings may turn formatting off, and the command would then do nothing.
    let off = RUSTFMT.iter().any(|name| {
        std::fs::read_to_string(root.join(name))
            .is_ok_and(|text| text.contains("disable_all_formatting"))
    });
    let config = if off {
        format!(" --config {ALL}")
    } else {
        String::new()
    };
    let mut formatted = Formatted {
        run: ToolRun::Clean,
        would_change: Vec::new(),
        is_complete: true,
        commands: Vec::new(),
        changes: Vec::new(),
        log: String::new(),
    };
    let mut named = Vec::new();
    for (edition, files) in editions {
        match run(toolchain, root, &edition, &files, &[]) {
            Ok(out) => match out.status.code() {
                Some(0) => {}
                Some(1) => {
                    let (mut listed, is_whole) = listed(toolchain, root, &edition, &files);
                    formatted.run = ToolRun::Findings;
                    formatted.is_complete &= is_whole && read_all(&out) && !listed.is_empty();
                    named.extend(listed.iter().map(|file| is_relaid(file)));
                    listed.retain(|file| !is_relaid(file));
                    let prefix = prefix(root);
                    let is_kept = |path: &str| {
                        let file = path.strip_prefix(&prefix);
                        !file.is_some_and(&is_relaid)
                    };
                    let (log, parts) = once(&text(&out), is_kept);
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
    formatted.run = mains_format(formatted.run, formatted.is_complete, &named);
    formatted
}

/// Whether rustfmt read every file and every setting. Each other thing that it says is an error,
/// and not all of those hold that word.
fn read_all(out: &Output) -> bool {
    let said = String::from_utf8_lossy(&out.stderr).to_lowercase();
    let mut lines = said.lines().filter(|line| !line.trim().is_empty());
    lines.all(|line| line.starts_with("warning"))
}

fn run(
    toolchain: &Toolchain,
    root: &Path,
    edition: &str,
    files: &[String],
    more: &[&str],
) -> std::io::Result<Output> {
    toolchain
        .command(root, "rustfmt")
        .args(["--check", "--color", "never", "--edition", edition])
        .args(["--config", ALL])
        .args(more)
        .args(files)
        .output()
}

/// The log with each difference of the files to keep once, and what would change in each as rustfmt
/// names it. It follows a `mod` line to a file that it was given by name too, and then prints that
/// one twice.
fn once(log: &str, is_kept: impl Fn(&str) -> bool) -> (String, Vec<(String, Part)>) {
    let mut kept = String::new();
    let mut parts: Vec<(String, Part)> = Vec::new();
    let mut open: Option<(String, Part)> = None;
    let mut close = |open: &mut Option<(String, Part)>, kept: &mut String| {
        let Some((file, part)) = open.take() else {
            return;
        };
        if is_kept(&file) && !parts.contains(&(file.clone(), part.clone())) {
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

/// How each path that rustfmt prints starts.
fn prefix(root: &Path) -> String {
    format!("{}/", root.display())
}

/// The files rustfmt would change, each once and from the root, and whether every line that it
/// wrote names one, as no name with a line end in it does. One it cannot read is in no list.
fn listed(
    toolchain: &Toolchain,
    root: &Path,
    edition: &str,
    files: &[String],
) -> (Vec<String>, bool) {
    let prefix = prefix(root);
    let Ok(out) = run(toolchain, root, edition, files, &["--files-with-diff"]) else {
        return (Vec::new(), false);
    };
    let mut files: Vec<String> = Vec::new();
    let mut is_whole = true;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        // It names a file that differs in its line ends alone in a sentence.
        let path = line.strip_prefix("Incorrect newline style in ");
        match path.unwrap_or(line).strip_prefix(&prefix) {
            Some(file) if files.iter().any(|name| name == file) => {}
            Some(file) => files.push(file.into()),
            None => is_whole = false,
        }
    }
    (files, is_whole)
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
