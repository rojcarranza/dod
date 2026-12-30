//! Finds the files that a build takes in as Rust whatever they are called: by `include!`, by a
//! module's `path`, by the manifest or behind a link. A change could otherwise keep its code out of
//! what dod reads.

use std::path::Path;

use dod_core::{File, Language};
use proc_macro2::TokenTree;
use toml::Value;

use crate::rust_attributes::{self, bare, is_sign, is_word, listed};
use crate::sides::Tree;
use crate::{languages, rust_lines, toml_text};

pub struct Included<'a> {
    /// What the manifests and the Rust files take in.
    taken: Vec<Taken>,
    /// Each tracked link, with the name of the file that it leads to in the end.
    links: Vec<(&'a File, String)>,
}

/// How the code takes in a file.
#[derive(Clone, Copy)]
pub struct How {
    /// Whether dod knows the whole name that it is taken in by. A part that a build or a macro's
    /// caller gives may be anything.
    pub is_certain: bool,
    /// Whether what it holds may run, and is not the value of a static alone.
    pub runs: bool,
}

/// A name that code takes a file in by.
struct Taken {
    /// The path as far as it is known, with `ANY` for each part that is not.
    path: String,
    runs: bool,
}

const ANY: char = '\0';
const MANIFEST: &str = "Cargo.toml";

impl<'a> Included<'a> {
    pub fn in_tree(tree: &Tree, tracked: &'a [File]) -> Self {
        let read = |name: &str| {
            let text = std::fs::read(tree.root.join(name)).unwrap_or_default();
            String::from_utf8_lossy(&text).into_owned()
        };
        Self {
            links: links(tree, tracked),
            ..Self::under_own_names(tracked, read)
        }
    }

    /// The same where a file behind a link counts for nothing under the link's name. `read` gives
    /// the text of a tracked file, or nothing for one that cannot be read.
    pub fn under_own_names(tracked: &[File], read: impl FnMut(&str) -> String) -> Self {
        Self {
            taken: all(tracked, read),
            links: Vec::new(),
        }
    }

    /// `None` for a file that no code takes in.
    pub fn how(&self, file: &str) -> Option<How> {
        let leads_here = self.links.iter().filter(|(_, end)| end == file);
        let links: Vec<&File> = leads_here.map(|(link, _)| *link).collect();
        let names = links.iter().map(|link| link.path.as_str()).chain([file]);
        let is_taken = |taken: &&Taken| names.clone().any(|name| taken.may_be(name));
        let ways = self.taken.iter().filter(is_taken).map(|taken| How {
            is_certain: !taken.name().contains(ANY),
            runs: taken.runs,
        });
        // The compiler opens a link by its own name, so it finds a module there.
        let is_module = links.iter().any(|link| Language::Rust.holds(link));
        let module = is_module.then_some(How {
            is_certain: true,
            runs: true,
        });
        ways.chain(module).reduce(|how, other| How {
            is_certain: how.is_certain || other.is_certain,
            runs: how.runs || other.runs,
        })
    }
}

fn links<'a>(tree: &Tree, tracked: &'a [File]) -> Vec<(&'a File, String)> {
    let paths = tracked
        .iter()
        .map(|file| (file, tree.root.join(&file.path)));
    let links = paths.filter(|(_, path)| path.is_symlink());
    links
        .filter_map(|(link, path)| Some((link, tree.real_name(&path)?)))
        .collect()
}

impl Taken {
    /// The path's last part. dod compares no folder, since a macro's caller decides where a path
    /// starts.
    fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    fn may_be(&self, file: &str) -> bool {
        // macOS finds a file by its name in any capitals.
        let file = file.rsplit('/').next().unwrap_or(file).to_lowercase();
        let name = self.name().to_lowercase();
        match name.rsplit_once(ANY) {
            Some((_, end)) => file.ends_with(end),
            None => file == name,
        }
    }
}

/// What the manifests and the Rust files take in, and the files that these take in in turn.
fn all(tracked: &[File], mut read: impl FnMut(&str) -> String) -> Vec<Taken> {
    let is_manifest = |file: &&File| Path::new(&file.path).ends_with(MANIFEST);
    let manifests = tracked.iter().filter(is_manifest);
    let mut found: Vec<Taken> = manifests
        .flat_map(|file| of_manifest(&read(&file.path)))
        .collect();
    let rust = languages::only(Language::Rust, tracked);
    let mut texts: Vec<String> = rust.iter().map(|name| read(name)).collect();
    let others = tracked.iter().map(|file| &file.path);
    let mut others: Vec<&String> = others.filter(|name| !rust.contains(name)).collect();
    loop {
        // Another file may give `include!` the name that a call uses.
        let words = include_words(&texts);
        let calls: Vec<Taken> = texts
            .iter()
            .flat_map(|text| of_rust(text, &words))
            .collect();
        let is_taken = |name: &&String| {
            let mut every = found.iter().chain(&calls);
            every.any(|taken| taken.may_be(name))
        };
        let (more, left): (Vec<_>, Vec<_>) = others.into_iter().partition(is_taken);
        if more.is_empty() {
            found.extend(calls);
            return found;
        }
        texts.extend(more.into_iter().map(|name| read(name)));
        others = left;
    }
}

/// The paths that a manifest gives its targets and its build script.
fn of_manifest(text: &str) -> Vec<Taken> {
    fn paths(value: &Value, found: &mut Vec<Taken>) {
        match value {
            Value::Table(fields) => fields.iter().for_each(|(name, value)| match value {
                Value::String(path) if name == "path" => found.push(Taken {
                    path: path.clone(),
                    runs: true,
                }),
                value => paths(value, found),
            }),
            Value::Array(values) => values.iter().for_each(|value| paths(value, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    // One that cannot be read builds nothing.
    if let Ok(manifest) = toml_text::table(text) {
        let package = manifest.get("package").or_else(|| manifest.get("project"));
        let script = package.and_then(|package| package.get("build")?.as_str());
        found.extend(script.map(|path| Taken {
            path: path.into(),
            runs: true,
        }));
        paths(&Value::Table(manifest), &mut found);
    }
    found
}

/// `include` and each name that an import gives it, as in `use std::include as take`.
fn include_words(texts: &[String]) -> Vec<String> {
    fn others(tokens: &[TokenTree], name: &str, found: &mut Vec<String>) {
        for (at, token) in tokens.iter().enumerate() {
            match (token, tokens.get(at + 1..at + 3)) {
                (TokenTree::Ident(word), Some([between, TokenTree::Ident(other)]))
                    if bare(word) == name && is_word(between, "as") =>
                {
                    found.push(bare(other));
                }
                (TokenTree::Group(group), _) => others(&listed(group), name, found),
                _ => {}
            }
        }
    }
    let mut words = vec![String::from("include")];
    let mut at = 0;
    while let Some(word) = words.get(at).cloned() {
        let renames = format!("{word} as ");
        let mut found = Vec::new();
        for text in texts.iter().filter(|text| text.contains(&renames)) {
            others(&tokens(text), &word, &mut found);
        }
        found.retain(|word| !words.contains(word));
        found.dedup();
        words.extend(found);
        at += 1;
    }
    words
}

/// None for a file that is no Rust. The compiler refuses it by itself.
fn tokens(text: &str) -> Vec<TokenTree> {
    let tokens = rust_lines::tokens(text).unwrap_or_default();
    tokens.into_iter().collect()
}

/// What a source of Rust takes in, where `words` are the names that it knows `include!` by.
fn of_rust(text: &str, words: &[String]) -> Vec<Taken> {
    let mut found = Vec::new();
    // Reading the tokens takes far longer than this.
    if words.iter().any(|word| text.contains(word.as_str())) || text.contains("path") {
        let tokens = tokens(text);
        let modules = rust_attributes::all(&tokens).into_iter();
        let modules = modules.filter(|one| one.path == "path");
        found.extend(modules.filter_map(|one| {
            Some(Taken {
                path: known(one.value()?),
                runs: true,
            })
        }));
        calls(&tokens, words, true, &mut found);
    }
    found
}

/// Finds each `include!` in the tokens. `runs` says whether what stands there may run.
fn calls(tokens: &[TokenTree], words: &[String], runs: bool, found: &mut Vec<Taken>) {
    let mut here = runs;
    for (at, token) in tokens.iter().enumerate() {
        let before = &tokens[..at];
        match token {
            TokenTree::Group(group) => {
                let given = listed(group);
                match before {
                    [.., TokenTree::Ident(name), sign] if is_sign(sign, '!') => {
                        if words.contains(&bare(name)) {
                            found.push(Taken {
                                path: known(&given),
                                runs: here,
                            });
                        } else {
                            // A macro may put a static that it is given into a function.
                            calls(&given, words, true, found);
                        }
                    }
                    _ => calls(&given, words, here, found),
                }
            }
            sign if is_sign(sign, ';') => here = runs,
            sign if is_sign(sign, '=') && is_static(before) => here = false,
            // What a closure or a function holds runs once something calls it.
            sign if is_sign(sign, '|') || is_word(sign, "fn") => here = true,
            _ => {}
        }
    }
}

/// Whether the tokens end with the name and the type of a static or a constant, whose value the
/// compiler works out.
fn is_static(before: &[TokenTree]) -> bool {
    let start = before.iter().rposition(|token| is_sign(token, ';'));
    let here = &before[start.map_or(0, |at| at + 1)..];
    here.windows(3).enumerate().any(|(at, three)| {
        let [word, name, next] = three else {
            return false;
        };
        let is_named = is_sign(next, ':') || is_word(name, "mut");
        // As in `fn all<const N: usize, I: Iterator<Item = u8>>`.
        let is_parameter = at > 0 && (is_sign(&here[at - 1], '<') || is_sign(&here[at - 1], ','));
        (is_word(word, "static") || is_word(word, "const")) && is_named && !is_parameter
    })
}

/// The text that an argument of `include!` makes, with `ANY` for what the source does not say.
fn known(given: &[TokenTree]) -> String {
    let given = match given {
        [one @ .., comma] if is_sign(comma, ',') => one,
        one => one,
    };
    match given {
        [TokenTree::Literal(text)] => literal(text),
        [TokenTree::Ident(word)] if word == "true" || word == "false" => word.to_string(),
        [.., word, sign, TokenTree::Group(parts)]
            if is_word(word, "concat") && is_sign(sign, '!') =>
        {
            let parts = listed(parts);
            let parts = parts.split(|token| is_sign(token, ','));
            parts.filter(|part| !part.is_empty()).map(known).collect()
        }
        _ => ANY.into(),
    }
}

fn literal(text: &proc_macro2::Literal) -> String {
    match syn::Lit::new(text.clone()) {
        syn::Lit::Str(text) => text.value(),
        syn::Lit::Char(one) => one.value().into(),
        syn::Lit::Int(number) => number.base10_digits().into(),
        _ => ANY.into(),
    }
}
