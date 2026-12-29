//! Reads what in a Rust source skips a test, runs it again or silences a check, and what each
//! function does. It goes through the tokens, so what a macro is given or writes counts too, and a
//! comment or a string never does.

use proc_macro2::{Delimiter, TokenTree};

use crate::marks::{Function, Source};
use crate::rust_attributes::{
    self, Attribute, Truth, Under, is_group, is_sign, is_word, listed, words,
};
use crate::rust_lines;
use crate::rust_macros::{self, Macros};

/// `macros` are those of every file beside it.
pub fn read(text: &str, macros: &Macros) -> Result<Source, String> {
    let tokens: Vec<TokenTree> = rust_lines::tokens(text)?.into_iter().collect();
    let mut reader = Reader {
        source: Source::default(),
        macros: macros.within(&tokens),
    };
    reader.items(&tokens, &At::default());
    Ok(reader.source)
}

/// What surrounds the tokens that are read.
#[derive(Clone, Default)]
struct At {
    /// The names of the modules and functions around them.
    path: Vec<String>,
    is_for_tests: bool,
    is_in_loop: bool,
    /// The function whose body they stand in, by its place in the source's list.
    function: Option<usize>,
    /// The macro that is given them, where it puts them into an attribute.
    handed: Option<Handed>,
    /// The macro that may leave them out of the build.
    left_out_by: Option<String>,
}

#[derive(Clone)]
struct Handed {
    to: String,
    /// What stands around that attribute.
    under: Under,
}

struct Reader {
    source: Source,
    macros: Macros,
}

impl Reader {
    fn items(&mut self, tokens: &[TokenTree], at: &At) {
        let mut attributes: Vec<Attribute> = Vec::new();
        // Whether an item's first words were read, and what its attributes except is noted.
        let mut is_noted = false;
        // Whether the braces to come are those of a loop.
        let mut is_loop = false;
        let mut place = 0;
        while place < tokens.len() {
            let found = rust_attributes::at(tokens, place).or_else(|| handed(tokens, place, at));
            if let Some((more, next)) = found {
                let (inner, outer): (Vec<_>, _) = more.into_iter().partition(|one| one.is_inner);
                self.exceptions(&inner, &tokens[next..], at);
                attributes.extend(outer);
                is_noted = false;
                place = next;
                continue;
            }
            let rest = &tokens[place..];
            if !is_noted {
                self.exceptions(&attributes, rest, at);
            }
            // What stands between an attribute and its `fn` is still its item.
            is_noted = leads_to_item(&tokens[..place], rest);
            let on_item = if is_noted {
                attributes.clone()
            } else {
                std::mem::take(&mut attributes)
            };
            match rest {
                [word, TokenTree::Ident(name), ..] if is_word(word, "fn") => {
                    place += self.function(name.to_string(), &on_item, rest, at);
                    continue;
                }
                [word, TokenTree::Ident(name), TokenTree::Group(body), ..]
                    if is_word(word, "mod") =>
                {
                    let mut within = at.clone();
                    within.path.push(name.to_string());
                    within.is_for_tests |= on_item.iter().any(Attribute::is_for_tests);
                    within.handed = None;
                    self.items(&listed(body), &within);
                    place += 3;
                    continue;
                }
                [TokenTree::Group(group), ..] => {
                    let is_block = group.delimiter() == Delimiter::Brace;
                    let given = listed(group);
                    let mut within = self.given(&tokens[..place], &given, is_block, at);
                    within.is_in_loop |= is_block && std::mem::take(&mut is_loop);
                    self.items(&given, &within);
                }
                _ => {
                    is_loop |= at.function.is_some() && starts_loop(&tokens[..place], rest);
                    self.word(rest, at);
                }
            }
            place += 1;
        }
        // Those that a macro is handed after the item.
        if !is_noted {
            self.exceptions(&attributes, &[], at);
        }
    }

    /// What surrounds the tokens of a group, which may be those that a macro is given.
    fn given(&self, before: &[TokenTree], given: &[TokenTree], is_block: bool, at: &At) -> At {
        let mut within = at.clone();
        if let Some(name) = rust_macros::called(before) {
            let under = self.macros.places(&name, given);
            within.handed = under.map(|under| Handed {
                to: name.clone(),
                under,
            });
            if self.macros.drops(&name, given) {
                within.left_out_by = Some(name);
            }
        } else if let Some(name) = rust_macros::defined(before) {
            within.handed = None;
            if !self.macros.is_called(&name) {
                within.left_out_by = Some(name);
            }
        } else if is_block && rust_attributes::handed(given, 0).is_none() {
            // The braces of code.
            within.handed = None;
        }
        within
    }

    /// Reads a function, and says how many tokens it has.
    fn function(
        &mut self,
        name: String,
        attributes: &[Attribute],
        tokens: &[TokenTree],
        at: &At,
    ) -> usize {
        let is_end = |token: &TokenTree| is_sign(token, ';') || is_group(token, Delimiter::Brace);
        let Some(end) = tokens.iter().position(is_end) else {
            return 2;
        };
        let TokenTree::Group(body) = &tokens[end] else {
            return end + 1;
        };
        let is_test = attributes.iter().any(Attribute::is_test);
        let is_for_tests = attributes.iter().any(Attribute::is_for_tests);
        // A test that gives a value fails by it.
        let gives = tokens[..end]
            .windows(2)
            .any(|two| is_sign(&two[0], '-') && is_sign(&two[1], '>'));
        let should_panic = attributes
            .iter()
            .any(|one| one.path == "should_panic" && one.is_built());
        for one in attributes {
            let is_retry = is_test && ["retry", "flaky"].contains(&one.name());
            if is_retry || one.name() == "flaky_test" {
                let place = one.place(on(tokens, at), None);
                self.source.retries.push(place);
            }
        }
        let shown = attributes.iter().filter(|one| one.path != "doc");
        let mut code: Vec<String> = shown
            .map(|one| {
                let when = one.under.as_ref().map_or("", |(when, _)| when);
                format!("{}{when}", one.place(String::new(), None).what)
            })
            .collect();
        code.push(words(&tokens[..=end]));
        let mut within = at.clone();
        within.path.push(name);
        within.is_in_loop = false;
        within.handed = None;
        within.function = Some(self.source.functions.len());
        self.source.functions.push(Function {
            path: within.path.clone(),
            at: tokens[0].span().start().line,
            code: code.join("\n"),
            is_test: is_test && at.left_out_by.is_none(),
            left_out_by: at.left_out_by.clone().filter(|_| is_test),
            is_for_tests: is_test || is_for_tests || at.is_for_tests,
            should_panic,
            checks: is_test && gives || should_panic,
            ..Function::default()
        });
        self.items(&listed(body), &within);
        end + 1
    }

    /// What a word or a sign in a function's body says of it.
    fn word(&mut self, tokens: &[TokenTree], at: &At) {
        const FAILS: [&str; 8] = [
            "panic",
            "unreachable",
            "todo",
            "unimplemented",
            "unwrap",
            "expect",
            "unwrap_err",
            "expect_err",
        ];
        let Some(function) = at.function else {
            return;
        };
        let function = &mut self.source.functions[function];
        let next = tokens.get(1);
        if is_sign(&tokens[0], '?') {
            // It hands an error on, and the test then fails.
            function.checks |= !next.is_some_and(|next| is_word(next, "Sized"));
        }
        let TokenTree::Ident(word) = &tokens[0] else {
            return;
        };
        let line = word.span().start().line;
        let word = word.to_string();
        let is_called =
            next.is_some_and(|next| is_group(next, Delimiter::Parenthesis) || is_sign(next, '!'));
        function.asserts |= word.contains("assert");
        function.checks |= is_called && FAILS.contains(&&*word);
        // bolero's own macro. A fuzz test shows that no input makes the code crash.
        function.checks |= word == "check" && next.is_some_and(|next| is_sign(next, '!'));
        if is_called && word == "sleep" && !at.is_in_loop {
            function.sleeps.push(line);
        }
        let is_new = matches!(tokens, [_, first, second, new, ..]
            if is_sign(first, ':') && is_sign(second, ':') && is_word(new, "new"));
        if word == "Command" && is_new {
            function.starts.push(line);
        }
        function.mentions.insert(word);
    }

    /// Notes what the attributes of the item at `tokens` skip or silence. Inner ones are about all
    /// that follows them.
    fn exceptions(&mut self, attributes: &[Attribute], tokens: &[TokenTree], at: &At) {
        for one in attributes {
            let mut on = if one.is_inner {
                around(at)
            } else {
                on(tokens, at)
            };
            if let Some((when, _)) = &one.under {
                on = format!("{on} when {when}");
            }
            match one.path.as_str() {
                "ignore" if one.is_built() => {
                    let always = |under: &(String, Truth)| under.1 == Truth::Always;
                    let lacks = if !one.has_reason() {
                        Some("a reason")
                    } else if one.under.as_ref().is_none_or(always) {
                        Some("a condition")
                    } else {
                        None
                    };
                    self.source.skips.push(one.place(on, lacks));
                }
                "allow" | "expect" => {
                    for lint in one.lints() {
                        let mut place = one.place(on.clone(), None);
                        place.what = one.shown(&format!("({lint})"));
                        self.source.silenced.push(place);
                    }
                }
                // A test that a `cfg` keeps out of every build is skipped, whatever it is called.
                "cfg" if one.is_never() && holds_test(attributes, tokens, one.is_inner) => {
                    let place = one.place(on, Some("a condition that ever holds"));
                    self.source.skips.push(place);
                }
                "cfg" if !one.names(&["clippy", "rustfmt"]) => {}
                "cfg" | "clippy::cognitive_complexity" | "clippy::msrv" => {
                    self.source.silenced.push(one.place(on, None));
                }
                path if path.starts_with("rustfmt") => {
                    self.source.silenced.push(one.place(on, None));
                }
                _ => {}
            }
        }
    }
}

/// The attributes that start at a token of what such a macro is given.
fn handed(tokens: &[TokenTree], place: usize, at: &At) -> Option<(Vec<Attribute>, usize)> {
    let under = &at.handed.as_ref()?.under;
    let (mut found, next) = rust_attributes::handed(tokens, place)?;
    for one in &mut found {
        one.under = one.under.take().or_else(|| under.clone());
    }
    Some((found, next))
}

/// What names an item: its first words, up to its brackets, its value or its end, and the modules
/// around it.
fn on(tokens: &[TokenTree], at: &At) -> String {
    let is_public = tokens.first().is_some_and(|token| is_word(token, "pub"));
    let is_scope = |token: &TokenTree| is_group(token, Delimiter::Parenthesis);
    let is_scoped = is_public && tokens.get(1).is_some_and(is_scope);
    let tokens = &tokens[usize::from(is_public) + usize::from(is_scoped)..];
    let ends = |token: &TokenTree| {
        let is_open =
            matches!(token, TokenTree::Group(group) if group.delimiter() != Delimiter::None);
        is_open || [',', ';', '='].iter().any(|sign| is_sign(token, *sign))
    };
    let end = tokens.iter().take_while(|token| !ends(token)).count();
    let item = match words(&tokens[..end]) {
        item if item.is_empty() => match &at.handed {
            Some(Handed { to, .. }) => format!("what `{to}!` writes"),
            None => "a block".into(),
        },
        item => item,
    };
    if at.path.is_empty() {
        item
    } else {
        format!("{item} in {}", at.path.join("::"))
    }
}

fn around(at: &At) -> String {
    if at.path.is_empty() {
        "the file".into()
    } else {
        format!("all of {}", at.path.join("::"))
    }
}

/// Whether the attributes are of a test, or the item after them holds one.
fn holds_test(attributes: &[Attribute], tokens: &[TokenTree], is_inner: bool) -> bool {
    let within = |tokens: &[TokenTree]| {
        let all = rust_attributes::all(tokens);
        all.iter().any(Attribute::is_test)
    };
    if is_inner {
        return within(tokens);
    }
    let is_end = |token: &TokenTree| is_sign(token, ';') || is_group(token, Delimiter::Brace);
    let end = tokens.iter().position(is_end);
    let item = &tokens[..end.map_or(tokens.len(), |end| end + 1)];
    // The tests of `mod tests;` stand in a file of their own.
    let is_elsewhere = matches!(item, [.., word, TokenTree::Ident(name), end]
        if is_word(word, "mod") && name.to_string().contains("test") && is_sign(end, ';'));
    is_elsewhere || attributes.iter().any(Attribute::is_test) || within(item)
}

/// Whether a token stands between the attributes of a function and its `fn`, as `pub(crate)` and
/// `extern "C"` do.
fn leads_to_item(before: &[TokenTree], tokens: &[TokenTree]) -> bool {
    const MODIFIERS: [&str; 6] = ["pub", "async", "unsafe", "const", "extern", "default"];
    let Some(next) = tokens.get(1) else {
        return false;
    };
    match &tokens[0] {
        TokenTree::Ident(word) => MODIFIERS.iter().any(|modifier| word == modifier),
        TokenTree::Group(group) => {
            let is_scope = group.delimiter() == Delimiter::Parenthesis;
            is_scope && before.last().is_some_and(|token| is_word(token, "pub"))
        }
        TokenTree::Literal(_) => is_word(next, "fn"),
        TokenTree::Punct(_) => false,
    }
}

/// Whether a word starts a loop. The `for` of an `impl` or of `for<'a>` does not.
fn starts_loop(before: &[TokenTree], tokens: &[TokenTree]) -> bool {
    let is_bound = tokens.get(1).is_some_and(|next| is_sign(next, '<'));
    let ends = |token: &&TokenTree| !is_sign(token, ';') && !is_group(token, Delimiter::Brace);
    let is_of_impl = || {
        let mut words = before.iter().rev().take_while(ends);
        words.any(|token| is_word(token, "impl"))
    };
    let is = |word| is_word(&tokens[0], word);
    is("loop") || is("while") || is("for") && !is_bound && !is_of_impl()
}
