//! Reads which lines of a Rust file hold executable code: those of the statements in a function's
//! body. No `cfg`, attribute or comment takes one out, or a change could say that its own lines
//! need no test.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use proc_macro2::{Delimiter, Group, LineColumn, Span, TokenStream, TokenTree};
use quote::ToTokens;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, Stmt, Token};

/// A first and a last line.
pub type Range = (usize, usize);

#[derive(Default)]
pub struct Lines {
    /// For each line of code, the smallest statement around it.
    pub statements: BTreeMap<usize, Range>,
    /// Every line that holds more than a comment.
    pub written: BTreeSet<usize>,
    /// The functions with a test's attribute, by the names of their modules and their own.
    pub tests: Vec<(Vec<String>, Range)>,
    /// What each `macro_rules!` spans. Its lines are code only where a call puts them, and the
    /// compiler files them there.
    pub definitions: Vec<Range>,
}

pub fn read(text: &str) -> Result<Lines, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let is_script = |rest: &str| !rest.trim_start().starts_with('[');
    let code = match text.strip_prefix("#!") {
        Some(rest) if is_script(rest) => &text[text.find('\n').unwrap_or(text.len())..],
        _ => text,
    };
    let refused = |line: LineColumn, why: String| format!("line {}: {why}", line.line);
    let tokens: TokenStream = code
        .parse()
        .map_err(|why: proc_macro2::LexError| refused(why.span().start(), why.to_string()))?;

    let mut reader = Reader::default();
    match syn::parse2(tokens.clone()) {
        Ok(file) => reader.visit_file(&file),
        // What `include!` takes in may be no item. A table of values may stand in a static, which
        // runs nothing. Anything else may stand in a function.
        Err(why) => {
            let statements = Block::parse_within
                .parse2(tokens.clone())
                .map_err(|_| refused(why.span().start(), why.to_string()))?;
            let is_table = matches!(&*statements, [Stmt::Expr(one, None)] if is_plain(one));
            reader.within(!is_table, |reader| {
                statements.iter().for_each(|one| reader.visit_stmt(one));
            });
        }
    }
    let mut words = Vec::new();
    let mut lines = Lines {
        tests: reader.tests,
        definitions: reader.definitions,
        ..Lines::default()
    };
    written(tokens, &mut lines.written, &mut words);
    lines.statements = statements(&words, reader.parts);
    Ok(lines)
}

/// Every line that a token stands on but for a comment's, and the tokens that say something:
/// all but the brackets, `,`, `;` and what stands in an attribute.
fn written(tokens: TokenStream, lines: &mut BTreeSet<usize>, words: &mut Vec<Span>) {
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        let first = token.span();
        if is_punct(&token, '#') {
            let inner = tokens.next_if(|next| is_punct(next, '!'));
            if let Some(TokenTree::Group(group)) = tokens.next_if(is_bracketed) {
                // A doc comment reads as an attribute whose every token spans all of it.
                if group.span().start() != first.start() {
                    lines.extend(over(first));
                    lines.extend(over(group.span()));
                }
                continue;
            }
            lines.extend(inner.iter().flat_map(|mark| over(mark.span())));
        }
        match token {
            TokenTree::Group(group) => {
                lines.extend(over(group.span_open()));
                lines.extend(over(group.span_close()));
                written(group.stream(), lines, words);
            }
            _ => {
                lines.extend(over(first));
                if !is_punct(&token, ',') && !is_punct(&token, ';') {
                    words.push(first);
                }
            }
        }
    }
}

/// Whether a value takes no step of its own to work out. A function it calls is code elsewhere.
fn is_plain(value: &Expr) -> bool {
    match value {
        Expr::Lit(_) | Expr::Path(_) => true,
        Expr::Array(array) => array.elems.iter().all(is_plain),
        Expr::Tuple(tuple) => tuple.elems.iter().all(is_plain),
        Expr::Call(call) => is_plain(&call.func) && call.args.iter().all(is_plain),
        Expr::Struct(one) => one.fields.iter().all(|field| is_plain(&field.expr)),
        Expr::Reference(to) => is_plain(&to.expr),
        Expr::Unary(of) => is_plain(&of.expr),
        _ => false,
    }
}

fn over(span: Span) -> std::ops::RangeInclusive<usize> {
    span.start().line..=span.end().line
}

fn is_punct(token: &TokenTree, sign: char) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == sign)
}

fn is_bracketed(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Group(group) if group.delimiter() == Delimiter::Bracket)
}

/// A part of the file. The smallest one around a token says whether that is code.
struct Part {
    start: LineColumn,
    end: LineColumn,
    is_code: bool,
}

/// The smallest statement around each line of code. `parts` stand beside or within each other.
fn statements(words: &[Span], mut parts: Vec<Part>) -> BTreeMap<usize, Range> {
    // Parts that span the same keep the order they were found in, the outer one first.
    parts.sort_by_key(|part| (part.start, Reverse(part.end)));
    let mut parts = parts.into_iter().peekable();
    let mut around: Vec<Part> = Vec::new();
    let mut lines: BTreeMap<usize, Range> = BTreeMap::new();
    for word in words {
        let at = word.start();
        while let Some(part) = parts.next_if(|part| part.start <= at) {
            around.retain(|outer| outer.end > part.start);
            around.push(part);
        }
        around.retain(|part| part.end > at);
        let Some(part) = around.last().filter(|part| part.is_code) else {
            continue;
        };
        let range = (part.start.line, part.end.line);
        for line in over(*word) {
            let known = lines.entry(line).or_insert(range);
            if range.1 - range.0 < known.1 - known.0 {
                *known = range;
            }
        }
    }
    lines
}

#[derive(Default)]
struct Reader {
    parts: Vec<Part>,
    tests: Vec<(Vec<String>, Range)>,
    definitions: Vec<Range>,
    modules: Vec<String>,
    /// Whether what is read runs, and not the compiler alone reads it.
    runs: bool,
}

impl Reader {
    fn part(&mut self, span: Span, is_code: bool) {
        self.parts.push(Part {
            start: span.start(),
            end: span.end(),
            is_code,
        });
    }

    fn within(&mut self, runs: bool, read: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.runs, runs);
        read(self);
        self.runs = outer;
    }

    fn function<'t>(
        &mut self,
        name: &proc_macro2::Ident,
        attributes: impl IntoIterator<Item = &'t TokenStream>,
        body: Span,
    ) {
        // Such as `test`, `tokio::test`, `rstest` or `test_case(1)`.
        let is_test = |attribute: &TokenStream| {
            let path = attribute.clone().into_iter();
            let path = path.take_while(|t| matches!(t, TokenTree::Ident(_)) || is_punct(t, ':'));
            let named = path.filter(|token| matches!(token, TokenTree::Ident(_)));
            named.last().is_some_and(|n| n.to_string().contains("test"))
        };
        if attributes.into_iter().any(is_test) {
            let mut path = self.modules.clone();
            path.push(name.to_string());
            let lines = (name.span().start().line, body.end().line);
            self.tests.push((path, lines));
        }
    }

    /// What a macro is given. A macro may throw any of it away, so it is read as it stands.
    fn given(&mut self, tokens: &TokenStream) {
        if self.runs {
            let values = Punctuated::<Expr, Token![,]>::parse_terminated;
            if let Ok(values) = values.parse2(tokens.clone()) {
                return values.iter().for_each(|value| self.visit_expr(value));
            }
            if let Ok(statements) = Block::parse_within.parse2(tokens.clone()) {
                return statements.iter().for_each(|one| self.visit_stmt(one));
            }
        }
        self.scan(tokens);
    }

    /// Finds the functions and the blocks among tokens that are no Rust as they stand.
    fn scan(&mut self, tokens: &TokenStream) {
        const MODIFIERS: [&str; 6] = ["pub", "async", "unsafe", "const", "extern", "default"];
        let tokens: Vec<TokenTree> = tokens.clone().into_iter().collect();
        let mut attributes: Vec<TokenStream> = Vec::new();
        let mut at = 0;
        while at < tokens.len() {
            let before = at.checked_sub(1).map(|before| &tokens[before]);
            match (&tokens[at], tokens.get(at + 1)) {
                (hash, Some(TokenTree::Group(group)))
                    if is_punct(hash, '#') && is_bracketed(&tokens[at + 1]) =>
                {
                    attributes.push(group.stream());
                    at += 1;
                }
                (TokenTree::Ident(word), Some(TokenTree::Ident(name))) if word == "fn" => {
                    let rest = tokens[at..].iter();
                    let mut signature = rest.take_while(|token| !is_punct(token, ';'));
                    let body = signature.position(is_braced);
                    if let Some(TokenTree::Group(body)) = body.map(|to| &tokens[at + to]) {
                        self.function(name, &attributes, body.span());
                        self.within(true, |reader| reader.body(body));
                    }
                    attributes.clear();
                    at += body.unwrap_or(1);
                }
                (TokenTree::Ident(word), _) if MODIFIERS.contains(&&*word.to_string()) => {}
                // Of `pub(crate)`.
                (TokenTree::Group(group), _) if group.delimiter() == Delimiter::Parenthesis => {
                    self.scan(&group.stream());
                }
                (TokenTree::Group(group), _) => {
                    attributes.clear();
                    if self.runs && group.delimiter() == Delimiter::Brace && !is_type(before) {
                        self.block(group);
                    } else {
                        self.scan(&group.stream());
                    }
                }
                _ => attributes.clear(),
            }
            at += 1;
        }
    }

    fn body(&mut self, group: &Group) {
        if !self.block(group) {
            self.part(group.span(), true);
        }
    }

    /// Whether the braces hold statements. What does not read as those is looked through.
    fn block(&mut self, group: &Group) -> bool {
        match syn::parse2::<Block>(TokenTree::from(group.clone()).into()) {
            Ok(block) => {
                self.visit_block(&block);
                true
            }
            Err(_) => {
                self.scan(&group.stream());
                false
            }
        }
    }

    /// The elements of a list that carry an attribute, each of which a `cfg` may leave out alone.
    fn elements<'e>(&mut self, elements: impl IntoIterator<Item = &'e Expr>) {
        for element in elements {
            let first = element.to_token_stream().into_iter().next();
            if self.runs && first.is_some_and(|token| is_punct(&token, '#')) {
                self.part(element.span(), true);
            }
        }
    }
}

fn is_braced(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Group(group) if group.delimiter() == Delimiter::Brace)
}

/// Whether braces after this token hold the fields of a value, such as `Point { x, y }`.
fn is_type(token: Option<&TokenTree>) -> bool {
    let word = match token {
        Some(TokenTree::Ident(word)) => word.to_string(),
        _ => return false,
    };
    word.starts_with(char::is_uppercase)
}

fn attributes(attributes: &[syn::Attribute]) -> Vec<TokenStream> {
    let attributes = attributes.iter();
    attributes.map(|one| one.meta.to_token_stream()).collect()
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        self.within(false, |reader| match item {
            // Syntax that only a nightly compiler takes.
            syn::Item::Verbatim(tokens) => reader.scan(tokens),
            _ => visit::visit_item(reader, item),
        });
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        match item {
            syn::ImplItem::Verbatim(tokens) => self.scan(tokens),
            _ => visit::visit_impl_item(self, item),
        }
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        match item {
            syn::TraitItem::Verbatim(tokens) => self.scan(tokens),
            _ => visit::visit_trait_item(self, item),
        }
    }

    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        self.modules.push(module.ident.to_string());
        visit::visit_item_mod(self, module);
        self.modules.pop();
    }

    fn visit_item_fn(&mut self, function: &'ast syn::ItemFn) {
        let attributes = attributes(&function.attrs);
        self.function(&function.sig.ident, &attributes, function.block.span());
        self.within(true, |reader| reader.visit_block(&function.block));
    }

    fn visit_impl_item_fn(&mut self, function: &'ast syn::ImplItemFn) {
        self.within(true, |reader| reader.visit_block(&function.block));
    }

    fn visit_trait_item_fn(&mut self, function: &'ast syn::TraitItemFn) {
        if let Some(block) = &function.default {
            self.within(true, |reader| reader.visit_block(block));
        }
    }

    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        if item.mac.path.is_ident("macro_rules") {
            self.part(item.span(), false);
            let lines = over(item.span());
            self.definitions.push((*lines.start(), *lines.end()));
        } else {
            self.given(&item.mac.tokens);
        }
    }

    fn visit_macro(&mut self, call: &'ast syn::Macro) {
        self.given(&call.tokens);
    }

    fn visit_stmt(&mut self, statement: &'ast Stmt) {
        if self.runs {
            // The compiler gives neither an item nor a variable with no value a place to count.
            let is_code = match statement {
                Stmt::Item(_) => false,
                Stmt::Local(local) => local.init.is_some(),
                _ => true,
            };
            self.part(statement.span(), is_code);
        }
        visit::visit_stmt(self, statement);
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        if self.runs {
            self.part(arm.span(), true);
        }
        visit::visit_arm(self, arm);
    }

    fn visit_expr_closure(&mut self, closure: &'ast syn::ExprClosure) {
        // One in a static runs whenever something calls it.
        if !self.runs {
            self.part(closure.body.span(), true);
        }
        self.within(true, |reader| reader.visit_expr(&closure.body));
    }

    fn visit_expr_const(&mut self, block: &'ast syn::ExprConst) {
        self.part(block.span(), false);
        self.within(false, |reader| visit::visit_expr_const(reader, block));
    }

    fn visit_type(&mut self, one: &'ast syn::Type) {
        self.within(false, |reader| visit::visit_type(reader, one));
    }

    fn visit_generic_argument(&mut self, argument: &'ast syn::GenericArgument) {
        self.within(false, |reader| {
            visit::visit_generic_argument(reader, argument)
        });
    }

    fn visit_field_value(&mut self, field: &'ast syn::FieldValue) {
        if self.runs && !field.attrs.is_empty() {
            self.part(field.span(), true);
        }
        visit::visit_field_value(self, field);
    }

    fn visit_expr_array(&mut self, array: &'ast syn::ExprArray) {
        self.elements(&array.elems);
        visit::visit_expr_array(self, array);
    }

    fn visit_expr_tuple(&mut self, tuple: &'ast syn::ExprTuple) {
        self.elements(&tuple.elems);
        visit::visit_expr_tuple(self, tuple);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        self.elements(&call.args);
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        self.elements(&call.args);
        visit::visit_expr_method_call(self, call);
    }
}
