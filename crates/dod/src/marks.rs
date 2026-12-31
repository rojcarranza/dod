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
    /// The macro that may leave it out of the build, where it would be a test without that. It is
    /// then none.
    pub left_out_by: Option<String>,
    /// Whether it passes when it panics.
    pub should_panic: bool,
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

/// What gives `skip` another meaning in a Shell script than that of bats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Brought {
    /// A function of that name.
    Skip,
    /// A file that may hold one.
    File(Loaded),
}

/// A file that a Shell script takes in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    /// Its path, or the end of it that stands after a variable.
    pub path: String,
    pub is_whole: bool,
    /// Whether `load` of bats finds it, which looks beside the test and may add `.bash`.
    pub is_by_bats: bool,
}

/// How a Shell script comes by the meaning of `skip`.
#[derive(Clone, Debug, Default)]
pub struct Meanings {
    /// What surely gave it another one before each skip of the source, by the skip's place there.
    pub of_skips: Vec<Vec<Brought>>,
    /// What surely gives it another one in whatever takes the script in, or in the tests of a file.
    pub after: Vec<Brought>,
    /// Each file it may take in. `None` stands for one whose name only a run tells.
    pub loads: Vec<Option<Loaded>>,
}

/// A file that a Shell script takes in, where a directive tells shellcheck which one to read.
#[derive(Clone, Debug)]
pub struct Told {
    /// What `source=` names.
    pub named: String,
    pub loaded: Loaded,
    /// The directive, as an exception.
    pub place: Place,
}

#[derive(Clone, Debug, Default)]
pub struct Source {
    pub skips: Vec<Place>,
    pub meanings: Meanings,
    pub silenced: Vec<Place>,
    /// Which of these silence a check too, only the files of the project tell.
    pub told: Vec<Told>,
    pub focus: Vec<Place>,
    pub retries: Vec<Place>,
    pub functions: Vec<Function>,
}

impl Source {
    pub fn tests(&self) -> impl Iterator<Item = &Function> {
        self.functions.iter().filter(|function| function.is_test)
    }
}
