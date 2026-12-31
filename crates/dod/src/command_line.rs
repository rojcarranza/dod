//! Splits a command into its words as a shell does. dod starts no shell for it, so whatever only a
//! shell can do is refused: one could end with `|| true`.

use std::path::{Component, Path, PathBuf};

pub fn words(command: &str) -> Result<Vec<String>, String> {
    const SHELL: &str = "|&;<>()$`\\#~\n";
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut letters = command.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\'' | '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match letters.next() {
                        None => return Err(format!("it has a {letter} with no end")),
                        Some(end) if end == letter => break,
                        // A shell reads these between double quotes too.
                        Some(inside @ ('$' | '`' | '\\')) if letter == '"' => {
                            return Err(format!("it holds {inside}, which needs a shell"));
                        }
                        Some(inside) => word.push(inside),
                    }
                }
            }
            letter if SHELL.contains(letter) => {
                return Err(format!("it holds {letter}, which needs a shell"));
            }
            letter if letter.is_whitespace() => words.extend(word.take()),
            letter => word.get_or_insert_default().push(letter),
        }
    }
    words.extend(word);
    Ok(words)
}

/// The words of a line that no shell reads. What stands between quotes is one word, or part of one.
pub fn plain_words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let (mut word, mut quote) = (None::<String>, None);
    for letter in line.chars() {
        match (letter, quote) {
            (_, Some(end)) if letter == end => quote = None,
            ('\'' | '"', None) => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (_, None) if letter.is_whitespace() => words.extend(word.take()),
            _ => word.get_or_insert_default().push(letter),
        }
    }
    words.extend(word);
    words
}

/// Whether a path names something outside the folder it starts from.
pub fn leads_out(path: &Path) -> bool {
    path.is_absolute() || path.components().any(|part| part == Component::ParentDir)
}

/// A file or folder of tests that a command names.
pub fn tests_at(word: &str) -> Result<String, String> {
    if let Some(letter) = word.chars().find(|letter| "*?[{".contains(*letter)) {
        return Err(format!(
            "{word} holds {letter}, which needs a shell. Name the folder"
        ));
    }
    if leads_out(Path::new(word)) {
        return Err(format!("{word} leads out of the project"));
    }
    Ok(plain(Path::new(word)))
}

/// What a command names after a runner that takes no option.
pub fn all_tests_at(runner: &str, words: &[String]) -> Result<Vec<String>, String> {
    if let Some(option) = words.iter().find(|word| word.starts_with('-')) {
        return Err(format!("{runner} takes no option, and {option} is one"));
    }
    if words.is_empty() {
        return Err("it names no file or folder of tests".into());
    }
    words.iter().map(|word| tests_at(word)).collect()
}

/// Whether a file is one of these paths, or stands below one that is a folder.
pub fn is_at(file: &str, paths: &[String]) -> bool {
    paths.iter().any(|path| {
        let path = path.trim_start_matches("./").trim_end_matches('/');
        let below = file.strip_prefix(path);
        path == "." || below.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// The tests at these paths, by their names from the root: a file that is named, and in a folder
/// each file that `is_test`.
pub fn found(root: &Path, paths: &[String], is_test: fn(&Path) -> bool) -> Vec<String> {
    let mut tests: Vec<String> = Vec::new();
    for path in paths {
        let at = root.join(path);
        let mut found = match std::fs::read_dir(&at) {
            Ok(entries) => {
                let there = entries.flatten().filter(|entry| is_test(&entry.path()));
                there
                    .map(|entry| plain(&Path::new(path).join(entry.file_name())))
                    .collect()
            }
            Err(_) if at.exists() => vec![path.clone()],
            Err(_) => Vec::new(),
        };
        found.sort();
        found.retain(|test| !tests.contains(test));
        tests.extend(found);
    }
    tests
}

/// A path written the one way, whatever `./` or `/` stands at its ends, so that one test has one
/// name.
pub fn plain(path: &Path) -> String {
    let parts = path.components().filter(|part| *part != Component::CurDir);
    match parts.collect::<PathBuf>().to_string_lossy() {
        path if path.is_empty() => ".".into(),
        path => path.into_owned(),
    }
}
