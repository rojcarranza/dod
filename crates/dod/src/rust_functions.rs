//! The lint rule's limit on the length of a Rust function, counted from the source. clippy counts
//! too, but takes a `/*` in a text for the start of a comment, and measures no closure that stands
//! outside every function. What it misses is found here under the name of its own lint, so that a
//! function which was too long on main pairs with itself whoever counted it there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use dod_core::Finding;
use proc_macro2::{Delimiter, LineColumn, TokenStream, TokenTree};
use quote::ToTokens;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Block, Expr, Token};

use crate::cargo::only_rust;
use crate::lint::Found;
use crate::rust_attributes::{self, Attribute, Truth, is_group, is_sign, is_word};
use crate::rust_lines;
use crate::settings::{FUNCTION_LINES, within};
use crate::sides::Tree;

const LINT: &str = "clippy::too_many_lines";

/// Adds each function that is too long and that clippy did not find in the files it read.
pub fn add_to(found: &mut Vec<Found>, tree: &Tree, read: &BTreeSet<String>) {
    let mut files = BTreeMap::new();
    for name in only_rust(read.iter().cloned()) {
        let text = std::fs::read(tree.root.join(&name)).unwrap_or_default();
        let text = String::from_utf8_lossy(&text).into_owned();
        // What the compiler takes and this does not is left to clippy's count.
        if let Ok(tokens) = rust_lines::tokens(&text) {
            files.insert(name, Source::read(&tokens, text));
        }
    }
    let allowed = allowed(&files);
    for (name, source) in &files {
        let limit = limit(&tree.root, name);
        let is_allowed = |function: &&Function| {
            let around = allowed.contains(name.as_str());
            function.is_allowed.unwrap_or(around)
        };
        let known = |function: &&Function| {
            let known = |one: &Found| {
                let is_there = (function.first..=function.at.line).contains(&one.at);
                one.finding.check == LINT && one.finding.file == *name && is_there
            };
            found.iter().any(known)
        };
        let functions = source.functions.iter();
        let functions = functions.filter(|one| one.lines > limit && !is_allowed(one));
        let more = functions.filter(|one| !known(one));
        let more: Vec<Found> = more
            .map(|one| one.found(name, &source.text, limit))
            .collect();
        found.extend(more);
    }
    found.sort_by_cached_key(|one| {
        let Finding { check, file, .. } = &one.finding;
        (file.clone(), one.at, check.clone())
    });
}

struct Function {
    what: &'static str,
    /// Its first line with its attributes, where clippy may place one that a macro wrote anew.
    first: usize,
    at: LineColumn,
    lines: usize,
    /// What the nearest attribute around it says of the lint. `None` leaves it to the file's module.
    is_allowed: Option<bool>,
}

impl Function {
    fn found(&self, name: &str, text: &str, limit: usize) -> Found {
        let Self {
            what, at, lines, ..
        } = self;
        let line = text.lines().nth(at.line - 1).unwrap_or_default().trim();
        let words = format!("this {what} has too many lines ({lines}/{limit}), as dod counts them");
        Found {
            finding: Finding {
                check: LINT.into(),
                file: name.into(),
                line: line.into(),
            },
            is_named: true,
            at: at.line,
            column: Some(at.column + 1),
            code: format!("{} | {line}", at.line),
            shown: format!("{name}:{}: {LINT}: {words}\n    {line}\n", at.line),
            words,
        }
    }
}

/// A module that a file names and does not hold.
struct Module {
    /// The names of the modules around it, and its own or the path that is given for it.
    path: String,
    is_path_given: bool,
    is_allowed: Option<bool>,
}

struct Source {
    text: String,
    functions: Vec<Function>,
    modules: Vec<Module>,
}

impl Source {
    fn read(tokens: &TokenStream, text: String) -> Self {
        let mut reader = Reader {
            blank: (1..)
                .zip(text.lines())
                .filter(|(_, line)| line.trim().is_empty())
                .map(|(at, _)| at)
                .collect(),
            ..Reader::default()
        };
        reader.given(tokens);
        Self {
            text,
            functions: reader.functions,
            modules: reader.modules,
        }
    }
}

/// The files where every module that takes them in allows the lint. rustc hands a level down from a
/// module to the file that holds it.
fn allowed(files: &BTreeMap<String, Source>) -> BTreeSet<&str> {
    // rustc names the file of `#[path = "../one.rs"]` as `src/../one.rs`.
    let plain = files.keys().map(|name| (within("", name), name.as_str()));
    let plain: BTreeMap<String, &str> = plain.collect();
    let mut takes_in: BTreeMap<&str, Vec<(&str, Option<bool>)>> = BTreeMap::new();
    for (name, source) in files {
        for module in &source.modules {
            if let Some(file) = module.file(name, &plain) {
                let around = (name.as_str(), module.is_allowed);
                takes_in.entry(file).or_default().push(around);
            }
        }
    }
    let mut allowed = BTreeSet::new();
    loop {
        let is_known =
            |(name, level): &(&str, Option<bool>)| level.unwrap_or_else(|| allowed.contains(name));
        let more = takes_in
            .iter()
            .filter(|(file, around)| !allowed.contains(*file) && around.iter().all(is_known));
        let more: Vec<&str> = more.map(|(file, _)| *file).collect();
        if more.is_empty() {
            return allowed;
        }
        allowed.extend(more);
    }
}

impl Module {
    fn file<'f>(&self, by: &str, files: &BTreeMap<String, &'f str>) -> Option<&'f str> {
        let (folder, file) = by.rsplit_once('/').unwrap_or(("", by));
        let stem = file.strip_suffix(".rs").unwrap_or(file);
        let path = &self.path;
        let beside = |folder: &str| {
            let names = [format!("{path}.rs"), format!("{path}/mod.rs")];
            names.map(|name| within(folder, &name))
        };
        let names = if self.is_path_given {
            vec![within(folder, path)]
        } else {
            // The file of a target, such as `tests/one.rs`, looks beside itself as `mod.rs` does.
            [beside(&within(folder, stem)), beside(folder)].concat()
        };
        names.iter().find_map(|name| files.get(name).copied())
    }
}

/// The limit that clippy takes for a file: that of the nearest `clippy.toml` from its package up.
fn limit(root: &Path, name: &str) -> usize {
    let file = root.join(name);
    let folders = file.ancestors().skip(1);
    let folders: Vec<&Path> = folders.take_while(|one| one.starts_with(root)).collect();
    let is_package = |folder: &&Path| folder.join("Cargo.toml").is_file();
    let package = folders.iter().position(is_package).unwrap_or(0);
    let mut settings = folders[package..].iter().flat_map(|folder| {
        let names = [".clippy.toml", "clippy.toml"];
        names.map(|name| folder.join(name))
    });
    let set = settings.find(|file| file.is_file()).and_then(|file| {
        let table: toml::Table = std::fs::read_to_string(file).ok()?.parse().ok()?;
        let mut keys = table.iter();
        let (_, lines) =
            keys.find(|(key, _)| key.replace('_', "-") == "too-many-lines-threshold")?;
        lines.as_integer()
    });
    usize::try_from(set.unwrap_or(FUNCTION_LINES)).unwrap_or_default()
}

/// What these attributes say of the lint, where the last one counts.
fn level(attributes: &[Attribute]) -> Option<bool> {
    let names_it = |one: &&Attribute| {
        let lints = one.lints();
        let groups = [LINT, "clippy::pedantic", "warnings"];
        one.is_built() && lints.iter().any(|lint| groups.contains(&lint.as_str()))
    };
    // One that a `cfg` may leave out has allowed it for a build that nobody looked at. Exceptions
    // asks for a mark on every one that allows.
    let is_sure = |one: &Attribute| matches!(one.under, None | Some((_, Truth::Always)));
    let levels = attributes.iter().filter(names_it);
    let mut levels = levels.filter_map(|one| match one.path.as_str() {
        "allow" | "expect" => Some(true),
        "warn" | "deny" | "forbid" if is_sure(one) => Some(false),
        _ => None,
    });
    levels.next_back()
}

/// The attributes at the start of the tokens, and the place after them.
fn attributes(tokens: &[TokenTree]) -> (Vec<Attribute>, usize) {
    let mut all = Vec::new();
    let mut at = 0;
    while let Some((more, next)) = rust_attributes::at(tokens, at) {
        all.extend(more);
        at = next;
    }
    (all, at)
}

#[derive(Default)]
struct Reader {
    blank: BTreeSet<usize>,
    functions: Vec<Function>,
    modules: Vec<Module>,
    /// The names of the modules around what is read.
    around: Vec<String>,
    is_allowed: Option<bool>,
    /// Whether a function or a closure that is measured holds what is read.
    is_held: bool,
}

impl Reader {
    fn under(&mut self, attributes: &[syn::Attribute], read: impl FnOnce(&mut Self)) {
        let tokens = attributes.iter().flat_map(ToTokens::to_token_stream);
        let (all, _) = self::attributes(&tokens.collect::<Vec<_>>());
        let outer = self.is_allowed;
        self.is_allowed = level(&all).or(outer);
        read(self);
        self.is_allowed = outer;
    }

    fn held(&mut self, read: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.is_held, true);
        read(self);
        self.is_held = outer;
    }

    /// Notes a function or a closure, whose tokens these are. `body` has no braces of its own.
    fn measure(&mut self, what: &'static str, tokens: TokenStream, body: TokenStream) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        let (_, start) = attributes(&tokens);
        let Some(at) = tokens.get(start).map(|token| token.span().start()) else {
            return;
        };
        let lines = rust_lines::written_on(body);
        self.functions.push(Function {
            what,
            first: tokens[0].span().start().line,
            at,
            lines: lines.difference(&self.blank).count(),
            is_allowed: self.is_allowed,
        });
    }

    fn function(&mut self, tokens: TokenStream, attributes: &[syn::Attribute], body: &Block) {
        self.under(attributes, |reader| {
            reader.measure("function", tokens, held_by(body));
            reader.held(|reader| reader.visit_block(body));
        });
    }

    /// Reads a file, or what a macro is given, which may be no Rust as it stands.
    fn given(&mut self, tokens: &TokenStream) {
        if let Ok(file) = syn::parse2::<syn::File>(tokens.clone()) {
            return self.visit_file(&file);
        }
        if let Ok(statements) = Block::parse_within.parse2(tokens.clone()) {
            return statements.iter().for_each(|one| self.visit_stmt(one));
        }
        let values = Punctuated::<Expr, Token![,]>::parse_terminated;
        match values.parse2(tokens.clone()) {
            Ok(values) => values.iter().for_each(|value| self.visit_expr(value)),
            Err(_) => self.scan(tokens),
        }
    }

    /// Finds the functions among tokens that are no Rust as they stand.
    fn scan(&mut self, tokens: &TokenStream) {
        let tokens: Vec<TokenTree> = tokens.clone().into_iter().collect();
        let mut found = Vec::new();
        let mut place = 0;
        while place < tokens.len() {
            if let Some((more, next)) = rust_attributes::at(&tokens, place) {
                found.extend(more);
                place = next;
                continue;
            }
            let rest = &tokens[place..];
            place += 1;
            let is_end =
                |token: &TokenTree| is_sign(token, ';') || is_group(token, Delimiter::Brace);
            let is_named = matches!(rest, [word, TokenTree::Ident(_), ..] if is_word(word, "fn"));
            let end = rest.iter().position(is_end).filter(|_| is_named);
            if let Some(end) = end {
                if let TokenTree::Group(body) = &rest[end] {
                    let outer = self.is_allowed;
                    self.is_allowed = level(&found).or(outer);
                    let whole = rest[..=end].iter().cloned().collect();
                    self.measure("function", whole, body.stream());
                    self.held(|reader| reader.given(&body.stream()));
                    self.is_allowed = outer;
                }
                place += end;
                found.clear();
            } else if let TokenTree::Group(group) = &rest[0] {
                self.scan(&group.stream());
                // `pub(crate)` stands between an attribute and its `fn`.
                if group.delimiter() != Delimiter::Parenthesis {
                    found.clear();
                }
            } else if is_sign(&rest[0], ';') {
                found.clear();
            }
        }
    }
}

/// What stands within the braces of a block.
fn held_by(block: &Block) -> TokenStream {
    let statements = block.stmts.iter();
    statements.flat_map(ToTokens::to_token_stream).collect()
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_file(&mut self, file: &'ast syn::File) {
        self.under(&file.attrs, |reader| visit::visit_file(reader, file));
    }

    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        self.under(&module.attrs, |reader| {
            if module.content.is_some() {
                reader.around.push(module.ident.to_string());
                visit::visit_item_mod(reader, module);
                reader.around.pop();
                return;
            }
            let given = module.attrs.iter().find_map(|one| match &one.meta {
                syn::Meta::NameValue(pair) if pair.path.is_ident("path") => {
                    syn::parse2::<syn::LitStr>(pair.value.to_token_stream()).ok()
                }
                _ => None,
            });
            let given = given.map(|path| path.value());
            let name = module.ident.to_string();
            let name = name.trim_start_matches("r#");
            let around = reader.around.iter().map(String::as_str);
            let path: Vec<&str> = around.chain([given.as_deref().unwrap_or(name)]).collect();
            reader.modules.push(Module {
                path: path.join("/"),
                is_path_given: given.is_some(),
                is_allowed: reader.is_allowed,
            });
        });
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        self.under(&item.attrs, |reader| visit::visit_item_impl(reader, item));
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        self.under(&item.attrs, |reader| visit::visit_item_trait(reader, item));
    }

    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        self.under(&item.attrs, |reader| visit::visit_item_static(reader, item));
    }

    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        self.under(&item.attrs, |reader| visit::visit_item_const(reader, item));
    }

    fn visit_impl_item_const(&mut self, item: &'ast syn::ImplItemConst) {
        self.under(&item.attrs, |reader| {
            visit::visit_impl_item_const(reader, item);
        });
    }

    fn visit_trait_item_const(&mut self, item: &'ast syn::TraitItemConst) {
        self.under(&item.attrs, |reader| {
            visit::visit_trait_item_const(reader, item);
        });
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.function(item.to_token_stream(), &item.attrs, &item.block);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.function(item.to_token_stream(), &item.attrs, &item.block);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        if let Some(body) = &item.default {
            self.function(item.to_token_stream(), &item.attrs, body);
        }
    }

    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        // Its body is a pattern of code, and clippy measures what each call makes of it.
        if !item.mac.path.is_ident("macro_rules") {
            visit::visit_item_macro(self, item);
        }
    }

    fn visit_macro(&mut self, call: &'ast syn::Macro) {
        self.given(&call.tokens);
    }

    fn visit_expr_closure(&mut self, closure: &'ast syn::ExprClosure) {
        // One within a function counts as lines of that function, as clippy has it.
        if !self.is_held {
            let body = match &*closure.body {
                Expr::Block(body) if body.label.is_none() => held_by(&body.block),
                body => body.to_token_stream(),
            };
            self.measure("closure", closure.to_token_stream(), body);
        }
        self.held(|reader| visit::visit_expr_closure(reader, closure));
    }
}
