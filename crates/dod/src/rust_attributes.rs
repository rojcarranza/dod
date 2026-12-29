//! The attributes of a Rust source, and what a `cfg` says of every build of the tests.

use std::collections::BTreeSet;

use proc_macro2::{Delimiter, Group, Ident, TokenTree};

use crate::marks::Place;

/// Whether a `cfg` holds, whatever system or feature the tests are built for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Truth {
    Always,
    Never,
    Depends,
}

/// The condition of the `cfg_attr` around an attribute, and what that says.
pub type Under = Option<(String, Truth)>;

#[derive(Clone)]
pub struct Attribute {
    /// Its first line.
    pub at: usize,
    pub is_inner: bool,
    /// Whether it stands in no `#[...]`, since a macro is handed it.
    is_handed: bool,
    /// Its path, such as `clippy::msrv`. rustc reads `r#ignore` as `ignore`, so no `r#` is in it.
    pub path: String,
    /// Its path as the source writes it.
    written: String,
    /// What follows the path, as in `= "reason"` or `(dead_code)`.
    rest: Vec<TokenTree>,
    pub under: Under,
}

impl Attribute {
    pub fn place(&self, on: String, lacks: Option<&'static str>) -> Place {
        let gap = match self.rest.first() {
            None | Some(TokenTree::Group(_)) => "",
            Some(_) => " ",
        };
        Place {
            what: self.shown(&format!("{gap}{}", words(&self.rest))),
            at: self.at,
            on,
            lacks,
        }
    }

    /// It as the source writes it, with `rest` after its path.
    pub fn shown(&self, rest: &str) -> String {
        let text = format!("{}{rest}", self.written);
        match (self.is_handed, self.is_inner) {
            (true, _) => text,
            (false, true) => format!("#![{text}]"),
            (false, false) => format!("#[{text}]"),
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
                TokenTree::Ident(word) => names.contains(&&*bare(word)),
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

    pub fn is_test(&self) -> bool {
        self.is_built() && makes_a_test(&self.path)
    }

    /// Whether it is a `cfg` that no build fulfills, such as `cfg(any())`.
    pub fn is_never(&self) -> bool {
        self.path == "cfg" && truth(&self.inner()) == Truth::Never
    }

    /// Whether it is `cfg(test)`, alone or beside something else that has to hold.
    pub fn is_for_tests(&self) -> bool {
        fn asks(tokens: &[TokenTree]) -> bool {
            match tokens {
                [TokenTree::Ident(word)] => bare(word) == "test",
                [TokenTree::Ident(word), TokenTree::Group(group)] if bare(word) == "all" => {
                    parts(&listed(group)).any(asks)
                }
                _ => false,
            }
        }
        self.path == "cfg" && asks(&self.inner())
    }

    /// The last word of its path.
    pub fn name(&self) -> &str {
        last(&self.path)
    }

    /// What it is set to, as in `path = "other.rs"`.
    pub fn value(&self) -> Option<&[TokenTree]> {
        match &self.rest[..] {
            [equals, value @ ..] if is_sign(equals, '=') => Some(value),
            _ => None,
        }
    }

    /// The names of the macro's variables that stand where its path should.
    pub fn variables(&self) -> BTreeSet<String> {
        let is_variable =
            self.path.is_empty() && self.rest.first().is_some_and(|t| is_sign(t, '$'));
        if is_variable {
            variables(&self.rest)
        } else {
            BTreeSet::new()
        }
    }

    /// What stands in its brackets.
    fn inner(&self) -> Vec<TokenTree> {
        match self.rest.first() {
            Some(TokenTree::Group(group)) => listed(group),
            _ => Vec::new(),
        }
    }
}

/// Whether an attribute of this path makes a function a test, as `test`, `tokio::test`, `rstest` or
/// `test_case(1)` does.
pub fn makes_a_test(path: &str) -> bool {
    /// The compiler takes any path below these, and does nothing for it.
    const TOOLS: [&str; 5] = ["clippy", "diagnostic", "miri", "rust_analyzer", "rustfmt"];
    let is_for_a_tool = path
        .split_once("::")
        .is_some_and(|(first, _)| TOOLS.contains(&first));
    !is_for_a_tool && last(path).contains("test")
}

fn last(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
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

/// Every attribute in the tokens, however deep.
pub fn all(tokens: &[TokenTree]) -> Vec<Attribute> {
    let here = (0..tokens.len()).filter_map(|place| at(tokens, place));
    let deeper = tokens.iter().filter_map(|token| match token {
        TokenTree::Group(group) => Some(all(&listed(group))),
        _ => None,
    });
    here.map(|(found, _)| found)
        .chain(deeper)
        .flatten()
        .collect()
}

/// Whether one of the words that `handed` knows stands in the tokens.
pub fn may_hand_one(tokens: &[TokenTree]) -> bool {
    const WORDS: [&str; 8] = [
        "allow",
        "cfg",
        "cfg_attr",
        "clippy",
        "expect",
        "ignore",
        "rustfmt",
        "should_panic",
    ];
    tokens.iter().any(|token| match token {
        TokenTree::Ident(word) => WORDS.contains(&&*bare(word)),
        TokenTree::Group(group) => may_hand_one(&listed(group)),
        _ => false,
    })
}

/// The attributes that a macro is handed as plain words, such as `ignore` or `allow(dead_code)`,
/// and the place after them and the sign that ends them. `None` where none starts.
pub fn handed(tokens: &[TokenTree], at: usize) -> Option<(Vec<Attribute>, usize)> {
    let start = tokens.get(at)?;
    let is_joint = |two: &[TokenTree]| two.iter().all(|token| is_sign(token, ':'));
    let before = &tokens[..at];
    // `x.ignore`, `$ignore`, `fn ignore` and `walk::ignore` name something else.
    let names_another = before
        .last()
        .is_some_and(|last| is_sign(last, '.') || is_sign(last, '$') || is_word(last, "fn"))
        || before.last_chunk::<2>().is_some_and(|two| is_joint(two));
    if names_another || !matches!(start, TokenTree::Ident(_)) {
        return None;
    }
    let mut end = at + 1;
    while tokens.get(end..end + 2).is_some_and(is_joint) {
        end += 3;
    }
    let has_list = tokens
        .get(end)
        .is_some_and(|token| is_group(token, Delimiter::Parenthesis));
    let has_value = matches!(tokens.get(end..end + 2), Some([equals, TokenTree::Literal(_)])
        if is_sign(equals, '='));
    end += usize::from(has_list) + 2 * usize::from(has_value);
    let next = tokens.get(end);
    let is_next =
        |signs: &[char]| next.is_some_and(|token| signs.iter().any(|sign| is_sign(token, *sign)));
    let one = Attribute {
        at: start.span().start().line,
        is_handed: true,
        ..split(tokens.get(at..end)?)
    };
    let is_attribute = match one.path.as_str() {
        "ignore" => !has_list,
        "allow" | "cfg" | "cfg_attr" | "expect" => has_list,
        "clippy::cognitive_complexity" | "clippy::msrv" | "should_panic" => true,
        path => path.starts_with("rustfmt::"),
    };
    // `ignore: bool`, `ignore!()` and `ignore.len()` are code.
    if !is_attribute || is_next(&[':', '!', '.']) {
        return None;
    }
    Some((spread(one), end + usize::from(is_next(&[',', ';']))))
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
    let written = words(&tokens[..end]);
    Attribute {
        at: 0,
        is_inner: false,
        is_handed: false,
        path: written.replace("r#", ""),
        written,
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
            is_handed: one.is_handed,
            under: Some(under),
            ..held
        }
    })
    .collect()
}

fn truth(tokens: &[TokenTree]) -> Truth {
    match tokens {
        // `r#true` is a name that a build may set.
        [TokenTree::Ident(word)] if word == "true" || bare(word) == "test" => Truth::Always,
        [TokenTree::Ident(word)] if word == "false" => Truth::Never,
        [TokenTree::Ident(word), TokenTree::Group(group)] => {
            let each: Vec<Truth> = parts(&listed(group)).map(truth).collect();
            let turned = |each: &[Truth]| each.iter().map(|one| not(*one)).collect::<Vec<_>>();
            match bare(word).as_str() {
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

/// A word without the `r#` that keeps it from being a keyword.
pub fn bare(word: &Ident) -> String {
    let word = word.to_string();
    word.strip_prefix("r#").map_or(word.clone(), Into::into)
}

/// The names after each `$`, however deep.
pub fn variables(tokens: &[TokenTree]) -> BTreeSet<String> {
    let groups = tokens.iter().filter_map(|token| match token {
        TokenTree::Group(group) => Some(variables(&listed(group))),
        _ => None,
    });
    let deeper = groups.flatten();
    deeper.chain(variables_here(tokens)).collect()
}

/// The same outside every bracket.
pub fn variables_here(tokens: &[TokenTree]) -> BTreeSet<String> {
    let names = tokens.windows(2).filter_map(|two| match two {
        [sign, TokenTree::Ident(name)] if is_sign(sign, '$') => Some(name.to_string()),
        _ => None,
    });
    names.collect()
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
