//! The attributes of a Rust source, and what a `cfg` says of every build of the tests.

use proc_macro2::{Delimiter, Group, TokenTree};

use crate::marks::Place;

/// Whether a `cfg` holds, whatever system or feature the tests are built for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Truth {
    Always,
    Never,
    Depends,
}

#[derive(Clone)]
pub struct Attribute {
    /// Its first line.
    pub at: usize,
    pub is_inner: bool,
    /// Its path, such as `clippy::msrv`.
    pub path: String,
    /// What follows the path, as in `= "reason"` or `(dead_code)`.
    rest: Vec<TokenTree>,
    /// The condition of the `cfg_attr` around it, and what that says.
    pub under: Option<(String, Truth)>,
}

impl Attribute {
    pub fn place(&self, on: String, lacks: Option<&'static str>) -> Place {
        let sign = if self.is_inner { "#!" } else { "#" };
        let gap = match self.rest.first() {
            None | Some(TokenTree::Group(_)) => "",
            Some(_) => " ",
        };
        Place {
            what: format!("{sign}[{}{gap}{}]", self.path, words(&self.rest)),
            at: self.at,
            on,
            lacks,
        }
    }

    /// Whether it is `= "..."` with a letter or a digit in it.
    pub fn has_reason(&self) -> bool {
        match &self.rest[..] {
            [equals, TokenTree::Literal(text)] if is_sign(equals, '=') => {
                let text = text.to_string();
                let text = text.trim_start_matches('r');
                text.contains(char::is_alphanumeric)
            }
            _ => false,
        }
    }

    /// The lints it names, without a `reason = "..."` beside them.
    pub fn lints(&self) -> Vec<String> {
        let inner = self.inner();
        let is_lint = |part: &&[TokenTree]| !part.iter().any(|token| is_sign(token, '='));
        parts(&inner).filter(is_lint).map(words).collect()
    }

    /// Whether one of the names stands in it, however deep.
    pub fn names(&self, names: &[&str]) -> bool {
        fn holds(tokens: &[TokenTree], names: &[&str]) -> bool {
            tokens.iter().any(|token| match token {
                TokenTree::Ident(word) => names.iter().any(|name| word == name),
                TokenTree::Group(group) => holds(&listed(group), names),
                _ => false,
            })
        }
        holds(&self.rest, names)
    }

    pub fn is_built(&self) -> bool {
        let under = self.under.as_ref();
        under.is_none_or(|(_, truth)| *truth != Truth::Never)
    }

    /// Such as `test`, `tokio::test`, `rstest` or `test_case(1)`.
    pub fn is_test(&self) -> bool {
        self.is_built() && self.name().contains("test")
    }

    /// Whether it is a `cfg` that no build fulfills, such as `cfg(any())`.
    pub fn is_never(&self) -> bool {
        self.path == "cfg" && truth(&self.inner()) == Truth::Never
    }

    /// Whether it is `cfg(test)`, alone or beside something else that has to hold.
    pub fn is_for_tests(&self) -> bool {
        fn asks(tokens: &[TokenTree]) -> bool {
            match tokens {
                [TokenTree::Ident(word)] => word == "test",
                [TokenTree::Ident(word), TokenTree::Group(group)] if word == "all" => {
                    parts(&listed(group)).any(asks)
                }
                _ => false,
            }
        }
        self.path == "cfg" && asks(&self.inner())
    }

    /// The last word of its path.
    pub fn name(&self) -> &str {
        self.path.rsplit("::").next().unwrap_or(&self.path)
    }

    /// What stands in its brackets.
    fn inner(&self) -> Vec<TokenTree> {
        match self.rest.first() {
            Some(TokenTree::Group(group)) => listed(group),
            _ => Vec::new(),
        }
    }
}

/// The attributes that start at a token, and the place after them. A `cfg_attr` stands for those it
/// holds. `None` where none starts.
pub fn at(tokens: &[TokenTree], at: usize) -> Option<(Vec<Attribute>, usize)> {
    if !is_sign(tokens.get(at)?, '#') {
        return None;
    }
    let is_inner = is_sign(tokens.get(at + 1)?, '!');
    let bracket = at + 1 + usize::from(is_inner);
    match tokens.get(bracket)? {
        TokenTree::Group(group) if group.delimiter() == Delimiter::Bracket => {
            let one = Attribute {
                at: tokens[at].span().start().line,
                is_inner,
                ..split(&listed(group))
            };
            Some((spread(one), bracket + 1))
        }
        _ => None,
    }
}

/// An attribute's path and what follows it.
fn split(tokens: &[TokenTree]) -> Attribute {
    // `#[unsafe(no_mangle)]` holds another one.
    if let [TokenTree::Ident(word), TokenTree::Group(group)] = tokens
        && word == "unsafe"
    {
        return split(&listed(group));
    }
    let is_path = |token: &TokenTree| matches!(token, TokenTree::Ident(_)) || is_sign(token, ':');
    let end = tokens.iter().take_while(|token| is_path(token)).count();
    Attribute {
        at: 0,
        is_inner: false,
        path: words(&tokens[..end]),
        rest: tokens[end..].to_vec(),
        under: None,
    }
}

fn spread(one: Attribute) -> Vec<Attribute> {
    if one.path != "cfg_attr" {
        return vec![one];
    }
    let inner = one.inner();
    let mut parts = parts(&inner);
    let when = parts.next().unwrap_or_default();
    let (said, holds) = (words(when), truth(when));
    let held = parts.flat_map(|part| spread(split(part)));
    held.map(|held| {
        let under = match held.under {
            Some((deeper, truth)) => (format!("{said} and {deeper}"), both(&[holds, truth])),
            None => (said.clone(), holds),
        };
        Attribute {
            at: one.at,
            is_inner: one.is_inner,
            under: Some(under),
            ..held
        }
    })
    .collect()
}

fn truth(tokens: &[TokenTree]) -> Truth {
    match tokens {
        [TokenTree::Ident(word)] if word == "true" || word == "test" => Truth::Always,
        [TokenTree::Ident(word)] if word == "false" => Truth::Never,
        [TokenTree::Ident(word), TokenTree::Group(group)] => {
            let each: Vec<Truth> = parts(&listed(group)).map(truth).collect();
            let turned = |each: &[Truth]| each.iter().map(|one| not(*one)).collect::<Vec<_>>();
            match word.to_string().as_str() {
                "all" => both(&each),
                "any" => not(both(&turned(&each))),
                "not" => both(&turned(&each)),
                _ => Truth::Depends,
            }
        }
        _ => Truth::Depends,
    }
}

fn both(each: &[Truth]) -> Truth {
    let least = [Truth::Never, Truth::Depends];
    let least = least.into_iter().find(|truth| each.contains(truth));
    least.unwrap_or(Truth::Always)
}

fn not(one: Truth) -> Truth {
    match one {
        Truth::Always => Truth::Never,
        Truth::Never => Truth::Always,
        Truth::Depends => Truth::Depends,
    }
}

pub fn listed(group: &Group) -> Vec<TokenTree> {
    group.stream().into_iter().collect()
}

/// What stands between commas.
fn parts(tokens: &[TokenTree]) -> impl Iterator<Item = &[TokenTree]> {
    let parts = tokens.split(|token| is_sign(token, ','));
    parts.filter(|part| !part.is_empty())
}

/// Tokens as rustfmt spaces them, whatever their own spaces and lines: main's side and the change's
/// are compared by it.
pub fn words(tokens: &[TokenTree]) -> String {
    let mut text = String::new();
    let mut last = None;
    for token in tokens {
        if last.is_some_and(|last| has_gap(last, token)) {
            text.push(' ');
        }
        match token {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::None => ("", ""),
                };
                text.extend([open, &words(&listed(group)), close]);
            }
            _ => text.push_str(&token.to_string()),
        }
        last = Some(token);
    }
    text
}

fn has_gap(last: &TokenTree, next: &TokenTree) -> bool {
    let is_word = |token| matches!(token, &TokenTree::Ident(_) | &TokenTree::Literal(_));
    let is_equals = |token| is_sign(token, '=');
    let ends_word = is_word(last) || is_sign(last, '>');
    is_sign(last, ',') || is_equals(last) || is_equals(next) || (ends_word && is_word(next))
}

pub fn is_sign(token: &TokenTree, sign: char) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == sign)
}

pub fn is_group(token: &TokenTree, delimiter: Delimiter) -> bool {
    matches!(token, TokenTree::Group(group) if group.delimiter() == delimiter)
}

pub fn is_word(token: &TokenTree, word: &str) -> bool {
    matches!(token, TokenTree::Ident(ident) if ident == word)
}
