//! The files rule: how long a code file may grow, and that nothing built is kept in Git.

use std::collections::HashMap;

use dod_core::{
    FileState, Held, LISTED_LINES, Language, MOST_LINES, Status, file_state, files_status,
};

use crate::check::{Code, Outcome};
use crate::contents::{Content, Contents, File, Main, Reader};
use crate::files::Project;
use crate::included::Included;
use crate::issues::Issue;
use crate::links::Links;
use crate::report::{Check, Fix, Listed, timed};
use crate::shell::Shell;
use crate::sides::Tree;
use crate::sourced::Sourced;
use crate::{binaries, languages, rust_lines};

/// What the report calls the rule, and what judges it.
pub const RULE: (&str, &str) = ("files", "dod");

/// `shell` is `None` when no Shell file is tracked.
pub fn check(
    project: &Project,
    contents: &Contents,
    shell: Option<&Code<Shell>>,
) -> Result<Check, String> {
    let (rule, tool) = RULE;
    let (outcome, ran) = timed(|| judge(project, contents, shell));
    let version = env!("CARGO_PKG_VERSION");
    Ok(outcome?.check(
        rule,
        (tool, Some(version.into())),
        contents.names(),
        Some(ran),
    ))
}

/// A file as the rule reads it, and what kind of built file it is.
#[derive(Clone)]
struct Read {
    held: Held,
    /// Every line, also of a file that is no code by its name.
    lines: usize,
    built: Option<String>,
    /// For a link that stands for code: the file whose lines count for it.
    behind: Option<String>,
    /// The language that takes it in as code under a name that says nothing of it.
    taken_by: Option<Language>,
}

/// The files of the change or of main.
struct Side<'a> {
    files: &'a [File],
    links: Links<'a>,
    /// Read once a long file asks.
    included: Option<Included<'a>>,
    /// dod's copy of the files, for what reads its scripts.
    scripts: Option<(&'a Shell, &'a Tree)>,
    /// Read once a long file asks that Rust does not take in.
    sourced: Option<Sourced>,
}

impl<'a> Side<'a> {
    fn of(files: &'a [File], scripts: Option<(&'a Shell, &'a Tree)>) -> Self {
        Self {
            files,
            links: Links::of(files),
            included: None,
            scripts,
            sourced: None,
        }
    }

    /// The language that a file of this name is code of for whatever takes it in.
    fn taken_by(&mut self, name: &str, content: &[u8], reader: &mut Reader) -> Option<Language> {
        if self.is_rust(name, content, reader) {
            return Some(Language::Rust);
        }
        let (shell, tree) = self.scripts?;
        let sourced = self
            .sourced
            .get_or_insert_with(|| Sourced::in_tree(shell, tree));
        sourced.holds(name).then_some(Language::Shell)
    }

    /// Whether the compiler reads a file of this name as Rust. dod knows it by its name alone,
    /// which a document may share, so what it holds has to be Rust too.
    fn is_rust(&mut self, name: &str, content: &[u8], reader: &mut Reader) -> bool {
        let (files, links) = (self.files, &self.links);
        let included = self.included.get_or_insert_with(|| {
            let by_name = by_name(files);
            let names = files.iter().map(|file| dod_core::File {
                path: file.name.clone(),
                program: None,
            });
            Included::under_own_names(&names.collect::<Vec<_>>(), |name| {
                let text = by_name.get(name).map(|file| source(links, file, reader));
                text.unwrap_or_default()
            })
        });
        let Some(how) = included.how(name) else {
            return false;
        };
        std::str::from_utf8(content).is_ok_and(|text| rust_lines::is_rust(text, !how.is_certain))
    }
}

fn judge(
    project: &Project,
    contents: &Contents,
    shell: Option<&Code<Shell>>,
) -> Result<Outcome, String> {
    let main = match &contents.main {
        Ok(main) => main,
        Err(why) => return Ok(Outcome::no_main(files_status(None), why)),
    };
    let mut reader = Reader::open(project)?;
    let mut known = HashMap::new();
    let mut changes = Side::of(
        &contents.change,
        shell.map(|code| (&code.tools, &code.sides.change.tree)),
    );
    let on_main = shell.and_then(|code| Some((&code.tools, code.sides.main.as_ref().ok()?)));
    let on_main = on_main.map(|(shell, main)| (shell, &main.side.tree));
    let mut mains = Side::of(&main.files, on_main);
    let on_main = by_name(&main.files);
    let mut files = Vec::new();
    for file in &contents.change {
        let change = shown(&mut reader, &mut known, &mut changes, file)?;
        let old = on_main.get(old_name(main, &file.name));
        let old = old
            .map(|old| shown(&mut reader, &mut known, &mut mains, old))
            .transpose()?;
        files.push((file.name.as_str(), change, old));
    }
    let sides: Vec<_> = files
        .iter()
        .map(|(_, change, old)| (change.held, old.as_ref().map(|old| old.held)))
        .collect();
    let in_state = |state: FileState| -> Vec<(&str, &Read)> {
        std::iter::zip(&files, &sides)
            .filter(|(_, (change, old))| file_state(*change, *old) == state)
            .map(|((name, change, _), _)| (*name, change))
            .collect()
    };
    let refused = in_state(FileState::Refused);
    let status = files_status(Some(&sides));
    let mut outcome = match status {
        Status::Fail => fail(status, &refused),
        _ => Outcome::new(
            status,
            format!("tracked files read by dod: {}", files.len()),
        ),
    };
    outcome.counts = Some((files.len() - refused.len(), refused.len()));
    let older = in_state(FileState::Older);
    outcome.listed = listed(&in_state(FileState::Listed), &older);
    outcome.older = older.into_iter().map(place).collect();
    Ok(outcome)
}

fn by_name(files: &[File]) -> HashMap<&str, &File> {
    files
        .iter()
        .map(|file| (file.name.as_str(), file))
        .collect()
}

/// The text that the compiler finds under a file's name. One that cannot be read takes in nothing.
fn source(links: &Links, file: &File, reader: &mut Reader) -> String {
    let end = match file.is_link {
        true => links.end(file, reader).ok().flatten(),
        false => Some(file),
    };
    let text = end.and_then(|end| reader.read(end).ok());
    String::from_utf8_lossy(&text.unwrap_or_default()).into_owned()
}

/// What the file is called on main.
fn old_name<'a>(main: &'a Main, name: &'a str) -> &'a str {
    main.moved.get(name).map_or(name, String::as_str)
}

/// A file as whoever opens it by its name finds it. The compiler takes a link named `table.rs` for
/// code, whatever the file that it leads to is called, and any file that `#[path]` names. Bash does
/// so with any file that `source` names.
fn shown(
    reader: &mut Reader,
    known: &mut HashMap<File, Read>,
    side: &mut Side,
    file: &File,
) -> Result<Read, String> {
    let own = read(reader, known, file)?;
    let (end, there) = if file.is_link {
        let Some(end) = side.links.end(file, reader)? else {
            return Ok(own);
        };
        (end, read(reader, known, end)?)
    } else {
        (file, own.clone())
    };
    // Code and built files are judged under the name they have themselves, and a short file is fine
    // whatever it holds.
    let is_judged = there.built.is_some() || there.held.code_lines.is_some();
    if is_judged || there.lines < LISTED_LINES {
        return Ok(own);
    }
    let content = reader.read(end)?;
    if file.is_link && side.taken_by(&end.name, &content, reader).is_some() {
        return Ok(own);
    }
    let is_named = file.is_link && languages::is_code(&file.name, &content);
    let taken_by = match is_named {
        true => None,
        false => side.taken_by(&file.name, &content, reader),
    };
    if !is_named && taken_by.is_none() {
        return Ok(own);
    }
    Ok(Read {
        held: Held {
            code_lines: Some(there.lines),
            is_built: false,
        },
        behind: file.is_link.then(|| end.name.clone()),
        taken_by,
        ..there
    })
}

/// Main has most contents too, so each is read once.
fn read(reader: &mut Reader, known: &mut HashMap<File, Read>, file: &File) -> Result<Read, String> {
    if let Some(read) = known.get(file).filter(|_| file.content != Content::Edited) {
        return Ok(read.clone());
    }
    let content = reader.read(file)?;
    let built = binaries::kind(&file.name, &content);
    let is_code = built.is_none() && languages::is_code(&file.name, &content);
    let lines = lines(&content);
    let read = Read {
        held: Held {
            code_lines: is_code.then_some(lines),
            is_built: built.is_some(),
        },
        lines,
        built,
        behind: None,
        taken_by: None,
    };
    known.insert(file.clone(), read.clone());
    Ok(read)
}

/// Every line counts, blank or not. It ends with a line feed, with a carriage return as on an old
/// Mac, or with both as on Windows. The last one needs no line end.
fn lines(content: &[u8]) -> usize {
    // Some Windows programs write two bytes for each letter. One is zero, but not in every script:
    // `上` holds the byte of a line end. To read the bytes in pairs would count that right, and would
    // let a script hide its lines behind the mark that such a file starts with.
    let text: Vec<u8> = content.iter().copied().filter(|byte| *byte != 0).collect();
    let ends = |at: usize| match text[at] {
        b'\n' => true,
        b'\r' => text.get(at + 1) != Some(&b'\n'),
        _ => false,
    };
    let ended = (0..text.len()).filter(|at| ends(*at)).count();
    ended + usize::from(!text.is_empty() && !ends(text.len() - 1))
}

fn place((name, read): (&str, &Read)) -> String {
    match (&read.built, read.held.code_lines) {
        (Some(kind), _) => format!("{name} is {kind}"),
        (None, lines) => {
            let link = read.behind.as_ref();
            let link = link.map_or(String::new(), |end| format!(", a link to {end},"));
            let comma = if link.is_empty() { "," } else { "" };
            let taken = read.taken_by.map(languages::name);
            let taken = taken.map_or(String::new(), |language| {
                format!("{comma} which {language} takes in as code,")
            });
            let lines = lines.unwrap_or_default();
            format!("{name}{link}{taken} has {lines} lines")
        }
    }
}

fn places(files: &[(&str, &Read)]) -> String {
    let places: Vec<String> = files.iter().copied().map(place).collect();
    places.join(", ")
}

const SHORTEN: &str =
    "split the file by what its parts are for, until each has at most 1,000 lines";
const TAKE_OUT: &str = "take the built file out of Git, such as by `git rm --cached <file>`, name \
                        it in .gitignore, and build it from its source where it is used";

const GREW: &str =
    "a change takes no code file over 1,000 lines, and main has none this long there";
const BUILT: &str = "what a compiler or packager writes has no place in Git, and main lacks it";

fn issue((name, read): (&str, &Read)) -> Issue {
    let (words, cause, write) = match &read.built {
        Some(kind) => (format!("{kind}, which is built"), BUILT, TAKE_OUT),
        None => {
            let lines = thousands(read.held.code_lines.unwrap_or_default() as u64);
            let most = thousands(MOST_LINES as u64);
            let there = read.behind.as_ref().map_or(String::new(), |end| {
                format!(" in {end}, where this link leads")
            });
            let taken = read.taken_by.map(languages::name);
            let taken = taken.map_or(String::new(), |language| {
                format!(", which {language} takes in as code")
            });
            let words = format!("{lines} lines{there}{taken}, and the limit is {most}");
            (words, GREW, SHORTEN)
        }
    };
    let fix = Fix {
        saw: words,
        cause: cause.into(),
        write: write.into(),
    };
    Issue::of(&fix).at(name)
}

/// Such as `1,101`.
pub fn thousands(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

fn fail(status: Status, refused: &[(&str, &Read)]) -> Outcome {
    let (built, long): (Vec<_>, Vec<_>) = refused
        .iter()
        .copied()
        .partition(|(_, read)| read.held.is_built);
    let mut found = Vec::new();
    let mut causes = Vec::new();
    let mut write = Vec::new();
    if !long.is_empty() {
        found.push(format!(
            "code files over {MOST_LINES} lines: {}",
            long.len()
        ));
        causes.push(GREW);
        write.push(SHORTEN);
    }
    if !built.is_empty() {
        found.push(format!("built files: {}", built.len()));
        causes.push(BUILT);
        write.push(TAKE_OUT);
    }
    Outcome {
        fix: Some(Fix {
            saw: places(refused),
            cause: causes.join("; "),
            write: write.join("; "),
        }),
        issues: refused.iter().copied().map(issue).collect(),
        ..Outcome::new(status, found.join(", "))
    }
}

fn listed(long: &[(&str, &Read)], older: &[(&str, &Read)]) -> Vec<Listed> {
    let (built, over): (Vec<_>, Vec<_>) = older
        .iter()
        .copied()
        .partition(|(_, read)| read.held.is_built);
    let entry = |files: &[(&str, &Read)], what: String, write: &str| {
        (!files.is_empty()).then(|| Listed {
            saw: format!("{what}: {}", places(files)),
            write: write.into(),
        })
    };
    [
        entry(
            long,
            format!("code files from {LISTED_LINES} lines"),
            "split the file before a change takes it over 1,000 lines",
        ),
        entry(
            &over,
            format!("code files over {MOST_LINES} lines, as on main"),
            SHORTEN,
        ),
        entry(&built, "built files, as on main".into(), TAKE_OUT),
    ]
    .into_iter()
    .flatten()
    .collect()
}
