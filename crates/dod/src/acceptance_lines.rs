//! Which issues a change names, and the acceptance lines that each of them has.

use std::collections::BTreeSet;

use dod_core::{Lines, Named, RanTest};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The words that name an issue when its number follows, in any letters.
const NAMING: [&str; 3] = ["closes", "fixes", "refs"];

/// The issues that a commit message names, as in `Closes #123`. A number of another project, such
/// as `owner/name#123`, names none of this one.
pub fn named(message: &str) -> BTreeSet<u64> {
    let words: Vec<&str> = message.split_whitespace().collect();
    let pairs = words.windows(2);
    pairs.filter_map(|pair| number(pair[0], pair[1])).collect()
}

fn number(word: &str, number: &str) -> Option<u64> {
    let word = word.trim_start_matches(['(', '[']);
    let word = word.strip_suffix(':').unwrap_or(word).to_lowercase();
    let digits = number.strip_prefix('#')?;
    let end = digits.find(|c: char| !c.is_ascii_digit());
    let (digits, rest) = digits.split_at(end.unwrap_or(digits.len()));
    let goes_on = rest.starts_with(|c: char| c.is_alphanumeric() || c == '_');
    (NAMING.contains(&word.as_str()) && !goes_on)
        .then(|| digits.parse().ok())
        .flatten()
}

/// One acceptance line of an issue.
pub struct Line {
    /// The line without its marks, for a reader to find it by.
    pub says: String,
    test: Option<Test>,
}

struct Test {
    name: String,
    /// The name with the full stop after it, where that may be the name's own, as bats allows.
    with_stop: Option<String>,
}

impl Line {
    /// The test that the line names. A full stop after it ends the sentence, unless a test that ran
    /// has it in its name.
    pub fn test(&self, ran: &[RanTest]) -> Option<&str> {
        let test = self.test.as_ref()?;
        let with_stop = test.with_stop.as_deref();
        let has_run = |name: &&str| dod_core::named(name, ran) != Named::Missing;
        with_stop.filter(has_run).or(Some(&test.name))
    }
}

/// Every line of a task list, ticked or not. One in a comment or in fenced code is none, since
/// GitHub shows no box for it.
pub fn of(text: &str) -> Vec<Line> {
    let mut lines: Vec<String> = Vec::new();
    // For each line, where its last code span ends.
    let mut spans: Vec<usize> = Vec::new();
    // For each open item of a list, its line while more of that may follow.
    let mut items: Vec<Option<usize>> = Vec::new();
    for event in Parser::new_ext(text, Options::ENABLE_TASKLISTS) {
        match event {
            Event::Start(Tag::Item) => items.push(None),
            Event::End(TagEnd::Item) => {
                items.pop();
            }
            Event::TaskListMarker(_) => {
                if let Some(item) = items.last_mut() {
                    *item = Some(lines.len());
                    lines.push(String::new());
                    spans.push(0);
                }
            }
            // What stands under the line, such as a list of its own, is no part of it.
            Event::End(TagEnd::Paragraph)
            | Event::Start(Tag::List(_) | Tag::BlockQuote(_) | Tag::CodeBlock(_)) => {
                if let Some(item) = items.last_mut() {
                    *item = None;
                }
            }
            Event::Text(words) => add(&mut lines, &items, &words),
            Event::Code(words) => {
                add(&mut lines, &items, &words);
                if let Some(Some(line)) = items.last() {
                    spans[*line] = lines[*line].len();
                }
            }
            Event::SoftBreak | Event::HardBreak => add(&mut lines, &items, " "),
            _ => {}
        }
    }
    let lines = lines.into_iter().zip(spans);
    lines
        .map(|(says, span)| Line {
            test: test(&says, span),
            says,
        })
        .collect()
}

fn add(lines: &mut [String], items: &[Option<usize>], words: &str) {
    if let Some(Some(line)) = items.last() {
        lines[*line].push_str(words);
    }
}

/// The name after the last `Test:` of a line, which a name such as `ATest::adds` holds too. `span`
/// is where the line's last code span ends.
fn test(line: &str, span: usize) -> Option<Test> {
    const MARK: &str = "Test:";
    let mut marks = line.rmatch_indices(MARK);
    let name = marks.find_map(|(at, _)| {
        let is_word = !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        let name = &line[at + MARK.len()..];
        (is_word && name.starts_with(char::is_whitespace)).then(|| name.trim())
    });
    let whole = name?;
    let end = line.trim_end().len();
    // What a code span quotes is the name to the letter.
    let sentence = whole.strip_suffix('.').filter(|_| span < end);
    let name = sentence.unwrap_or(whole).trim_end();
    // Right after a code span, the stop can only be the sentence's.
    let is_open = sentence.is_some() && span + 1 != end;
    (!name.is_empty()).then(|| Test {
        name: name.into(),
        with_stop: is_open.then(|| whole.into()),
    })
}

/// The lines as the rule judges them.
pub fn tests(lines: &[Line], ran: &[RanTest]) -> Lines {
    let tests = lines.iter().map(|line| line.test(ran));
    tests.map(|test| test.map(String::from)).collect()
}
