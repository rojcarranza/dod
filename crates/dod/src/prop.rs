//! `dod prop`: property tests that are scripts. dod starts each one once for every text that it
//! makes from a fixed seed, and counts the texts that the script held for.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::time::Instant;

use dod_core::{Layer, Test, ToolRun, prop_test, tests_run};

use crate::command_line::{plain, tests_at};
use crate::runners::{self, CASES, Notes, Ran, SEED};
use crate::toolchain::text;

/// The files and folders of tests that a command names.
#[derive(Clone, PartialEq, Eq)]
pub struct Selection {
    paths: Vec<String>,
}

impl Selection {
    /// `words` are those after `dod prop`.
    pub fn parse(words: &[String]) -> Result<Self, String> {
        if let Some(option) = words.iter().find(|word| word.starts_with('-')) {
            return Err(format!("dod prop takes no option, and {option} is one"));
        }
        if words.is_empty() {
            return Err("it names no file or folder of tests".into());
        }
        let paths = words.iter().map(|word| tests_at(word));
        Ok(Self {
            paths: paths.collect::<Result<_, _>>()?,
        })
    }
}

/// The scripts that a command chooses, by their names from the root: a file that it names, and in a
/// folder each file that starts with `#!`.
pub fn list(root: &Path, selection: &Selection) -> Vec<String> {
    let mut tests: Vec<String> = Vec::new();
    for path in &selection.paths {
        let at = root.join(path);
        let mut found = match std::fs::read_dir(&at) {
            Ok(entries) => {
                let scripts = entries.flatten().filter(|entry| is_script(&entry.path()));
                scripts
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

fn is_script(path: &Path) -> bool {
    let mut start = [0; 2];
    let file = std::fs::File::open(path);
    file.and_then(|mut file| file.read_exact(&mut start))
        .is_ok_and(|()| start == *b"#!")
}

/// Runs each test until a text that it fails on. The log says which text that was.
pub fn run(root: &Path, selection: &Selection, notes: Notes) -> (Ran, String) {
    let timer = Instant::now();
    let texts = texts();
    let mut tests = Vec::new();
    let mut log = String::new();
    let mut said = BTreeMap::new();
    for path in &selection.paths {
        if !root.join(path).exists() {
            let why = format!("{path}: no such file or folder\n");
            log.push_str(&why);
            said.insert(path.clone(), why);
            tests.push((path.clone(), prop_test(&[])));
        }
    }
    for name in list(root, selection) {
        let mut held = Vec::new();
        for text in &texts {
            let ended = ask(&root.join(&name), root, text, notes);
            held.push(ended.is_ok());
            if let Err(printed) = ended {
                let quoted = quoted(text);
                let why = format!(
                    "input {} of {CASES} failed, and this runs it again: {name} {quoted}\n{printed}\n",
                    held.len()
                );
                log.push_str(&why);
                said.insert(name.clone(), why);
                break;
            }
        }
        tests.push((name, prop_test(&held)));
    }
    let ran = Ran {
        tests,
        said,
        milliseconds: timer.elapsed().as_millis() as u64,
    };
    (ran, log)
}

/// One run of a test, or what it printed when it did not end with 0.
fn ask(test: &Path, root: &Path, input: &str, notes: Notes) -> Result<(), String> {
    let mut command = runners::shell(test, root);
    notes.of_bash(&mut command);
    match command.arg(input).output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(format!("{}{}", text(&out), out.status)),
        Err(why) => Err(format!("it did not start: {why}")),
    }
}

/// A text as bash, zsh and ksh take it in a command.
fn quoted(text: &str) -> String {
    let letters = text.chars().map(|letter| match letter {
        '\n' => "\\n".into(),
        '\t' => "\\t".into(),
        '\'' | '\\' => format!("\\{letter}"),
        _ => letter.to_string(),
    });
    format!("$'{}'", letters.collect::<String>())
}

/// The letters that a text is made of: each part has the same share of them. Most scripts go wrong
/// on white space, on a mark that a shell reads, or on a letter of more than one byte.
const LETTERS: [&str; 6] = [
    "abcdefghijklmnopqrstuvwxyz",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "0123456789",
    " \t\n",
    "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~",
    "\u{e9}\u{df}\u{416}\u{65e5}\u{1f600}\u{301}",
];

/// The texts that every test gets, in each run and on each system the same. The first is empty and
/// they grow from there, so that the first one a test fails on is a short one.
fn texts() -> Vec<String> {
    let mut random = Random(SEED);
    let text = |at: usize| {
        let length = if at == 0 {
            0
        } else {
            1 + random.below(1 + at / 4)
        };
        let mut letter = || {
            let letters: Vec<char> = LETTERS[random.below(LETTERS.len())].chars().collect();
            letters[random.below(letters.len())]
        };
        (0..length).map(|_| letter()).collect()
    };
    (0..CASES).map(text).collect()
}

/// SplitMix64. The standard library's own source of random numbers takes no seed.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut number = self.0;
        number = (number ^ (number >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        number = (number ^ (number >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        number ^= number >> 31;
        (number % end as u64) as usize
    }
}

/// `dod prop` by itself, with paths from the folder it runs in: what each test gave, and whether
/// the layer would pass with them.
pub fn report(selection: &Selection) -> Result<(String, bool), String> {
    let root = std::env::current_dir().map_err(|why| why.to_string())?;
    let (ran, log) = run(&root, selection, Notes::default());
    let mut out = String::new();
    for (name, test) in &ran.tests {
        let result = if test.passed { "pass" } else { "fail" };
        out.push_str(&format!(
            "{name}: {result}: inputs it held for: {} of {CASES}\n",
            test.cases
        ));
    }
    if ran.tests.is_empty() {
        out.push_str("no test ran: no file there starts with `#!`\n");
    }
    out.push_str(&log);
    let tests: Vec<Test> = ran.tests.iter().map(|(_, test)| *test).collect();
    let passed = tests_run(Layer::Property, Some(&tests)) == Some(ToolRun::Clean);
    Ok((out, passed))
}
