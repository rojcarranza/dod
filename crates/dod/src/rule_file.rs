//! The rule file, `AGENTS.md`: whether a marker around the standard's block is broken, which
//! stops the run, and what is only listed.

use std::path::Path;

use dod_core::{Age, BLOCK_END, BLOCK_START, Block, Mark, block_state, mark, rule_file_status};
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

use crate::files::{real, text, unmarked};
use crate::issues::Issue;
use crate::report::{Check, Fix, Listed, timed};
use crate::{languages, standard};

pub const FILE: &str = "AGENTS.md";
const CAP: usize = 8192;

/// The files coding agents read rules from, in whichever folder they stand.
const RULE_FILES: [&str; 9] = [
    "AGENTS.md",
    "AGENTS.override.md",
    "CLAUDE.md",
    "CLAUDE.local.md",
    "GEMINI.md",
    "copilot-instructions.md",
    ".clinerules",
    ".cursorrules",
    ".windsurfrules",
];
const RULE_FOLDERS: [&str; 6] = [
    ".claude/rules/",
    ".cline/rules/",
    ".clinerules/",
    ".cursor/rules/",
    ".github/instructions/",
    ".windsurf/rules/",
];
/// What Cline keeps in the folder of its rules and does not read as one.
const NO_RULES: [&str; 3] = [
    ".clinerules/hooks/",
    ".clinerules/skills/",
    ".clinerules/workflows/",
];

/// Endings that make a word a file's name, beside those of code.
const DOCUMENTS: [&str; 14] = [
    "cfg", "conf", "css", "csv", "html", "ini", "json", "jsonc", "lock", "md", "toml", "txt",
    "yaml", "yml",
];

/// Each command the rule file names, and what the command has to hold.
const COMMANDS: [(&str, &str, &str); 3] = [
    ("Setup", "setup command", ""),
    ("Gate", "gate", "dod check"),
    ("Single file", "check for a single file", ""),
];

pub const RULE: &str = "rule file";

/// Why a broken marker stops the run.
pub fn stop() -> Fix {
    Fix {
        saw: "the run stopped at the rule file".into(),
        cause: "a marker around the standard's block is broken".into(),
        write: "mend the rule file first, then run dod check again".into(),
    }
}

/// The check, and whether a broken marker stops the run. A dod that may not be the newest one
/// asks for no change to the block, or two computers could each ask for their own block forever.
pub fn check(root: &Path, tracked: &[String], age: Age) -> (Check, bool) {
    let ((text, others), ran) = timed(|| (text(root, tracked, FILE), others(root, tracked)));
    let lines: Vec<&str> = match &text {
        Ok(Some(text)) => unmarked(text).lines().collect(),
        Ok(None) | Err(_) => Vec::new(),
    };
    let block = text.is_ok().then(|| block_state(&lines));
    let mut files = others.clone();
    if tracked.iter().any(|path| path == FILE) {
        files.insert(0, FILE.into());
    }

    let mut listed = Vec::new();
    let mut issue = None;
    let (detail, fix) = match (&text, block) {
        (Err(why), _) => {
            let fix = Fix {
                saw: format!("{FILE} cannot be read: {why}"),
                cause: "a marker around the standard's block may be broken, and dod cannot tell"
                    .into(),
                write: format!("commit {FILE} as a UTF-8 text file inside the project"),
            };
            issue = Some(Issue::of(&fix).at(FILE));
            (fix.saw.clone(), Some(fix))
        }
        (_, Some(Block::Broken)) => {
            let fix = broken(&lines);
            let mut marks = lines.iter().map(|line| mark(line));
            // A line that is almost a marker is the one to look at first.
            let at = (marks.clone().position(|mark| mark == Some(Mark::Broken)))
                .or_else(|| marks.position(|mark| mark.is_some()));
            issue = Some(Issue {
                line: at.map(|at| at + 1),
                ..Issue::of(&fix)
                    .at(FILE)
                    .says("a marker around the standard's block is broken")
            });
            (
                format!("a marker around the standard's block in {FILE} is broken"),
                Some(fix),
            )
        }
        (Ok(text), _) => {
            let at = lines.iter().position(|line| mark(line).is_some());
            let block = match (text, at) {
                (None, _) => Some(no_block(format!("no {FILE} is tracked"))),
                (_, None) => Some(no_block(format!(
                    "{FILE} does not hold the standard's block"
                ))),
                (_, Some(start)) => changed(&lines, start),
            };
            listed.extend(block.filter(|_| age == Age::Newest));
            listed.extend(others.iter().map(|path| Listed {
                saw: format!("{path} is a second rule file"),
                write: format!(
                    "move its rules to {FILE}, and remove it or leave one line in it that \
                     imports {FILE}, such as `@{FILE}`"
                ),
            }));
            listed.extend(faults(text.as_deref().unwrap_or_default(), tracked));
            let detail = match (text, at) {
                (None, _) => format!("no {FILE} is tracked, so no marker is broken"),
                (_, None) => format!("{FILE} holds no marker, so none is broken"),
                _ => format!("both markers of the standard's block stand in order in {FILE}"),
            };
            (detail, None)
        }
    };
    let check = Check {
        status: rule_file_status(block),
        detail,
        files,
        ran: Some(ran),
        fix,
        issues: issue.into_iter().collect(),
        listed,
        ..Check::new(RULE, None, "dod")
    };
    (check, block == Some(Block::Broken))
}

/// The tracked rule files beside `AGENTS.md` that do not only lead to it.
fn others(root: &Path, tracked: &[String]) -> Vec<String> {
    let own = tracked
        .iter()
        .any(|path| path == FILE)
        .then(|| real(root, Path::new(FILE)))
        .flatten();
    let leads_to_own = |path: &str| {
        let path = Path::new(path);
        let text = std::fs::read_to_string(root.join(path)).unwrap_or_default();
        // Only a file that is one line and nothing else names a path that is there.
        let import = unmarked(&text)
            .trim()
            .strip_prefix('@')
            .and_then(|to| real(root, &path.with_file_name("").join(to)));
        own.is_some() && (real(root, path) == own || import == own)
    };
    tracked
        .iter()
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            let in_folder = |folder: &&str| format!("/{path}").contains(&format!("/{folder}"));
            let has_rules = RULE_FOLDERS.iter().any(in_folder);
            RULE_FILES.contains(&name) || has_rules && !NO_RULES.iter().any(in_folder)
        })
        .filter(|path| *path != FILE && !leads_to_own(path))
        .cloned()
        .collect()
}

fn broken(lines: &[&str]) -> Fix {
    let marks: Vec<String> = lines
        .iter()
        .enumerate()
        .filter_map(|(at, line)| {
            let what = match mark(line)? {
                Mark::Start => "is a start marker",
                Mark::End => "is an end marker",
                Mark::Broken => "names a marker and is none",
            };
            Some(format!("line {} {what}", at + 1))
        })
        .collect();
    Fix {
        saw: format!("in {FILE}, {}", marks.join(", ")),
        cause: "dod cannot tell the standard's text from the project's, so it ran no other check"
            .into(),
        write: format!(
            "keep one line `{BLOCK_START}` and, after it, one line `{BLOCK_END}`, with nothing \
             else on either, and name `dod:standard` nowhere else in the file"
        ),
    }
}

fn no_block(saw: String) -> Listed {
    Listed {
        saw,
        write: format!(
            "add this to {FILE}, as `dod block` prints it:\n{}",
            standard::BLOCK.trim_end()
        ),
    }
}

/// The block as it stands beside the right text, from the first line that differs to the last.
fn changed(lines: &[&str], start: usize) -> Option<Listed> {
    let end = start + lines[start..].iter().position(|line| *line == BLOCK_END)?;
    let found = &lines[start..=end];
    let right: Vec<&str> = standard::BLOCK.lines().collect();
    if found == right {
        return None;
    }
    let same = found.iter().zip(&right).take_while(|(a, b)| a == b).count();
    let rest = found[same..].iter().rev().zip(right[same..].iter().rev());
    let after = rest.take_while(|(a, b)| a == b).count();
    let quoted = |lines: &[&str]| match lines {
        [] => "  nothing".into(),
        lines => format!("  {}", lines.join("\n  ")),
    };
    Some(Listed {
        saw: format!(
            "the standard's block was changed at line {} of {FILE}. It says:\n{}\n\
             The standard says:\n{}",
            start + same + 1,
            quoted(&found[same..found.len() - after]),
            quoted(&right[same..right.len() - after]),
        ),
        write: format!(
            "put what `dod block` prints in place of lines {} to {} of {FILE}",
            start + 1,
            end + 1
        ),
    })
}

/// What is listed of the text itself: its size, the paths and lines it names, and the commands
/// it does not.
fn faults(text: &str, tracked: &[String]) -> Vec<Listed> {
    let mut listed = Vec::new();
    if text.len() > CAP {
        listed.push(Listed {
            saw: format!("{FILE} has {} bytes, over the cap of {CAP}", text.len()),
            write:
                "move what an agent does not need in every session to a document, and link to it"
                    .into(),
        });
    }
    let text = unmarked(text);

    // The block is dod's own text. Blank lines in its place keep the line numbers.
    let mut inside = false;
    let own: Vec<&str> = text
        .lines()
        .map(|line| {
            let marked = mark(line);
            inside = marked == Some(Mark::Start) || inside && marked.is_none();
            if inside || marked.is_some() { "" } else { line }
        })
        .collect();
    let mut gone = paths(&own.join("\n"), tracked);
    let mut numbers = Vec::new();
    for (at, line) in own.iter().enumerate() {
        let words = line.split(|c: char| c.is_whitespace() || "`()[]<>\"',|*".contains(c));
        for (word, path) in words.filter_map(|word| Some((word, file_of_line(word)?))) {
            // The number shows that it is a path, so it counts in plain text too.
            if let Some(path) = path_in(path, tracked) {
                add_gone(&mut gone, at + 1, path, tracked);
            }
            numbers.push(Listed {
                saw: format!("line {} of {FILE} names a line of a file, `{word}`", at + 1),
                write: "name the file and the function or heading, since line numbers move".into(),
            });
        }
    }
    gone.sort_by_key(|(at, _)| *at);
    listed.extend(gone.into_iter().map(|(at, path)| Listed {
        saw: format!("line {at} of {FILE} names `{path}`, which Git does not track"),
        write: "name the path as it is now, or take it out".into(),
    }));
    listed.extend(numbers);

    let shown = without_comments(text);
    for (label, what, holds) in COMMANDS {
        if !shown.lines().any(|line| names_command(line, label, holds)) {
            let command = if holds.is_empty() { "<command>" } else { holds };
            listed.push(Listed {
                saw: format!("{FILE} names no {what}"),
                write: format!("add a line to {FILE}: - {label}: `{command}`"),
            });
        }
    }
    listed
}

/// Each path in a code span or a link that Git does not track, once, with its line.
fn paths(text: &str, tracked: &[String]) -> Vec<(usize, String)> {
    let mut gone: Vec<(usize, String)> = Vec::new();
    for (event, range) in Parser::new_ext(text, Options::ENABLE_TABLES).into_offset_iter() {
        let named: Vec<String> = match event {
            Event::Code(code) => code
                .split_whitespace()
                .filter_map(|word| path_in(word, tracked))
                .map(String::from)
                .collect(),
            Event::Start(
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                }
                | Tag::Image {
                    link_type,
                    dest_url,
                    ..
                },
            ) => {
                let path = dest_url.split(['#', '?']).next().unwrap_or_default();
                let path = path.trim_start_matches("./");
                let elsewhere = path.contains(':') || path.starts_with('/');
                // The project's root, or a heading of the file itself.
                let whole = path.is_empty() || path == ".";
                if whole || elsewhere || link_type == LinkType::Email {
                    continue;
                }
                vec![path.into()]
            }
            _ => continue,
        };
        let line = text[..range.start].matches('\n').count() + 1;
        for path in named {
            add_gone(&mut gone, line, &path, tracked);
        }
    }
    gone
}

fn add_gone(gone: &mut Vec<(usize, String)>, line: usize, path: &str, tracked: &[String]) {
    if !is_tracked(path, tracked) && gone.iter().all(|(_, known)| known != path) {
        gone.push((line, path.into()));
    }
}

/// The text without its HTML comments. What only looks like one, as in fenced code, stays.
fn without_comments(text: &str) -> String {
    let mut shown = String::new();
    let mut from = 0;
    for (event, range) in Parser::new_ext(text, Options::ENABLE_TABLES).into_offset_iter() {
        // A block comes with one event for each line, and a comment may go on over several.
        if !matches!(event, Event::Start(Tag::HtmlBlock) | Event::InlineHtml(_)) {
            continue;
        }
        let mut at = range.start;
        while let Some(start) = text[at..range.end].find("<!--").map(|found| at + found) {
            // `<!-->` is a whole comment, so its end may share the dashes of its start.
            let end = text[start + 2..range.end].find("-->");
            shown.push_str(&text[from..start]);
            at = end.map_or(range.end, |end| start + 2 + end + "-->".len());
            from = at;
        }
    }
    shown + &text[from..]
}

/// The path a word of a command names. A word such as `origin/main` may be no path, so one with
/// no file ending counts only when it starts in a folder that is there.
fn path_in<'a>(word: &'a str, tracked: &[String]) -> Option<&'a str> {
    let word = word.trim_matches(|c| "'\",;:()".contains(c));
    let word = word.strip_prefix("./").unwrap_or(word);
    let plain = |c: char| c.is_alphanumeric() || "/._-+@".contains(c);
    let in_folder = || {
        word.split_once('/').is_some_and(|(top, _)| {
            let top = format!("{top}/");
            tracked.iter().any(|path| path.starts_with(&top))
        })
    };
    let path = word.chars().all(plain) && !word.starts_with(['/', '-', '@']);
    (path && (is_file_name(word) || in_folder())).then_some(word)
}

fn is_file_name(word: &str) -> bool {
    let extension = Path::new(word).extension().and_then(|e| e.to_str());
    extension.is_some_and(|e| DOCUMENTS.contains(&e) || languages::of_extension(e).is_some())
}

/// Whether a tracked file or folder has this path, or ends or begins with it, as in `main.rs`
/// for `src/main.rs`.
fn is_tracked(path: &str, tracked: &[String]) -> bool {
    let whole = format!("/{}/", path.trim_end_matches('/'));
    tracked
        .iter()
        .any(|path| format!("/{path}/").contains(&whole))
}

/// The file of a word that names one of its lines, such as `src/main.rs:42` or `src/main.rs#L42`.
fn file_of_line(word: &str) -> Option<&str> {
    let before = |mark: &str| {
        let (path, line) = word.split_once(mark)?;
        let is_line = is_file_name(path) && line.starts_with(|c: char| c.is_ascii_digit());
        is_line.then_some(path)
    };
    let is_address = word.contains("://");
    before(":").or_else(|| before("#L")).filter(|_| !is_address)
}

/// Whether a line of a list or a table is `<label>` and then a command in backquotes.
fn names_command(line: &str, label: &str, holds: &str) -> bool {
    let line = line.to_lowercase().replace('-', " ");
    let mark = |c: char| c.is_whitespace() || "*+|:".contains(c);
    line.trim_start_matches(mark)
        .strip_prefix(&label.to_lowercase())
        .and_then(|rest| rest.trim_start_matches(mark).strip_prefix('`'))
        .and_then(|rest| rest.split_once('`'))
        .is_some_and(|(command, _)| {
            // The first stage alone is no gate.
            let is_part = !holds.is_empty() && command.contains("--static");
            !command.trim().is_empty() && command.contains(holds) && !is_part
        })
}
