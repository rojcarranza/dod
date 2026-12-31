//! The Rust and Shell sources of both sides, as the rules on skips, on silenced checks and on tests
//! read them.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;

use dod_core::{File, Language, Status};

use crate::check::{Code, Outcome};
use crate::issues::Issue;
use crate::marks::Source;
use crate::own_skips::is_bats;
use crate::report::Fix;
use crate::rust_macros::Macros;
use crate::shell::Shell;
use crate::sides::{Main, Sides, Tree};
use crate::{kept_from, languages, own_skips, pins, rust_marks, shell_marks, shell_tree, shfmt};

/// One file.
pub struct Read {
    /// On its own side: main's may have moved since.
    pub name: String,
    pub language: Language,
    pub text: String,
    pub source: Source,
}

pub type Files = BTreeMap<String, Read>;

pub struct Sources<'a> {
    pub change: Files,
    /// By the name each file has in the change. Empty when main is not known.
    pub main: Files,
    /// The files that could not be read, each with why.
    unread: Vec<(String, String)>,
    main_unread: Vec<(String, String)>,
    shfmt: Option<Shfmt<'a>>,
}

struct Shfmt<'a> {
    root: &'a Path,
    tracked: &'a [File],
    version: Result<String, String>,
}

impl<'a> Sources<'a> {
    /// `sides` is `None` when no code file that dod judges is tracked, and `shell` when no Shell file is.
    pub fn gather(sides: Option<&Sides>, shell: Option<&'a Code<'a, Shell>>) -> Self {
        let mut sources = Self {
            change: Files::new(),
            main: Files::new(),
            unread: Vec::new(),
            main_unread: Vec::new(),
            shfmt: shell.map(|shell| Shfmt {
                root: &shell.sides.change.tree.root,
                tracked: shell.tracked,
                version: shfmt::version(shell),
            }),
        };
        let Some(sides) = sides else {
            return sources;
        };
        let mut reader = Reader {
            shell: shell.map(|shell| &shell.tools),
            known: HashMap::new(),
        };
        sources.change = reader.side(&sides.change.tree, &mut sources.unread);
        if let Ok(Main { side, renames }) = &sides.main {
            let main = reader.side(&side.tree, &mut sources.main_unread);
            let named = main.into_iter().map(|(name, read)| {
                let new = renames.get(&name).cloned();
                (new.unwrap_or(name), read)
            });
            sources.main = named.collect();
        }
        sources
    }

    /// What a rule says when it cannot tell what the change holds. shfmt reads Shell for dod, so
    /// it has to be the pinned one.
    pub fn unknown(&self, rule: &str, status: Status) -> Option<Outcome> {
        if let Some(shfmt) = &self.shfmt {
            let found = shfmt.version.clone();
            let state = pins::SHFMT.judge(shfmt.root, shfmt.tracked, found, rule, "shfmt");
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

/// What a text is read by: its language, whether it holds tests of bats, the macros beside it, and
/// itself.
type Key = (&'static str, bool, Rc<str>, String);

struct Reader<'a> {
    shell: Option<&'a Shell>,
    /// What each text holds. Most of them stand on both sides.
    known: HashMap<Key, Result<Source, String>>,
}

impl Reader<'_> {
    fn side(&mut self, tree: &Tree, unread: &mut Vec<(String, String)>) -> Files {
        let mut texts = Vec::new();
        let tracked = tree.files();
        for language in languages::TESTED {
            for name in languages::only(language, &tracked) {
                let path = tree.root.join(&name);
                // A link's file is read under its own name.
                if path.is_symlink() {
                    continue;
                }
                let text = std::fs::read(&path);
                let text = text.map_err(|why| why.to_string()).and_then(|bytes| {
                    String::from_utf8(bytes).map_err(|_| "it is not UTF-8".into())
                });
                match text {
                    Ok(text) => texts.push((name, language, text)),
                    Err(why) => unread.push((name, why)),
                }
            }
        }
        let of_rust = texts
            .iter()
            .filter(|(_, language, _)| *language == Language::Rust);
        let macros = Macros::of(of_rust.map(|(.., text)| text.as_str()));
        let mut files = Files::new();
        for (name, language, text) in texts {
            match self.read(tree, &name, language, text, &macros) {
                Ok(read) => {
                    files.insert(name, read);
                }
                Err(why) => unread.push((name, why.trim().into())),
            }
        }
        own_skips::take_out(&mut files);
        kept_from::silence(&mut files, tree);
        files
    }

    fn read(
        &mut self,
        tree: &Tree,
        name: &str,
        language: Language,
        text: String,
        macros: &Macros,
    ) -> Result<Read, String> {
        let is_bats = is_bats(name);
        let beside = match language {
            Language::Rust => macros.key.clone(),
            Language::Shell | Language::Python => Rc::default(),
        };
        let key = (languages::name(language), is_bats, beside, text);
        let source = match self.known.get(&key) {
            Some(known) => known.clone(),
            None => {
                let text = &key.3;
                let read = match (language, self.shell) {
                    (Language::Rust, _) => rust_marks::read(text, macros),
                    (Language::Shell, Some(shell)) if is_bats || shell_marks::may_hold(text) => {
                        shell_tree::read(shell, &tree.root, name, |tree| {
                            Some(shell_marks::read(tree, text, is_bats))
                        })
                    }
                    (Language::Shell | Language::Python, _) => Ok(Source::default()),
                };
                self.known.insert(key.clone(), read.clone());
                read
            }
        };
        Ok(Read {
            name: name.into(),
            language,
            text: key.3,
            source: source?,
        })
    }
}
