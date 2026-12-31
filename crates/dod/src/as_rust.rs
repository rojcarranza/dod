//! Finds the files that a build takes in as Rust whatever they are called: by `include!`, by a
//! module's `path`, by the manifest or behind a link. A change could otherwise keep its code from the
//! rules that judge Rust.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use dod_core::{File, Language};
use proc_macro2::TokenTree;
use toml::Value;

use crate::rust_attributes::{self, bare, is_sign, is_word, listed};
use crate::sides::Tree;
use crate::{languages, rust_lines, toml_text};

/// How a build takes in a file.
#[derive(Clone, Copy)]
pub struct How {
    /// Whether what it holds may run, and is not the value of a static alone.
    pub runs: bool,
    /// Whether it reads as Rust. dod compares no folder, so a document may share the name of the file
    /// that is meant.
    pub is_rust: bool,
    /// Whether the same holds with no link that leads to it.
    pub is_by_own_name: bool,
}

/// A name that code takes a file in by.
struct Taken {
    /// The path as far as it is known, with `ANY` for each part that is not.
    path: String,
    runs: bool,
}

const ANY: char = '\0';
pub const MANIFEST: &str = "Cargo.toml";

/// Each tracked file that a build takes in. One whose whole name dod does not know, since a macro's
/// caller or the build gives a part of it, is there only when it reads as Rust.
pub fn find(tree: &Tree) -> BTreeMap<String, How> {
    let tracked = languages::read(&tree.root, &tree.tracked);
    let taken = all(tree, &tracked);
    let links = links(tree, &tracked);
    let mut found = BTreeMap::new();
    for file in &tracked {
        let leads_here = links.iter().filter(|(_, end)| *end == file.path);
        let leads_here: Vec<&File> = leads_here.map(|(link, _)| *link).collect();
        let by = |names: &[&str]| -> Vec<&Taken> {
            let is_one = |taken: &&Taken| names.iter().any(|name| taken.may_be(name));
            taken.iter().filter(is_one).collect()
        };
        let own = by(&[&file.path]);
        let links: Vec<&str> = leads_here.iter().map(|link| link.path.as_str()).collect();
        let over_links = by(&links);
        // The compiler opens a link by its own name, so it finds a module there.
        let is_module = leads_here.iter().any(|link| Language::Rust.holds(link));
        if own.is_empty() && over_links.is_empty() && !is_module {
            continue;
        }
        let is_known = |ways: &[&Taken]| ways.iter().any(|taken| taken.is_whole());
        let is_certain = is_module || is_known(&own) || is_known(&over_links);
        let text = std::fs::read_to_string(tree.root.join(&file.path));
        let reads = |is_certain: bool| {
            let text = text.as_ref();
            text.is_ok_and(|text| rust_lines::is_rust(text, !is_certain))
        };
        let how = How {
            runs: is_module || own.iter().chain(&over_links).any(|taken| taken.runs),
            is_rust: reads(is_certain),
            is_by_own_name: !own.is_empty() && reads(is_known(&own)),
        };
        if is_certain || how.is_rust || Language::Rust.holds(file) {
            found.insert(file.path.clone(), how);
        }
    }
    found
}

/// Each tracked link, with the name of the file that it leads to in the end.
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
    fn is_whole(&self) -> bool {
        !self.name().contains(ANY)
    }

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
fn all(tree: &Tree, tracked: &[File]) -> Vec<Taken> {
    // A byte that is no text may stand in a comment, and hides nothing that the file takes in.
    let read = |name: &str| {
        let text = std::fs::read(tree.root.join(name)).unwrap_or_default();
        String::from_utf8_lossy(&text).into_owned()
    };
    let is_manifest = |file: &&File| Path::new(&file.path).ends_with(MANIFEST);
    let manifests = tracked.iter().filter(is_manifest);
    let mut found: Vec<Taken> = manifests
        .flat_map(|file| of_manifest(&read(&file.path)))
        .collect();
    let rust = languages::only(Language::Rust, tracked);
    let mut texts: Vec<String> = rust.iter().map(|name| read(name)).collect();
    let rust: BTreeSet<&String> = rust.iter().collect();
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
