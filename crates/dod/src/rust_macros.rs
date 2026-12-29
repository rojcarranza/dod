//! The macros that a project writes by `macro_rules!`, as far as they decide what becomes of a test
//! or an attribute that they are given. dod expands none: it reads which of a macro's variables the
//! macro writes, and where.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use proc_macro2::{Delimiter, TokenTree};

use crate::rust_attributes::{self, Attribute, Under, is_group, is_sign, is_word, listed, words};
use crate::rust_lines;

/// One `(takes) => { writes }`.
#[derive(Clone)]
struct Rule {
    takes: Vec<TokenTree>,
    writes: Vec<TokenTree>,
}

type Defined = BTreeMap<String, Vec<Rule>>;

/// What was found of each call, by its name and what it is given. Macros that call one another
/// would otherwise be read again on every way from one to the next.
type Known = HashMap<(String, String), bool>;

/// The macros of one side.
#[derive(Clone, Default)]
pub struct Macros {
    /// Of every file. Where two have the same name, it does what either does.
    project: Rc<Defined>,
    /// Of the file that is read, which come before those of the same name elsewhere.
    own: Rc<Defined>,
    called: Rc<BTreeSet<String>>,
    /// All that tells the macros of two sides apart.
    pub key: Rc<str>,
}

impl Macros {
    pub fn of<'t>(texts: impl Iterator<Item = &'t str> + Clone) -> Self {
        // A file that cannot be read refuses by itself.
        let holding = |word| {
            let texts = texts.clone().filter(move |text| text.contains(word));
            let read = texts.filter_map(|text| rust_lines::tokens(text).ok());
            read.map(|tokens| tokens.into_iter().collect::<Vec<_>>())
        };
        let mut project = Defined::new();
        for tokens in holding("macro_rules!") {
            define(&tokens, &mut project);
        }
        let mut renamed = Vec::new();
        if !project.is_empty() {
            holding(" as ").for_each(|tokens| others(&tokens, &mut renamed));
        }
        let mut left = renamed.clone();
        while let Some(at) = left.iter().position(|(name, _)| project.contains_key(name)) {
            let (name, other) = left.swap_remove(at);
            let rules = project[&name].clone();
            project.entry(other).or_default().extend(rules);
        }
        let is_called = |name: &&String| {
            let call = format!("{name}!");
            texts.clone().any(|text| text.contains(&call))
        };
        let mut called: BTreeSet<String> = project.keys().filter(is_called).cloned().collect();
        while let Some(at) = renamed.iter().position(|(_, other)| called.contains(other)) {
            called.insert(renamed.swap_remove(at).0);
        }
        let mut key = String::new();
        for (name, rules) in &project {
            key.push_str(name);
            key.push_str(if called.contains(name) { "!" } else { "" });
            for rule in rules {
                key.extend([" ", &words(&rule.takes), " => ", &words(&rule.writes), ";"]);
            }
        }
        Self {
            project: Rc::new(project),
            called: Rc::new(called),
            key: key.into(),
            ..Self::default()
        }
    }

    /// The same for a file with these tokens.
    pub fn within(&self, tokens: &[TokenTree]) -> Self {
        let mut own = Defined::new();
        define(tokens, &mut own);
        Self {
            own: Rc::new(own),
            ..self.clone()
        }
    }

    /// Whether some file calls the macro.
    pub fn is_called(&self, name: &str) -> bool {
        self.called.contains(name)
    }

    /// Whether a call may leave out a test that it is given, or the attribute that makes it one.
    pub fn drops(&self, name: &str, given: &[TokenTree]) -> bool {
        let has_test = || rust_attributes::all(given).iter().any(Attribute::is_test);
        (name == "stringify" || self.knows(name))
            && has_test()
            && self.loses(name, given, &mut Known::new())
    }

    fn knows(&self, name: &str) -> bool {
        self.own.contains_key(name) || self.project.contains_key(name)
    }

    fn loses(&self, name: &str, given: &[TokenTree], known: &mut Known) -> bool {
        if name == "stringify" {
            return true;
        }
        let call = (name.to_string(), words(given));
        if let Some(loses) = known.get(&call) {
            return *loses;
        }
        // Until the call is read, one of the same inside it says nothing new.
        known.insert(call.clone(), false);
        let is_test = |one: &Attribute| one.is_test();
        let loses = self.fitting(name, given).any(|rule| {
            let kept = self.kept(&rule.writes, known);
            let written = rust_attributes::all(&rule.writes);
            let mut taken = Vec::new();
            bound(&rule.takes, false, &mut taken);
            taken
                .iter()
                .any(|one| one.may_hold_a_test() && !kept.contains(&one.name))
                || written.iter().any(Attribute::is_never)
                || rust_attributes::all(&rule.takes).iter().any(is_test)
                    && !written.iter().any(is_test)
        });
        known.insert(call, loses);
        loses
    }

    /// The variables that the tokens hand on to something that keeps them.
    fn kept(&self, tokens: &[TokenTree], known: &mut Known) -> BTreeSet<String> {
        let mut kept = rust_attributes::variables_here(tokens);
        for (at, token) in tokens.iter().enumerate() {
            let TokenTree::Group(group) = token else {
                continue;
            };
            let given = listed(group);
            let is_lost =
                called(&tokens[..at]).is_some_and(|name| self.loses(&name, &given, known));
            if !is_lost {
                kept.extend(self.kept(&given, known));
            }
        }
        kept
    }

    /// Whether a call may put a word that it is given into an attribute, and under which condition.
    pub fn places(&self, name: &str, given: &[TokenTree]) -> Option<Under> {
        if !self.knows(name) || !rust_attributes::may_hand_one(given) {
            return None;
        }
        let mut found = Vec::new();
        self.puts(name, given, &mut Known::new(), &mut found);
        // One that holds in every build says the most.
        found.into_iter().min_by_key(Option::is_some)
    }

    fn puts(&self, name: &str, given: &[TokenTree], known: &mut Known, found: &mut Vec<Under>) {
        let call = (name.to_string(), words(given));
        if known.insert(call, true).is_some() {
            return;
        }
        for rule in self.fitting(name, given) {
            let mut taken = Vec::new();
            bound(&rule.takes, false, &mut taken);
            let taken = taken.into_iter().filter(|one| !one.is_in_attribute);
            let free: BTreeSet<String> = taken.map(|one| one.name).collect();
            let written = rust_attributes::all(&rule.writes).into_iter();
            let placed = written.filter(|one| !one.variables().is_disjoint(&free));
            found.extend(placed.map(|one| one.under));
            self.handed_on(&rule.writes, &free, known, found);
        }
    }

    /// Notes where the macros that the tokens call put one of the variables.
    fn handed_on(
        &self,
        tokens: &[TokenTree],
        free: &BTreeSet<String>,
        known: &mut Known,
        found: &mut Vec<Under>,
    ) {
        for (at, token) in tokens.iter().enumerate() {
            let TokenTree::Group(group) = token else {
                continue;
            };
            let given = listed(group);
            if let Some(name) = called(&tokens[..at])
                && !rust_attributes::variables(&given).is_disjoint(free)
            {
                self.puts(&name, &given, known, found);
            }
            self.handed_on(&given, free, known, found);
        }
    }

    /// The rules of a macro that a call may fit, by the words that they start with.
    fn fitting(&self, name: &str, given: &[TokenTree]) -> impl Iterator<Item = &Rule> {
        let rules = self.own.get(name).or_else(|| self.project.get(name));
        let fits = |rule: &&Rule| fits(&rule.takes, given);
        rules
            .into_iter()
            .flatten()
            .filter(fits)
            .collect::<Vec<_>>()
            .into_iter()
    }
}

/// The name of the macro that is called where the tokens end, as in `case!`.
pub fn called(before: &[TokenTree]) -> Option<String> {
    match before {
        [.., TokenTree::Ident(name), sign] if is_sign(sign, '!') => Some(name.to_string()),
        _ => None,
    }
}

/// The name of the macro whose rules follow the tokens.
pub fn defined(before: &[TokenTree]) -> Option<String> {
    match before {
        [.., word, sign, TokenTree::Ident(name)]
            if is_word(word, "macro_rules") && is_sign(sign, '!') =>
        {
            Some(name.to_string())
        }
        _ => None,
    }
}

fn define(tokens: &[TokenTree], defined: &mut Defined) {
    for (at, token) in tokens.iter().enumerate() {
        let TokenTree::Group(group) = token else {
            continue;
        };
        let within = listed(group);
        let Some(name) = self::defined(&tokens[..at]) else {
            define(&within, defined);
            continue;
        };
        let rules = within.split(|token| is_sign(token, ';'));
        let rules = rules.filter_map(|rule| match rule {
            [TokenTree::Group(takes), .., TokenTree::Group(writes)] => Some(Rule {
                takes: listed(takes),
                writes: listed(writes),
            }),
            _ => None,
        });
        defined.entry(name).or_default().extend(rules);
        // A macro may write another one.
        define(&within, defined);
    }
}

/// Each name that stands before an `as`, with the one after it. Where the first is a macro, an import
/// gives it the second.
fn others(tokens: &[TokenTree], found: &mut Vec<(String, String)>) {
    found.extend(tokens.windows(3).filter_map(|three| match three {
        [TokenTree::Ident(name), word, TokenTree::Ident(other)] if is_word(word, "as") => {
            Some((name.to_string(), other.to_string()))
        }
        _ => None,
    }));
    for token in tokens {
        if let TokenTree::Group(group) = token {
            others(&listed(group), found);
        }
    }
}

/// Whether a call may fit a rule, as far as the words before its first variable tell. What another
/// macro hands on is not known here.
fn fits(takes: &[TokenTree], given: &[TokenTree]) -> bool {
    for (at, token) in takes.iter().enumerate() {
        match (token, given.get(at)) {
            (token, _) if is_sign(token, '$') => return true,
            (_, None) => return false,
            (_, Some(given)) if is_sign(given, '$') => return true,
            (TokenTree::Group(one), Some(given)) => return is_group(given, one.delimiter()),
            (one, Some(given)) if one.to_string() != given.to_string() => return false,
            _ => {}
        }
    }
    takes.len() == given.len()
}

/// A variable of a rule.
struct Bound {
    name: String,
    kind: String,
    is_in_attribute: bool,
}

impl Bound {
    /// Whether a whole test fits in it, or the attribute that makes a function one.
    fn may_hold_a_test(&self) -> bool {
        self.is_in_attribute || ["block", "item", "stmt", "tt"].contains(&&*self.kind)
    }
}

fn bound(takes: &[TokenTree], is_in_attribute: bool, found: &mut Vec<Bound>) {
    for (at, token) in takes.iter().enumerate() {
        match (token, takes.get(at + 1..at + 4)) {
            (sign, Some([TokenTree::Ident(name), colon, TokenTree::Ident(kind)]))
                if is_sign(sign, '$') && is_sign(colon, ':') =>
            {
                found.push(Bound {
                    name: name.to_string(),
                    kind: kind.to_string(),
                    is_in_attribute,
                });
            }
            (TokenTree::Group(group), _) => {
                let is_attribute = group.delimiter() == Delimiter::Bracket
                    && at
                        .checked_sub(1)
                        .is_some_and(|before| is_sign(&takes[before], '#'));
                bound(&listed(group), is_in_attribute || is_attribute, found);
            }
            _ => {}
        }
    }
}
