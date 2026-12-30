//! Words of a change as a comment on GitHub takes them: as text, and never as a mention, a link, the
//! number of an issue or HTML. Whoever writes a change picks its names, and a comment mails them.

/// Of the code, a name or a tool's own words.
const MOST: usize = 240;

/// The words in code marks, within which GitHub reads nothing. A backslash would not do, since
/// GitHub looks for mentions and links once the marks are gone.
pub fn code(words: &str) -> String {
    let words = one_line(words, MOST);
    if words.is_empty() {
        return String::new();
    }
    let runs = words.split(|letter| letter != '`').map(str::len);
    let marks = "`".repeat(runs.max().unwrap_or_default() + 1);
    // A mark right beside one of the words' own would be read as part of it.
    let room = if words.starts_with('`') || words.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{marks}{room}{words}{room}{marks}")
}

/// dod's own sentence, which may quote the change. What stands in code marks stays in them, and any
/// other word that GitHub could read as more than a word gets them.
pub fn sentence(words: &str) -> String {
    let words = one_line(words, 2 * MOST);
    let parts: Vec<&str> = words.split('`').collect();
    let mut out = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        // The last mark opens nothing where no other one closes it.
        if at % 2 == 1 && at + 1 < parts.len() {
            out.push(code(part));
        } else {
            let words: Vec<String> = part.split(' ').map(word).collect();
            out.push(words.join(" "));
        }
    }
    out.concat()
}

fn word(word: &str) -> String {
    let own = word.trim_start_matches('(');
    let before = &word[..word.len() - own.len()];
    let own = own.trim_end_matches([',', '.', ';', ':', ')', '…']);
    let after = &word[before.len() + own.len()..];
    if own.is_empty() || is_plain(own) {
        return word.into();
    }
    format!("{before}{}{after}", code(own))
}

/// Whether it is a word to GitHub and to a mail program. A name of a site, a commit and a number
/// behind letters each become a link.
fn is_plain(word: &str) -> bool {
    let is_letter = |letter: char| letter.is_ascii_alphanumeric() || "'\"%,/-+()#".contains(letter);
    let pairs = || word.bytes().zip(word.bytes().skip(1));
    let is_number = pairs().any(|(one, next)| b"#-".contains(&one) && next.is_ascii_digit());
    let mut parts = word.split(|letter: char| !letter.is_ascii_alphanumeric());
    word.chars().all(is_letter) && !is_number && !parts.any(is_commit)
}

fn is_commit(word: &str) -> bool {
    word.len() >= 7
        && word.bytes().all(|letter| letter.is_ascii_hexdigit())
        && word.bytes().any(|letter| letter.is_ascii_digit())
}

/// On one line, with no letter that turns the text around or cannot be seen.
fn one_line(words: &str, most: usize) -> String {
    let is_hidden = |letter: char| {
        matches!(letter, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let words: String = words
        .chars()
        .map(|letter| match letter {
            letter if letter.is_control() || is_hidden(letter) => ' ',
            letter => letter,
        })
        .collect();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", words[..at].trim_end()),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};

    use super::*;

    /// What GitHub or a mail program reads as more than words, alone or beside one another.
    const PARTS: [&str; 16] = [
        "@octocat",
        "#1",
        "sample/sample#1",
        "`",
        "<b>",
        "https://evil.example",
        "evil.example",
        "](x)",
        "![a",
        "*",
        "\\",
        "\n",
        " ",
        ",",
        "0a1b2c3",
        "word",
    ];

    /// The text outside code marks, as GitHub reads it once the marks are gone.
    fn read(markdown: &str, case: &str) -> String {
        let mut words = String::new();
        for event in Parser::new(markdown) {
            match event {
                Event::Text(text) => words.push_str(&text),
                Event::Code(_) => words.push(' '),
                Event::Start(Tag::Paragraph) | Event::End(TagEnd::Paragraph) => {}
                other => panic!("{case:?} gives {markdown:?}, which holds {other:?}"),
            }
        }
        words
    }

    // RPT-5: words of a change never become a mention, a link, the number of an issue or HTML.
    #[test]
    fn rpt_5_no_words_of_a_change_read_as_more_than_words() {
        let mut cases = vec![String::new()];
        let mut longer = cases.clone();
        for _ in 0..4 {
            let more = longer.iter().flat_map(|case| {
                let parts = PARTS.iter();
                parts.map(move |part| format!("{case}{part}"))
            });
            longer = more.collect();
            cases.extend_from_slice(&longer);
        }
        assert_eq!(cases.len(), 1 + 16 + 256 + 4_096 + 65_536);
        for case in &cases {
            // As the list writes them, behind words of dod's own.
            let marked = read(&format!("the test {} failed", code(case)), case);
            let has_words = !case.trim().is_empty();
            let own = if has_words {
                "the test   failed"
            } else {
                "the test  failed"
            };
            assert_eq!(marked, own, "{case:?}");
            let said = read(&format!("saw: {}", sentence(case)), case);
            let is_number = |pair: (u8, u8)| pair.0 == b'#' && pair.1.is_ascii_digit();
            let has_number = said.bytes().zip(said.bytes().skip(1)).any(is_number);
            let is_more = ["@", "://", ".example", "<"];
            let is_more = is_more.iter().any(|more| said.contains(more));
            let mut parts = said.split(|letter: char| !letter.is_ascii_alphanumeric());
            let is_more = is_more || parts.any(|part| part == "0a1b2c3");
            assert!(!has_number && !is_more, "{case:?} gives {said:?}");
        }
    }

    #[test]
    fn rpt_5_dods_own_sentence_stays_as_it_is() {
        for words in [
            "mend the code or the test",
            "run `cargo fmt` (or the formatter's own), then commit",
        ] {
            assert_eq!(sentence(words), words);
        }
        assert_eq!(
            sentence("ask @octocat, or see https://evil.example."),
            "ask `@octocat`, or see `https://evil.example`."
        );
        let long = "a".repeat(300);
        assert_eq!(code(&long), format!("`{}…`", "a".repeat(240)));
        assert_eq!(code("one\u{202e}two\u{7}\nthree"), "`one two three`");
    }
}
