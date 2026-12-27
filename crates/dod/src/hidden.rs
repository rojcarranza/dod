//! Keeps every secret that the scanner saw out of the report, of all checks: the tools quote the
//! code they judge. The scanner does not tell each part of a key, and a tool may print a piece of
//! one, so nothing that a tool quotes from a file with a secret is printed at all. The lines that
//! dod writes itself, such as one that names a setting, lose each piece that may be of a secret.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use dod_core::Status;

use crate::github::Answer;
use crate::issues::Issue;
use crate::report::Check;
use crate::{lint, types};

#[derive(Default)]
pub struct Hidden {
    /// The longest first, since one secret may be a part of another.
    texts: BTreeSet<(Reverse<usize>, String)>,
    /// What stands in those texts.
    pieces: HashSet<[u8; RUN]>,
    /// What stands in the other words that may be a part of a key, of each file with a secret.
    words: HashSet<[u8; RUN]>,
    /// The files that hold one, by each name that a tool may give them.
    files: BTreeMap<String, String>,
}

const MASK: &str = "[secret]";

/// The rules whose tools may quote the code in the words of a finding.
const QUOTES: [&str; 2] = [lint::RULE, types::RULE.name];

/// A shorter run may stand in any text, and gives little of a secret away.
const RUN: usize = 12;

/// The fewest letters that a part of a key has.
const SHORTEST_PART: usize = 16;

impl Hidden {
    pub fn add(&mut self, secret: &str) {
        if !secret.is_empty() {
            self.texts.insert((Reverse(secret.len()), secret.into()));
            // `-----BEGIN PRIVATE KEY-----` is no secret, and holds words of ordinary text.
            let is_title = |part: &str| part.starts_with("BEGIN ") || part.starts_with("END ");
            let parts = secret.split("-----").enumerate();
            for (_, part) in parts.filter(|(at, part)| *at == 0 || !is_title(part)) {
                // Whoever quotes a passphrase may write one space for two.
                let words: Vec<&str> = part.split_ascii_whitespace().collect();
                self.pieces.extend(runs(part));
                self.pieces.extend(runs(&words.join(" ")));
            }
        }
    }

    /// The words of a file with a secret that may be a part of a key.
    pub fn add_words(&mut self, content: &str) {
        let is_in_key = |c: char| c.is_ascii_alphanumeric() || "+/-_%".contains(c);
        let words = content
            .split(|c| !is_in_key(c))
            .filter(|word| is_part(word));
        self.words.extend(words.flat_map(runs));
    }

    /// Keeps names of the project readable, such as those of its files. One may begin as a password
    /// does, or stand in a link beside a secret.
    pub fn spare<'a>(&mut self, names: impl Iterator<Item = &'a str>) {
        for run in names.flat_map(runs) {
            self.words.remove(&run);
            self.pieces.remove(&run);
        }
    }

    /// A file that holds a secret as the tools read it, by what a tool calls it.
    pub fn add_file(&mut self, called: &str, name: &str) {
        self.files.insert(called.into(), name.into());
    }

    /// Takes from a check what its tool quotes of a file with a secret.
    pub fn take_quotes(&self, check: &mut Check) {
        let note = self.note(&check.log);
        for issue in &mut check.issues {
            // An excerpt no longer names the file that it is from, and the output of a test may
            // quote any file that the rest of the log names.
            let place = issue.file.clone().unwrap_or_default();
            let quoted = format!("{place}\n{}\n{}", issue.words, issue.code);
            let of_log = note.clone().filter(|_| check.layer.is_some());
            if let Some(note) = self.note(&quoted).or(of_log) {
                if QUOTES.contains(&check.rule) {
                    issue.words.clone_from(&note);
                    issue.saw.clone_from(&note);
                }
                if !issue.code.is_empty() {
                    issue.code = note;
                }
            }
        }
        if let Some(note) = note {
            check.log = note;
        }
        // What the project states is its own words.
        let stated = (check.status == Status::Stated).then_some(&check.detail);
        if let Some(note) = stated.and_then(|detail| self.note(detail)) {
            check.detail = note;
        }
        for listed in &mut check.listed {
            // The first line is dod's own, and the quote stands below it.
            let first = listed.saw.lines().next().map(String::from);
            let first = first.filter(|first| *first != listed.saw);
            if let Some((first, note)) = first.zip(self.note(&listed.saw)) {
                listed.saw = format!("{first}\n{note}");
            }
        }
    }

    /// What to print in place of a text that names a file with a secret.
    fn note(&self, text: &str) -> Option<String> {
        let named = self
            .files
            .iter()
            .filter(|(called, _)| is_named(called, text));
        let files: BTreeSet<&str> = named.map(|(_, name)| name.as_str()).collect();
        let verb = if files.len() == 1 { "holds" } else { "hold" };
        let files: Vec<&str> = files.into_iter().collect();
        (!files.is_empty())
            .then(|| format!("[left out, since {} {verb} a secret]", files.join(", ")))
    }

    /// Masks the secrets themselves, which the name of a file may hold too.
    pub fn keep_from(&self, check: &mut Check) {
        let fix = check.fix.iter_mut();
        let fix = fix.flat_map(|fix| [&mut fix.saw, &mut fix.cause, &mut fix.write]);
        let listed = check.listed.iter_mut();
        let listed = listed.flat_map(|listed| [&mut listed.saw, &mut listed.write]);
        let texts = [&mut check.detail, &mut check.log].into_iter().chain(fix);
        let issues = check.issues.iter_mut().flat_map(Issue::texts);
        let names = check.files.iter_mut().chain(&mut check.older_findings);
        let left = check.lines.iter_mut().flat_map(|lines| &mut lines.files);
        let names = names.chain(left.map(|file| &mut file.name));
        for text in texts.chain(listed).chain(names).chain(issues) {
            *text = self.plain(text);
        }
    }

    /// A script may name a secret as the program that runs it, and so as its language.
    pub fn keep_from_languages(&self, lines: BTreeMap<String, u64>) -> BTreeMap<String, u64> {
        let mut plain = BTreeMap::new();
        for (language, count) in lines {
            *plain.entry(self.plain(&language)).or_insert(0) += count;
        }
        plain
    }

    /// What dod asks of the host names the default branch.
    pub fn keep_from_answers(&self, answers: &mut [Answer]) {
        for answer in answers {
            answer.asked = self.plain(&answer.asked);
        }
    }

    fn plain(&self, text: &str) -> String {
        let mut text = text.to_string();
        for (_, secret) in &self.texts {
            if text.contains(secret) {
                text = text.replace(secret, MASK);
            }
        }
        let mut covered = vec![false; text.len()];
        for (at, run) in runs(&text).enumerate() {
            if self.pieces.contains(&run) || self.words.contains(&run) {
                covered[at..at + RUN].fill(true);
            }
        }
        let mut plain = String::new();
        let mut is_masked = false;
        for (at, letter) in text.char_indices() {
            let was_masked = std::mem::replace(&mut is_masked, covered[at]);
            if !is_masked {
                plain.push(letter);
            } else if !was_masked {
                plain.push_str(MASK);
            }
        }
        plain
    }
}

/// Whether a word mixes its letters as a key does. A path or the name of a function is in small
/// letters, and has a `/` or a `_` between its own words.
fn is_part(word: &str) -> bool {
    let holds = |is: fn(&u8) -> bool| word.as_bytes().iter().any(is);
    let has_digit = holds(u8::is_ascii_digit);
    // One key in some hundreds has no digit.
    let is_mixed = has_digit || word.len() >= 2 * SHORTEST_PART;
    let is_mixed = is_mixed && holds(u8::is_ascii_uppercase) && holds(u8::is_ascii_lowercase);
    let is_whole = !word.contains(['+', '/', '-', '_']);
    let is_plain = is_whole && has_digit && holds(u8::is_ascii_alphabetic);
    word.len() >= SHORTEST_PART && (is_mixed || is_plain)
}

/// Every run of `RUN` bytes of a text. A tool may write what it quotes in small letters.
fn runs(text: &str) -> impl Iterator<Item = [u8; RUN]> {
    let text = text.to_ascii_lowercase().into_bytes();
    let last = (text.len() + 1).saturating_sub(RUN);
    (0..last).map(move |at| std::array::from_fn(|next| text[at + next]))
}

/// By the last part of its path, since a tool may start from another folder than the project's. A
/// page on the web, such as clippy's help, is no file of the project.
fn is_named(file: &str, text: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let goes_on = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    text.match_indices(name).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + name.len()..].chars().next();
        let word = text[..start].rsplit(char::is_whitespace).next();
        let is_page = word.is_some_and(|word| word.contains("https://"));
        !is_page && !before.is_some_and(|c| goes_on(c) || c == '.') && !after.is_some_and(goes_on)
    })
}
