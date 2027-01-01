//! Which tracked files are code, and in what language: by extension, or by a `#!` first line.
//! Nothing a project writes about itself takes a file out.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use dod_core::{File, Language};

use crate::command_line::plain_words;
use crate::tested;

/// The languages whose code dod judges.
pub const JUDGED: [Language; 4] = [
    Language::Rust,
    Language::Shell,
    Language::Python,
    Language::Java,
];

/// What dod does not judge in one of them that `tested` does not name.
pub const UNTESTED: &str = "tests, skips, silenced checks and coverage";

/// The other ones.
const EXTENSIONS: &[(&str, &[&str])] = &[
    ("Batch", &["bat", "cmd"]),
    ("C", &["c", "h"]),
    ("C#", &["cs"]),
    ("C++", &["cc", "cpp", "cxx", "hh", "hpp", "hxx"]),
    ("Clojure", &["clj", "cljc", "cljs"]),
    ("Dart", &["dart"]),
    ("Elixir", &["ex", "exs"]),
    ("Erlang", &["erl"]),
    ("Fish", &["fish"]),
    ("Go", &["go"]),
    ("Haskell", &["hs"]),
    ("JavaScript", &["cjs", "js", "jsx", "mjs"]),
    ("Julia", &["jl"]),
    ("Kotlin", &["kt", "kts"]),
    ("Lean", &["lean"]),
    ("Lua", &["lua"]),
    ("Nix", &["nix"]),
    ("OCaml", &["ml", "mli"]),
    ("Objective-C", &["m", "mm"]),
    ("PHP", &["php"]),
    ("Perl", &["pl", "pm"]),
    ("PowerShell", &["ps1", "psm1"]),
    ("R", &["r"]),
    ("Ruby", &["rb"]),
    ("SQL", &["sql"]),
    ("Scala", &["scala"]),
    ("Svelte", &["svelte"]),
    ("Swift", &["swift"]),
    ("TLA+", &["tla"]),
    ("TypeScript", &["cts", "mts", "ts", "tsx"]),
    ("Vue", &["vue"]),
    ("Zig", &["zig"]),
    ("Zsh", &["zsh"]),
];

pub fn name(language: Language) -> &'static str {
    match language {
        Language::Rust => "Rust",
        Language::Shell => "Shell",
        Language::Python => "Python",
        Language::Java => "Java",
    }
}

/// Whether dod judges the code in a language and leaves out what `UNTESTED` names.
pub fn is_in_part(language: &str) -> bool {
    let is_one = |of: &Language| name(*of) == language;
    JUDGED.iter().any(is_one) && !tested::TESTED.iter().any(|one| is_one(&one.language))
}

/// The language of a file by its ending alone. Rust's and Shell's tools take only small letters.
pub fn of_extension(extension: &str) -> Option<&'static str> {
    let file = File {
        path: format!(".{extension}"),
        program: None,
    };
    let judged = JUDGED.into_iter().find(|language| language.holds(&file));
    let small = extension.to_lowercase();
    let other = || EXTENSIONS.iter().find(|(_, all)| all.contains(&&*small));
    judged
        .map(name)
        .or_else(|| other().map(|(language, _)| *language))
}

/// The tracked files under a root, with what says which language each is in. A submodule is a
/// folder, whose files Git does not track here.
pub fn read(root: &Path, names: &[String]) -> Vec<File> {
    names
        .iter()
        .filter(|name| !root.join(name).is_dir())
        .map(|name| File {
            path: name.clone(),
            program: program(&root.join(name)).map(|program| unnumbered(&program).into()),
        })
        .collect()
}

pub fn only(language: Language, files: &[File]) -> Vec<String> {
    let files = files.iter().filter(|file| language.holds(file));
    files.map(|file| file.path.clone()).collect()
}

/// The non-blank lines of the tracked code, for each language.
pub fn lines(root: &Path, tracked: &[File]) -> BTreeMap<String, u64> {
    let mut lines = BTreeMap::new();
    for file in tracked {
        let path = root.join(&file.path);
        // A link may lead out of the project.
        if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            continue;
        }
        let Some(language) = language(file, || program(&path)) else {
            continue;
        };
        let text = std::fs::read(&path).unwrap_or_default();
        let count = text
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.trim_ascii().is_empty())
            .count();
        *lines.entry(language).or_insert(0) += count as u64;
    }
    lines
}

/// Whether each tracked file is code, in whatever language. A link whose name says that it is code
/// counts, since the code may stand outside the project.
pub fn code(root: &Path, tracked: &[File]) -> Vec<bool> {
    tracked
        .iter()
        .map(|file| of(root, file).is_some())
        .collect()
}

/// Whether a file is code, by its name and the bytes Git holds for it. One that only its capitals
/// keep from a tool is code too.
pub fn is_code(name: &str, content: &[u8]) -> bool {
    let program = named_program(&content[..content.len().min(FIRST_LINE)]);
    let file = File {
        path: name.to_lowercase(),
        program: program.as_deref().map(|program| unnumbered(program).into()),
    };
    language(&file, || program).is_some()
}

/// The language of a file by what it says of itself.
pub fn of(root: &Path, file: &File) -> Option<String> {
    language(file, || program(&root.join(&file.path)))
}

/// `program` gives the whole name of the one that the file's first line names.
fn language(file: &File, program: impl FnOnce() -> Option<String>) -> Option<String> {
    let judged = JUDGED.into_iter().find(|language| language.holds(file));
    let extension = Path::new(&file.path).extension().and_then(|e| e.to_str());
    if let Some(language) = judged.map(name).or_else(|| of_extension(extension?)) {
        return Some(language.into());
    }
    let language = match file.program.as_deref()? {
        "fish" => "Fish",
        "node" => "JavaScript",
        "perl" => "Perl",
        "pwsh" => "PowerShell",
        "ruby" => "Ruby",
        "zsh" => "Zsh",
        // An interpreter dod does not know keeps its whole name.
        _ => return Some(format!("{} script", applet(&program()?))),
    };
    Some(language.into())
}

/// A program's name with no version number.
pub fn unnumbered(program: &str) -> &str {
    applet(program).trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')
}

/// The program that busybox stands in for.
fn applet(program: &str) -> &str {
    program.strip_prefix("busybox ").unwrap_or(program)
}

/// How much of a file is read for its first line.
const FIRST_LINE: usize = 256;

/// The program that a script's first line names.
fn program(path: &Path) -> Option<String> {
    // A link's own file is read under its own name, or lies out of the project.
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return None;
    }
    let mut start = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(FIRST_LINE as u64).read_to_end(&mut start).ok()?;
    named_program(&start)
}

/// The name of the program that a `#!` line starts, with the word after it for busybox, which is
/// many programs in one.
pub fn named_program(start: &[u8]) -> Option<String> {
    let line = start.split(|byte| *byte == b'\n').next()?;
    let line = String::from_utf8_lossy(line);
    let mut words = plain_words(line.strip_prefix("#!")?).into_iter();
    let mut program = words.next().filter(|word| word.starts_with('/'))?;
    if program.ends_with("/env") {
        program = started_by_env(&mut words)?;
    }
    let name = program.rsplit('/').next()?;
    if name == "uv" {
        let ran = if runs_python(words) { "python" } else { name };
        return Some(ran.into());
    }
    match words.next() {
        Some(applet) if name == "busybox" => Some(format!("{name} {applet}")),
        _ if name.starts_with("pypy") => Some("python".into()),
        _ => Some(name.into()),
    }
}

/// Whether the words after `uv` have it run the file itself as a script of Python.
fn runs_python(words: impl Iterator<Item = String>) -> bool {
    let words: Vec<String> = words.collect();
    let has = |one: &str| words.iter().any(|word| word == one);
    has("run") && (has("--script") || has("-s"))
}

/// The first of the words after `env` that is no option of it, no value of one and no variable.
fn started_by_env(words: &mut impl Iterator<Item = String>) -> Option<String> {
    /// The options that take a value, in the same word or in the next one: GNU's, and P, L and U
    /// of BSD.
    const LETTERS: &str = "CLPUau";
    const NAMES: [&str; 3] = ["argv0", "chdir", "unset"];
    // What `-S` holds in its own word, which env reads like the words after it.
    let mut held = None;
    while let Some(word) = held.take().or_else(|| words.next()) {
        if let Some(option) = word.strip_prefix("--") {
            // GNU's env knows an option by the start of its name too.
            match option.split_once('=') {
                Some((name, text)) if "split-string".starts_with(name) => held = Some(text.into()),
                None if !option.is_empty() && NAMES.iter().any(|n| n.starts_with(option)) => {
                    words.next();
                }
                _ => {}
            }
        } else if let Some(letters) = word.strip_prefix('-') {
            let takes = letters.find(|letter| letter == 'S' || LETTERS.contains(letter));
            match takes.map(|at| letters[at..].split_at(1)) {
                Some(("S", text)) => held = Some(text.into()),
                Some((_, "")) => {
                    words.next();
                }
                _ => {}
            }
        } else if !word.is_empty() && !word.contains('=') {
            return Some(word);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // Row 2 of docs/wrong-passes.md, and the other ways to write it. GNU env 9.4 starts Bash for
    // each of these but those with `-a`, which came after it, and with BSD's `-P`, `-L` and `-U`.
    #[test]
    fn r9_the_first_line_names_the_program_behind_env() {
        for options in [
            "bash",
            "-S bash -e",
            "-Sbash",
            "-iS bash",
            "-S -u LANG bash",
            "-S-u LANG bash",
            "-S -uLANG bash",
            "-S -iu LANG bash",
            "-vS -u LANG -u LC_ALL bash",
            "-S --unset LANG bash",
            "-S --unset=LANG bash",
            "-S --un LANG bash",
            "-S -C / /bin/bash",
            "-S --chdir / bash",
            "-S --argv0 sh bash",
            "-S -a sh bash",
            "-S - bash",
            "-S -- bash",
            "-S -- A=1 bash",
            "-S A=1 B=2 bash -u",
            "-S \"bash\"",
            "-S -u 'LANG' A=\"b c\" bash",
            "--split-string=-u LANG bash",
            "-S --ignore-environment --debug bash",
            "-S -P /bin:/usr/bin bash",
            "-S -L root -U root bash",
        ] {
            let line = format!("#!/usr/bin/env {options}\necho a\n");
            let program = named_program(line.as_bytes());
            assert_eq!(program.as_deref(), Some("bash"), "{line}");
        }
        for (line, program) in [
            ("#!/usr/bin/env -S -u LANG busybox sh", Some("sh")),
            ("#!/usr/bin/env -S -u LANG python3", Some("python")),
            ("#!/usr/bin/env -S -u LANG", None),
            ("#!/usr/bin/env -u", None),
        ] {
            let named = named_program(line.as_bytes());
            assert_eq!(named.as_deref().map(unnumbered), program, "{line}");
        }
    }
}
