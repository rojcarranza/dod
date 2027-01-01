//! The sources of both sides in each language that `tested` names, as the rules on skips, on
//! silenced checks and on tests read them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use dod_core::{File, Language, Status};

use crate::adapters::Adapters;
use crate::check::Outcome;
use crate::issues::Issue;
use crate::languages;
use crate::marks::Source;
use crate::report::Fix;
use crate::sides::{Main, Sides, Tree};
use crate::tested::{Reader, Reading, TESTED};

/// One file.
pub struct Read {
    /// On its own side: main's may have moved since.
    pub name: String,
    pub language: Language,
    pub text: String,
    pub source: Source,
    /// Whether it holds only main's code, laid out anew.
    pub is_relaid: bool,
}

pub type Files = BTreeMap<String, Read>;

pub struct Sources<'a> {
    pub change: Files,
    /// By the name each file has in the change. Empty when main is not known.
    pub main: Files,
    /// The files that could not be read, each with why.
    unread: Vec<(String, String)>,
    main_unread: Vec<(String, String)>,
    read_by: Vec<ReadBy<'a>>,
}

/// A program that read some of them.
struct ReadBy<'a> {
    root: &'a Path,
    tracked: &'a [File],
    reader: Reader,
}

impl<'a> Sources<'a> {
    /// `sides` is `None` when no code file that dod judges is tracked.
    pub fn gather(sides: Option<&'a Sides>, code: &Adapters<'a>) -> Self {
        let mut sources = Self {
            change: Files::new(),
            main: Files::new(),
            unread: Vec::new(),
            main_unread: Vec::new(),
            read_by: Vec::new(),
        };
        let Some(sides) = sides else {
            return sources;
        };
        let readers = TESTED.into_iter().filter_map(|one| (one.reader)(code));
        sources.read_by = readers
            .map(|reader| ReadBy {
                root: &sides.change.tree.root,
                tracked: code.tracked,
                reader,
            })
            .collect();
        let mut known = HashMap::new();
        let mut side = |tree: &Tree, unread: &mut _| {
            let mut reading = Reading {
                code,
                tree,
                known: &mut known,
            };
            read_side(&mut reading, unread)
        };
        sources.change = side(&sides.change.tree, &mut sources.unread);
        for name in code.relaid() {
            if let Some(read) = sources.change.get_mut(&name) {
                read.is_relaid = true;
            }
        }
        if let Ok(Main {
            side: side_of_main,
            renames,
        }) = &sides.main
        {
            let main = side(&side_of_main.tree, &mut sources.main_unread);
            let named = main.into_iter().map(|(name, read)| {
                let new = renames.get(&name).cloned();
                (new.unwrap_or(name), read)
            });
            sources.main = named.collect();
        }
        sources
    }

    /// What a rule says when it cannot tell what the change holds. A program that reads a language
    /// for dod has to be the pinned one.
    pub fn unknown(&self, rule: &str, status: Status) -> Option<Outcome> {
        for ReadBy {
            root,
            tracked,
            reader,
        } in &self.read_by
        {
            let found = reader.version.clone();
            let state = reader.pinned.judge(root, tracked, found, rule, reader.tool);
            if let Some(fix) = state.fix {
                return Some(Outcome {
                    issues: state.issues,
                    ..Outcome::refused(status, fix, state.log)
                });
            }
        }
        if self.unread.is_empty() {
            return None;
        }
        let fix = |saw: String, write: &str| Fix {
            saw,
            cause: "a skip or a silenced check may stand there".into(),
            write: write.into(),
        };
        let issues = self.unread.iter().map(|(file, why)| {
            let fix = fix(
                format!("it cannot be read: {why}"),
                "mend it, then run dod check again",
            );
            Issue::of(&fix).at(file)
        });
        let whole = fix(
            format!("sources that cannot be read: {}", self.unread.len()),
            "mend each file that the log names, then run dod check again",
        );
        let log = self
            .unread
            .iter()
            .map(|(file, why)| format!("{file}: {why}\n"));
        Some(Outcome {
            issues: issues.collect(),
            ..Outcome::refused(status, whole, log.collect())
        })
    }

    /// The files of main that could not be read, each with why.
    pub fn main_unread(&self) -> Vec<String> {
        let files = self.main_unread.iter();
        files.map(|(file, why)| format!("{file}: {why}")).collect()
    }
}

fn read_side(reading: &mut Reading, unread: &mut Vec<(String, String)>) -> Files {
    let tree = reading.tree;
    let tracked = tree.files();
    let mut files = Files::new();
    for tested in TESTED {
        let mut texts = Vec::new();
        let names = languages::only(tested.language, &tracked);
        let files_of_their_own = names.iter().map(|name| tree.root.join(name));
        let files_of_their_own: HashSet<PathBuf> = files_of_their_own
            .filter(|path| !path.is_symlink())
            .filter_map(|path| path.canonicalize().ok())
            .collect();
        for name in names {
            let path = tree.root.join(&name);
            // A link's file is read under its own name, where it has one that is read. A link
            // that leads nowhere holds nothing to run.
            let is_read_there = |to: PathBuf| files_of_their_own.contains(&to);
            if path.is_symlink()
                && (!path.is_file() || path.canonicalize().is_ok_and(is_read_there))
            {
                continue;
            }
            let text = std::fs::read(&path);
            let text = text
                .map_err(|why| why.to_string())
                .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "it is not UTF-8".into()));
            match text {
                Ok(text) => texts.push((name, text)),
                Err(why) => unread.push((name, why)),
            }
        }
        for (name, text, source) in (tested.read)(reading, texts) {
            match source {
                Ok(source) => {
                    let read = Read {
                        name: name.clone(),
                        language: tested.language,
                        text,
                        source,
                        is_relaid: false,
                    };
                    files.insert(name, read);
                }
                Err(why) => unread.push((name, why.trim().into())),
            }
        }
    }
    for tested in TESTED {
        (tested.settle)(&mut files, tree);
    }
    files
}
