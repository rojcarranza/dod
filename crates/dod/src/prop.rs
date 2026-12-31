//! `dod prop`: property and fuzz tests that are scripts. dod starts each one once for every input
//! that it makes from a fixed seed, and counts the inputs that the script held for.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::Instant;

use dod_core::{Layer, Test, ToolRun, prop_test, tests_run};

use crate::command_line::{all_tests_at, found};
use crate::inputs;
use crate::runners::{self, CASES, Ran};
use crate::tested::Notes;
use crate::toolchain::text;

/// The option that has each test read raw bytes.
const BYTES: &str = "--bytes";

/// The files and folders of tests that a command names.
#[derive(Clone, PartialEq, Eq)]
pub struct Selection {
    paths: Vec<String>,
    /// Whether each test reads raw bytes, in place of being given a text.
    is_bytes: bool,
}

impl Selection {
    /// `words` are those after `dod prop`.
    pub fn parse(words: &[String]) -> Result<Self, String> {
        let is_bytes = words.first().is_some_and(|word| word == BYTES);
        let paths = all_tests_at("dod prop", &words[is_bytes.into()..])?;
        Ok(Self { paths, is_bytes })
    }
}

/// What a test gets: a text as its one argument, or raw bytes on its standard input. An argument
/// cannot hold a byte of zero.
enum Input {
    Text(String),
    Bytes(Vec<u8>),
}

/// The scripts that a command chooses: in a folder, each file that starts with `#!`.
pub fn list(root: &Path, selection: &Selection) -> Vec<String> {
    found(root, &selection.paths, is_script)
}

pub fn is_script(path: &Path) -> bool {
    let mut start = [0; 2];
    let file = std::fs::File::open(path);
    file.and_then(|mut file| file.read_exact(&mut start))
        .is_ok_and(|()| start == *b"#!")
}

/// Runs each test until an input that it fails on. The log says which input that was.
pub fn run(root: &Path, selection: &Selection, notes: Notes) -> (Ran, String) {
    let timer = Instant::now();
    let inputs: Vec<Input> = if selection.is_bytes {
        inputs::bytes().into_iter().map(Input::Bytes).collect()
    } else {
        inputs::texts().into_iter().map(Input::Text).collect()
    };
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
        for input in &inputs {
            let ended = ask(&root.join(&name), root, input, notes);
            held.push(ended.is_ok());
            if let Err(printed) = ended {
                let why = format!(
                    "input {} of {CASES} failed, and this runs it again: {}\n{printed}\n",
                    held.len(),
                    again(&name, input)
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
        ..Ran::none()
    };
    (ran, log)
}

/// One run of a test, or what it printed when it did not end with 0.
fn ask(test: &Path, root: &Path, input: &Input, notes: Notes) -> Result<(), String> {
    let mut command = runners::shell(test, root);
    notes.follow(&mut command);
    let out = match input {
        Input::Text(text) => command.arg(text).output(),
        Input::Bytes(bytes) => fed(&mut command, bytes),
    };
    match out {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(format!("{}{}", text(&out), out.status)),
        Err(why) => Err(format!("it did not start: {why}")),
    }
}

/// Runs a command with these bytes on its standard input, which it need not read.
fn fed(command: &mut Command, bytes: &[u8]) -> std::io::Result<Output> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child: Child = command.spawn()?;
    let input = child.stdin.take();
    // From a thread of its own: a script that prints before it reads would wait for dod to read,
    // while dod waits for it.
    std::thread::scope(|threads| {
        threads.spawn(|| input.map(|mut input| input.write_all(bytes)));
        child.wait_with_output()
    })
}

/// The command that gives a test the same input again.
fn again(name: &str, input: &Input) -> String {
    match input {
        Input::Text(text) => format!("{name} {}", quoted(text)),
        Input::Bytes(bytes) => {
            let bytes = bytes.iter().map(|byte| format!("\\{byte:03o}"));
            format!("printf '{}' | {name}", bytes.collect::<String>())
        }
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

/// `dod prop` by itself, with paths from the folder it runs in: what each test gave, and whether
/// the layer that has such tests would pass with them.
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
    let layer = if selection.is_bytes {
        Layer::Fuzz
    } else {
        Layer::Property
    };
    let passed = tests_run(layer, Some(&tests)) == Some(ToolRun::Clean);
    Ok((out, passed))
}
