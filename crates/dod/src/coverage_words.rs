//! What the coverage rule says: how much ran, and what mends a change of which too little did.

use dod_core::{LEAST_PERCENT, Language, Share};

use crate::bash_trace::OLDEST;
use crate::covered_lines::Whole;
use crate::issues::and;
use crate::languages;
use crate::report::Fix;

pub const NO_CODE: &str = "the change adds no line of code in Rust or Shell";

pub fn told(Share { ran, of }: Share) -> String {
    format!(
        "a test ran {ran} of {of} changed lines of code ({}), and the target is 100%",
        percent(ran, of)
    )
}

/// The figure of the whole project, of each system that gave one.
pub fn whole(systems: &[Whole]) -> String {
    let noted: Vec<&Whole> = systems.iter().filter(|whole| whole.of > 0).collect();
    if noted.is_empty() {
        return "No line of the whole project was noted, which only a test that cargo-nextest runs \
                does"
            .into();
    }
    let figures = noted.iter().map(|Whole { system, ran, of }| {
        let on = match systems.len() {
            1 => String::new(),
            _ => format!(" on {system}"),
        };
        format!("{ran} of {of} ran{on} ({})", percent(*ran, *of))
    });
    let figures: Vec<String> = figures.collect();
    format!("Of the whole project's, {}", and(&figures))
}

/// Rounded down, so that 94.99% never reads as 95%.
pub fn percent(ran: usize, of: usize) -> String {
    let tenths = (ran * 1000).checked_div(of).unwrap_or(1000);
    format!("{}.{}%", tenths / 10, tenths % 10)
}

/// Lines such as `3, 5 to 8`.
pub fn ranges(lines: impl Iterator<Item = usize>) -> String {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for line in lines {
        match ranges.last_mut() {
            Some((_, last)) if *last + 1 == line => *last = line,
            _ => ranges.push((line, line)),
        }
    }
    let ranges = ranges.iter().map(|(first, last)| match last - first {
        0 => first.to_string(),
        _ => format!("{first} to {last}"),
    });
    ranges.collect::<Vec<_>>().join(", ")
}

/// `hint` says why lines may read as untested that a test meant to run.
pub fn too_few(language: Language, lines: Share, whole: &str, untested: &str, hint: &str) -> Fix {
    let (runner, counts) = match language {
        Language::Rust => (
            "cargo-nextest runs",
            "whatever mark it carries and whatever leaves it out of the build".into(),
        ),
        Language::Shell => (
            "a layer's command runs",
            format!(
                "whatever mark it carries. Only what Bash {} or later runs counts as run",
                release(OLDEST)
            ),
        ),
        Language::Python => ("a layer's command runs", "whatever mark it carries".into()),
    };
    Fix {
        saw: format!("{}. {whole}", told(lines)),
        cause: format!(
            "under {LEAST_PERCENT}% refuses, and a line that no test ran counts as untested \
             {counts}"
        ),
        write: format!(
            "a test that {runner} in the unit, integration or property layer and that reaches \
             these lines, or take them out: {untested}{hint}"
        ),
    }
}

pub fn left_out(lines: &str) -> String {
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "\nno build of these tests holds {lines}, so look for a `cfg`, a feature that is off, a \
         mark that turns coverage off, or a macro that drops its code\nno \
         coverage file names a line that `include!` puts inside a function, so have it take in \
         whole functions, or the value of a static"
    )
}

/// `within` names lines of command substitutions, and `not_bash` scripts for another shell.
pub fn unnoted(within: &str, not_bash: &str) -> String {
    let mut hint = String::new();
    if !within.is_empty() {
        hint.push_str(&format!(
            "\nBash names no line that it runs in a `$(...)` of more than one command, or in one \
             that it may pass over, such as inside `${{name:+...}}`, so move this code into a \
             function that the `$(...)` calls: {within}"
        ));
    }
    if !not_bash.is_empty() {
        hint.push_str(&format!(
            "\nno other shell than Bash says which lines it runs, so have the tests start these \
             with `bash`: {not_bash}"
        ));
    }
    hint
}

/// What a refusal adds where the change is the first to name a second one of the `systems`.
pub fn alone(systems: &[String]) -> &'static str {
    if systems.len() < 2 {
        return "";
    }
    "\nmain names no second system yet, so only what ran on this one counts. For lines that another \
     system runs, merge the `Systems:` line first, in a change of its own"
}

pub fn no_main(why: &str) -> Fix {
    Fix {
        saw: format!("main was not found: {why}"),
        cause: "coverage is judged on the lines that main does not have".into(),
        write: "fetch the branch main with its history, such as by `git fetch --unshallow` in a \
                shallow clone, then run dod check again"
            .into(),
    }
}

pub fn unread(language: Language, name: &str, why: &str) -> Fix {
    let takes = match language {
        Language::Rust => "a stable compiler",
        Language::Shell => "shfmt",
        Language::Python => "the Python that the project pins",
    };
    Fix {
        saw: format!(
            "{name} cannot be read as {}: {why}",
            languages::name(language)
        ),
        cause: "dod reads the syntax of each changed file to find the lines that are code".into(),
        write: format!("mend the file, or write it in syntax that {takes} takes"),
    }
}

pub fn too_old(found: &str) -> Fix {
    let oldest = release(OLDEST);
    Fix {
        saw: format!(
            "the tests need Bash {oldest} or later to say which lines they run, found {found}"
        ),
        cause: "an older one, such as the Bash of macOS, writes what it runs between what a \
                script prints, or cuts the names of the scripts short"
            .into(),
        write: format!("install Bash {oldest} or later, and have it first on the search path"),
    }
}

pub fn no_report(language: Language) -> Fix {
    let (tool, write) = match language {
        Language::Rust => (
            "cargo-llvm-cov",
            "mend what the log names. Where that is llvm-tools, name `llvm-tools` under \
             `components` in rust-toolchain.toml, or run `rustup component add llvm-tools`",
        ),
        Language::Shell => (
            "bashcov",
            "mend what the log names. Where that is a gem or Ruby itself, install bashcov anew \
             with the Ruby on the search path",
        ),
        Language::Python => ("coverage.py", "mend what the log names"),
    };
    Fix {
        saw: format!("{tool} gave no report of the lines that the tests ran"),
        cause: "a changed line counts as run only when that report says so".into(),
        write: write.into(),
    }
}

fn release((major, minor): (u32, u32)) -> String {
    format!("{major}.{minor}")
}
