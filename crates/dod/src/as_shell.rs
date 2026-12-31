//! Finds the files that a script has a shell run, whatever they are called: one that it reads by `.`,
//! by `source` or by `load` of bats, and one that it starts, as in `bash started.txt`. A change could
//! otherwise keep its code from every rule that judges Shell.

use std::collections::{HashMap, HashSet};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::rc::Rc;

use dod_core::Language;
use serde_json::Value;

use crate::own_skips::{is_bats, joined};
use crate::shell::Shell;
use crate::shell_marks::literal;
use crate::sides::{Sides, Tree};
use crate::{languages, shell_tree};

/// What stands in a path for a part that only a run tells.
const ANY: char = '\0';

/// Has each side say which of its files a script has a shell run.
pub fn find(shell: &Shell, sides: &mut Sides) {
    let mut reader = Reader {
        shell,
        known: HashMap::new(),
    };
    let main = sides.main.as_mut().ok().map(|main| &mut main.side.tree);
    for tree in std::iter::once(&mut sides.change.tree).chain(main) {
        tree.as_shell = reader.side(tree);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// By `.` or by `source`.
    Read,
    /// By `load` of bats.
    Load,
    /// As a shell's script, as in `bash started.txt`.
    Script,
    /// By its own path, as in `./started`. Without a `#!` line a shell runs it.
    Program,
}

/// How a script names a file that it has a shell run.
struct Named {
    path: String,
    how: How,
    /// Whether the words around it surely mean this. `echo bash notes.txt` starts nothing.
    is_sure: bool,
}

/// A file as shfmt reads it.
struct Text {
    names: Vec<Named>,
    /// Whether it holds a function, a loop or a choice. Prose and data may read as plain commands,
    /// and never as one of these.
    is_surely_code: bool,
}

/// How well a file fits the path that a script names.
#[derive(Clone, Copy)]
enum Fit {
    /// The path leads there, from the project's root or from the script's folder.
    Here,
    /// The file has the path's last part, and the path leads to no file of the project.
    Named,
    /// The file has that name in another folder than the path's, dod knows a part of the name, or
    /// the words around the path may mean something else.
    Maybe,
}

impl Fit {
    /// A shell runs a file up to what it cannot read, so one where the path leads counts whatever
    /// shfmt says of it.
    fn is_met_by(self, text: Option<&Text>) -> bool {
        match self {
            Self::Here => true,
            Self::Named => text.is_some(),
            Self::Maybe => text.is_some_and(|text| text.is_surely_code),
        }
    }
}

struct Reader<'a> {
    shell: &'a Shell,
    /// What each text holds, by its ending too, which tells shfmt the dialect. Most of them stand on
    /// both sides.
    known: HashMap<(String, Vec<u8>), Option<Rc<Text>>>,
}

impl Reader<'_> {
    /// A script that shfmt cannot read names nothing here. Format does not pass on it.
    fn side(&mut self, tree: &Tree) -> HashSet<String> {
        let others = Others::of(tree);
        let mut files = HashSet::new();
        let mut open = languages::only(Language::Shell, &tree.files());
        while let Some(by) = open.pop() {
            let text = self.read(tree, &by);
            for named in text.iter().flat_map(|text| &text.names) {
                for (file, fit) in others.found(&by, named) {
                    if !files.contains(&file) && fit.is_met_by(self.read(tree, &file).as_deref()) {
                        files.insert(file.clone());
                        open.push(file);
                    }
                }
            }
        }
        files
    }

    /// `None` for a file that shfmt cannot read.
    fn read(&mut self, tree: &Tree, name: &str) -> Option<Rc<Text>> {
        let content = std::fs::read(tree.root.join(name)).ok()?;
        let ending = Path::new(name).extension().unwrap_or_default();
        let key = (ending.to_string_lossy().into_owned(), content);
        let read = || Text::read(self.shell, tree, name).map(Rc::new);
        self.known.entry(key).or_insert_with(read).clone()
    }
}

/// The tracked files that are no Shell by what they say of themselves.
struct Others<'a> {
    tree: &'a Tree,
    /// Whether each is code in another language by what it says of itself.
    names: HashMap<String, bool>,
}

impl<'a> Others<'a> {
    fn of(tree: &'a Tree) -> Self {
        let mut names = HashMap::new();
        for file in tree.files() {
            let language = languages::of(&tree.root, &file);
            // Rust's own tools read a file of that name. A script that Fish or Zsh runs too may read
            // one of theirs there, which the tools for Shell cannot read.
            let is_apart = ["Fish", "Rust", "Shell", "Zsh"];
            if !language.as_deref().is_some_and(|l| is_apart.contains(&l)) {
                names.insert(file.path, language.is_some());
            }
        }
        Self { tree, names }
    }

    fn found(&self, by: &str, named: &Named) -> Vec<(String, Fit)> {
        let path = named.path.as_str();
        let last = path.rsplit('/').next().unwrap_or(path);
        let (here, elsewhere) = match last.contains(ANY) {
            // A name that only a run tells could be that of any file.
            true if last.chars().all(|c| c == ANY) => return Vec::new(),
            true => (HashSet::new(), Fit::Maybe),
            false => {
                let Some(here) = self.leads_to(by, named) else {
                    return Vec::new();
                };
                let elsewhere = if here.is_empty() {
                    Fit::Named
                } else {
                    Fit::Maybe
                };
                (here, elsewhere)
            }
        };
        let alike = self.names.keys().filter(|name| is_named(name, last));
        // The path may name a link, and what counts is the file behind it.
        let alike = alike.filter_map(|name| self.tree.real_name(&self.tree.root.join(name)));
        let alike: Vec<String> = alike.filter(|name| !here.contains(name)).collect();
        let fit = |name: &str, fit: Fit| {
            let is_other_code = *self.names.get(name)?;
            match (named.how, fit) {
                _ if !named.is_sure => Some(Fit::Maybe),
                // Outside a test of bats, a function of the project may be called `load`.
                (How::Load, _) if !is_bats(by) => Some(Fit::Maybe),
                // The system starts no other one, and a built program is no Shell.
                (How::Program, _) if !self.may_start(name) => None,
                (How::Program, Fit::Here) => Some(Fit::Named),
                (_, Fit::Named) if is_other_code => Some(Fit::Maybe),
                _ => Some(fit),
            }
        };
        let here = here.into_iter().map(|name| (name, Fit::Here));
        let alike = alike.into_iter().map(|name| (name, elsewhere));
        here.chain(alike)
            .filter_map(|(name, how)| fit(&name, how).map(|fit| (name, fit)))
            .collect()
    }

    /// Whether the file is marked as a program.
    fn may_start(&self, name: &str) -> bool {
        let file = self.tree.root.join(name).metadata();
        file.is_ok_and(|file| file.permissions().mode() & 0o111 != 0)
    }

    /// The files where a path leads. A script starts it where it runs, or puts its own folder in
    /// front by a variable. `None` where bats takes a file that ends in `.bash` for it.
    fn leads_to(&self, by: &str, named: &Named) -> Option<HashSet<String>> {
        let path = named.path.rsplit_once(ANY);
        let path = path.map_or(&*named.path, |(_, end)| end.trim_start_matches('/'));
        let folder = by.rsplit_once('/').map_or("", |(folder, _)| folder);
        let is_load = named.how == How::Load;
        let from = if is_load {
            vec![folder]
        } else {
            vec!["", folder]
        };
        let places = from.into_iter().filter_map(|from| joined(from, path));
        let places: Vec<String> = places.collect();
        let is_file = |name: &str| self.tree.root.join(name).is_file();
        if is_load && places.iter().any(|name| is_file(&format!("{name}.bash"))) {
            return None;
        }
        let there = places.iter().filter(|name| is_file(name));
        let there = there.filter_map(|name| self.tree.real_name(&self.tree.root.join(name)));
        Some(there.collect())
    }
}

/// Whether a file has this name, as far as it is known. macOS finds a file by its name in any
/// capitals.
fn is_named(file: &str, known: &str) -> bool {
    let file = file.rsplit('/').next().unwrap_or(file).to_lowercase();
    let known = known.to_lowercase();
    let Some((start, rest)) = known.split_once(ANY) else {
        return file == known;
    };
    let end = rest.rsplit_once(ANY).map_or(rest, |(_, end)| end);
    let left = file.strip_prefix(start);
    left.is_some_and(|left| left.ends_with(end))
}

impl Text {
    /// `None` for a file that shfmt cannot read.
    fn read(shell: &Shell, tree: &Tree, name: &str) -> Option<Self> {
        let text = shell_tree::read(shell, &tree.root, name, |tree| {
            let mut text = Self {
                names: Vec::new(),
                is_surely_code: false,
            };
            text.note(tree);
            Some(text)
        });
        text.ok()
    }

    fn note(&mut self, node: &Value) {
        const CODE: [&str; 5] = [
            "CaseClause",
            "ForClause",
            "FuncDecl",
            "IfClause",
            "WhileClause",
        ];
        match node {
            Value::Object(fields) => {
                let kind = fields.get("Type").and_then(Value::as_str);
                self.is_surely_code |= kind.is_some_and(|kind| CODE.contains(&kind));
                if let Some(words) = node["Cmd"]["Args"].as_array() {
                    self.names.extend(named(words, &node["Redirs"]));
                }
                fields.values().for_each(|field| self.note(field));
            }
            Value::Array(nodes) => nodes.iter().for_each(|node| self.note(node)),
            _ => {}
        }
    }
}

/// The file that a command has a shell run, if it does, as in `command . -- ./lib.txt`.
fn named(words: &[Value], redirects: &Value) -> Option<Named> {
    let (command, given) = behind(words).split_first()?;
    let (file, how, is_sure) = match literal(command).as_deref() {
        Some("load") => (operand(given)?, How::Load, true),
        Some("." | "source") => (operand(given)?, How::Read, true),
        _ if is_shell(command) => (script(given, redirects)?, How::Script, true),
        _ => match given.iter().position(is_shell) {
            Some(at) => (script(&given[at + 1..], redirects)?, How::Script, false),
            None => (command, How::Program, true),
        },
    };
    let path = known(file, false);
    // Without a slash the system looks for a program in its own folders.
    (how != How::Program || path.contains('/')).then_some(Named { path, how, is_sure })
}

/// The command that another one starts, as in `exec -a name env A=1 bash started.txt`.
fn behind(mut words: &[Value]) -> &[Value] {
    /// Each runs the command that comes after its own options and variables.
    const STARTERS: [&str; 7] = ["builtin", "command", "env", "exec", "nohup", "run", "sudo"];
    /// Their options with a value in the next word.
    const VALUED: [&str; 4] = ["-C", "-a", "-g", "-u"];
    while let Some(word) = words.first().and_then(literal) {
        let is_option = word.starts_with(['-', '!']) || word.contains('=');
        if !is_option && !STARTERS.contains(&base(&word)) {
            break;
        }
        let taken = 1 + usize::from(VALUED.contains(&&*word));
        words = words.get(taken..).unwrap_or_default();
    }
    words
}

/// The file that `.`, `source` or `load` is given.
fn operand(given: &[Value]) -> Option<&Value> {
    let option = given.first().and_then(literal);
    given.get(match option.as_deref() {
        Some("--") => 1,
        // Bash 5.3 looks for the file in the folders that `-p` names.
        Some("-p") => 2,
        _ => 0,
    })
}

/// The file that a shell started with these words runs. It reads its input where they name none.
fn script<'w>(given: &'w [Value], redirects: &'w Value) -> Option<&'w Value> {
    let mut words = given.iter();
    while let Some(word) = words.next() {
        let Some(option) = literal(word) else {
            return Some(word);
        };
        match &*option {
            "-" | "--" => return words.next(),
            "--init-file" | "--rcfile" => {
                words.next();
            }
            long if long.starts_with("--") => {}
            short if short.starts_with(['-', '+']) => {
                // The next word is the script itself.
                if short.contains('c') {
                    return None;
                }
                if short.contains('s') {
                    break;
                }
                // As in `-eo pipefail`.
                for _ in short.matches(['o', 'O']) {
                    words.next();
                }
            }
            _ => return Some(word),
        }
    }
    let mut redirects = redirects.as_array()?.iter();
    redirects
        .find(|redirect| redirect["Op"] == "<")
        .map(|redirect| &redirect["Word"])
}

/// Whether a word names a shell that dod judges, as in `/bin/sh` or `"$BASH"`.
fn is_shell(word: &Value) -> bool {
    if let Some(word) = literal(word) {
        return ["ash", "bash", "dash", "ksh", "sh"].contains(&base(&word));
    }
    let only = |word: &Value| match word["Parts"].as_array().map(Vec::as_slice) {
        Some([part]) => Some(part.clone()),
        _ => None,
    };
    let part = only(word).and_then(|part| match part["Type"].as_str() {
        Some("DblQuoted") => only(&part),
        _ => Some(part),
    });
    part.is_some_and(|part| {
        let name = part["Param"]["Value"].as_str();
        name.is_some_and(|name| ["BASH", "SHELL"].contains(&name))
    })
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The text of a word, with `ANY` for each part of it that a run puts there.
fn known(word: &Value, is_quoted: bool) -> String {
    let parts = word["Parts"].as_array().into_iter().flatten();
    let text = |part: &Value| match part["Type"].as_str() {
        Some("DblQuoted") => known(part, true),
        Some("SglQuoted") => part["Value"].as_str().unwrap_or_default().into(),
        Some("Lit") => {
            let text = part["Value"].as_str().unwrap_or_default();
            let text = text.chars().filter(|c| *c != '\\');
            // As in `. ./parts/*.txt`.
            let is_pattern = |c: char| !is_quoted && "*?[]{}".contains(c);
            text.map(|c| if is_pattern(c) { ANY } else { c }).collect()
        }
        _ => ANY.to_string(),
    };
    parts.map(text).collect()
}
