//! Finds the files that a Shell script reads as code whatever they are called: by `.`, by `source`
//! or by `load` of bats. A change could otherwise keep its code out of what dod counts.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use dod_core::Language;
use serde_json::Value;

use crate::own_skips::{is_bats, joined};
use crate::shell::Shell;
use crate::shell_marks::{literal, may_read};
use crate::sides::Tree;
use crate::{languages, shell_tree};

/// The files that are Shell neither by their name nor by their first line, and that a script reads.
/// A link stands here as the file that it leads to.
pub struct Sourced(HashSet<String>);

/// What stands in a path for a part that only a run tells.
const ANY: char = '\0';

/// How a script names a file that it reads.
struct Reading {
    path: String,
    is_load: bool,
}

/// A file as shfmt reads it.
struct Text {
    reads: Vec<Reading>,
    /// Whether it holds a function, a loop or a choice. Prose and data may read as plain commands,
    /// and never as one of these.
    is_surely_code: bool,
}

/// How well a file fits the path that a script reads.
#[derive(Clone, Copy)]
enum Fit {
    /// The path leads there, from the project's root or from the script's folder.
    Here,
    /// The file has the path's last part, and the path leads to no file of the project.
    Named,
    /// The file has that name in another folder than the path's, or dod knows a part of the name.
    Maybe,
}

impl Fit {
    /// Bash runs a file up to what it cannot read, so one where the path leads counts whatever
    /// shfmt says of it.
    fn is_met_by(self, text: Option<&Text>) -> bool {
        match self {
            Self::Here => true,
            Self::Named => text.is_some(),
            Self::Maybe => text.is_some_and(|text| text.is_surely_code),
        }
    }
}

impl Sourced {
    /// A script that shfmt cannot read takes in nothing here. Format does not pass on it.
    pub fn in_tree(shell: &Shell, tree: &Tree) -> Self {
        let tracked = languages::read(&tree.root, &tree.tracked);
        let scripts = languages::only(Language::Shell, &tracked);
        let read = |name: &String| Text::read(shell, tree, name).map(Rc::new);
        let is_reader = |name: &&String| {
            let text = std::fs::read(tree.root.join(name)).unwrap_or_default();
            may_read(&String::from_utf8_lossy(&text))
        };
        let readers = scripts.iter().filter(is_reader);
        let mut open: Vec<(String, Option<Rc<Text>>)> =
            readers.map(|name| (name.clone(), read(name))).collect();
        let others = Others {
            tree,
            names: tree
                .tracked
                .iter()
                .filter(|n| !scripts.contains(n))
                .collect(),
        };
        let mut texts: HashMap<String, Option<Rc<Text>>> = HashMap::new();
        let mut files = HashSet::new();
        while let Some((by, text)) = open.pop() {
            for reading in text.iter().flat_map(|text| &text.reads) {
                for (file, fit) in others.found(&by, reading) {
                    let text = texts.entry(file.clone()).or_insert_with(|| {
                        let text = read(&file);
                        open.push((file.clone(), text.clone()));
                        text
                    });
                    if fit.is_met_by(text.as_deref()) {
                        files.insert(file);
                    }
                }
            }
        }
        Self(files)
    }

    pub fn holds(&self, file: &str) -> bool {
        self.0.contains(file)
    }
}

/// The tracked files that are no Shell by what they say of themselves.
struct Others<'a> {
    tree: &'a Tree,
    names: HashSet<&'a String>,
}

impl Others<'_> {
    fn found(&self, by: &str, reading: &Reading) -> Vec<(String, Fit)> {
        let path = reading.path.as_str();
        let last = path.rsplit('/').next().unwrap_or(path);
        let (here, elsewhere) = match last.contains(ANY) {
            // A name that only a run tells could be that of any file.
            true if last.chars().all(|c| c == ANY) => return Vec::new(),
            true => (HashSet::new(), Fit::Maybe),
            false => {
                let Some(here) = self.leads_to(by, reading) else {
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
        let named = self.names.iter().filter(|name| is_named(name, last));
        // The path may name a link, and the lines that count are those of the file behind it.
        let named = named.filter_map(|name| self.tree.real_name(&self.tree.root.join(name)));
        let named: Vec<String> = named.filter(|name| !here.contains(name)).collect();
        // Outside a test of bats, a function of the project may be called `load`.
        let is_sure = !reading.is_load || is_bats(by);
        let here = here.into_iter().map(|name| (name, Fit::Here));
        let named = named.into_iter().map(|name| (name, elsewhere));
        here.chain(named)
            .filter(|(name, _)| self.names.contains(name))
            .map(|(name, fit)| (name, if is_sure { fit } else { Fit::Maybe }))
            .collect()
    }

    /// The files where a path leads. A script starts it where it runs, or puts its own folder in
    /// front by a variable. `None` where bats takes a file that ends in `.bash` for it.
    fn leads_to(&self, by: &str, reading: &Reading) -> Option<HashSet<String>> {
        let path = reading.path.rsplit_once(ANY);
        let path = path.map_or(&*reading.path, |(_, end)| end.trim_start_matches('/'));
        let folder = by.rsplit_once('/').map_or("", |(folder, _)| folder);
        let from = if reading.is_load {
            vec![folder]
        } else {
            vec!["", folder]
        };
        let places = from.into_iter().filter_map(|from| joined(from, path));
        let places: Vec<String> = places.collect();
        let is_file = |name: &str| self.tree.root.join(name).is_file();
        if reading.is_load && places.iter().any(|name| is_file(&format!("{name}.bash"))) {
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
                reads: Vec::new(),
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
                if let (Some("CallExpr"), Some(Value::Array(words))) = (kind, fields.get("Args")) {
                    self.reads.extend(reading(words));
                }
                fields.values().for_each(|field| self.note(field));
            }
            Value::Array(nodes) => nodes.iter().for_each(|node| self.note(node)),
            _ => {}
        }
    }
}

/// What a command reads as Shell, if it does, as in `command . -- ./lib.txt`.
fn reading(words: &[Value]) -> Option<Reading> {
    let is = |word: &Value, names: &[&str]| {
        let word = literal(word);
        word.is_some_and(|word| names.contains(&&*word))
    };
    let before = |word: &&Value| is(word, &["builtin", "command", "--"]);
    let (command, given) = words[words.iter().take_while(before).count()..].split_first()?;
    let is_load = is(command, &["load"]);
    if !is_load && !is(command, &[".", "source"]) {
        return None;
    }
    let file = match given {
        [dashes, file, ..] if is(dashes, &["--"]) => file,
        // Bash 5.3 looks for the file in the folders that `-p` names.
        [option, _, file, ..] if is(option, &["-p"]) => file,
        [file, ..] => file,
        [] => return None,
    };
    Some(Reading {
        path: known(file, false),
        is_load,
    })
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
