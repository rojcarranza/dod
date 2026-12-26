//! What dod reads in the sources of tests and of code: skips, silenced checks, focus markers, retry
//! settings, and what each test does.

use std::collections::BTreeSet;

/// Something that a source holds, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// As the source writes it, such as `#[allow(dead_code)]`.
    pub what: String,
    /// Its line, counted from 1.
    pub at: usize,
    /// What it is about, such as `fn one`. With `what` it tells the same exception on both sides.
    pub on: String,
    /// What a skip lacks, such as a reason.
    pub lacks: Option<&'static str>,
}

/// A test, or another function that one may call.
#[derive(Clone, Debug, Default)]
pub struct Function {
    /// The names of its modules and its own.
    pub path: Vec<String>,
    pub at: usize,
    /// Its whole code without comments, which tells whether a change edits it.
    pub code: String,
    pub is_test: bool,
    /// Whether only tests are built with it.
    pub is_for_tests: bool,
    /// Whether it fails by itself when something is wrong.
    pub checks: bool,
    /// Whether it does so by an assertion, which a function that tests do not own may hold too.
    pub asserts: bool,
    /// For Rust every name in it, some of which are of functions that it calls. For Shell the
    /// commands that end it when they fail.
    pub mentions: BTreeSet<String>,
    /// The lines where it waits a fixed time.
    pub sleeps: Vec<usize>,
    /// The lines where it starts a program.
    pub starts: Vec<usize>,
}

impl Function {
    pub fn name(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Source {
    pub skips: Vec<Place>,
    pub silenced: Vec<Place>,
    pub focus: Vec<Place>,
    pub retries: Vec<Place>,
    pub functions: Vec<Function>,
}

impl Source {
    pub fn tests(&self) -> impl Iterator<Item = &Function> {
        self.functions.iter().filter(|function| function.is_test)
    }
}
