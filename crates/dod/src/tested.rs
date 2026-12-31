//! Each language whose tests, skips, silenced checks and coverage dod judges. A language joins those
//! rules here, with a file of its own such as `shell_tests`, and what the rules share names none.

use std::collections::HashMap;
use std::process::Command;

use dod_core::{Covered, Language, Layer};

use crate::adapters::Adapters;
use crate::bash_trace::BashTrace;
use crate::changed_lines::Edited;
use crate::coverage::{Edit, Project, Ran};
use crate::covered_lines::CoveredLines;
use crate::layer_table::Command as Named;
use crate::llvm_cov::LlvmCov;
use crate::marks::Source;
use crate::pins::{Pinned, State};
use crate::python_watch::Watch;
use crate::report::Fix;
use crate::sides::{Sides, Tree};
use crate::sources::Files;
use crate::tests_run::Noted;
use crate::{contract, nextest_config, pytest_settings, python_tests, rust_tests, shell_tests};

/// In the order of the report. Rust comes first, and so it is the last to say which edited files it
/// holds: `include!` takes in a file of any name.
pub const TESTED: [&Tested; 3] = [
    &rust_tests::RUST,
    &shell_tests::SHELL,
    &python_tests::PYTHON,
];

pub fn of(language: Language) -> &'static Tested {
    let own = TESTED.into_iter().find(|one| one.language == language);
    own.unwrap_or(FALLBACK)
}

/// The language of the examples for a project that has no file in any of these.
const FALLBACK: &Tested = &shell_tests::SHELL;

/// The language whose commands a refusal gives as examples.
pub fn of_project(holds: impl Fn(Language) -> bool) -> &'static Tested {
    let mut tested = TESTED.into_iter();
    tested.find(|one| holds(one.language)).unwrap_or(FALLBACK)
}

/// What the shared rules ask of one language.
pub struct Tested {
    pub language: Language,
    /// The command of a layer, as a project in this language may name it.
    pub command: fn(Layer) -> &'static str,
    /// How a skip says when it holds and why.
    pub skip: &'static str,
    /// What starts a comment.
    pub comment: &'static str,
    pub generated: Generated,
    /// How many layers no other language has.
    pub own_layers: usize,
    /// Whether its programs note the lines that they run, whichever runner started them.
    pub notes_itself: bool,
    /// Whether a command that fails ends the test that holds it.
    pub ends_at_a_command: bool,
    /// Whether any file of it may be started as it stands, also without a `#!` line.
    pub is_script: bool,
    /// Whether a project may ship its files as programs, with no build.
    pub ships_scripts: bool,
    /// Whether a deleted file of it is told by its tests alone.
    pub is_told_by_tests: bool,
    /// Whether a file holds unit tests, given the files and folders that the unit layer runs.
    pub is_unit: fn(&str, &[String]) -> bool,
    pub words: Words,
    /// What a refusal adds on why lines may read as untested that a test meant to run.
    pub hint: fn(&CoveredLines, &[Covered]) -> String,
    /// What reads its sources for dod, where that has to be the pinned one.
    pub reader: fn(&Adapters) -> Option<Reader>,
    /// What each of these sources of one side holds, by its name and its text.
    pub read: Reads,
    /// What only all the files of a side together tell.
    pub settle: fn(&mut Files, &Tree),
    /// Takes the edited files that it holds, and gives their lines.
    pub edits: Edits,
    /// What says which lines of these files the tests run.
    pub noting: Notings,
}

type Reads = fn(&mut Reading, Vec<(String, String)>) -> Vec<Read>;
type Edits = fn(&Project, &Sides, &mut Vec<Edited>) -> Vec<Result<Edit, Fix>>;
type Notings = for<'a> fn(&Project<'a>, &'a Sides, &[Edit]) -> Result<Box<dyn Noting + 'a>, String>;

/// What mends a test of a layer that takes generated inputs.
pub struct Generated {
    /// Where a property test takes none, and a fuzz test takes none.
    pub none: &'static str,
    pub none_of_fuzz: &'static str,
    /// Where it takes too few.
    pub few: &'static str,
}

/// How the coverage rule speaks of a language.
pub struct Words {
    /// The tool that says which lines ran.
    pub tool: &'static str,
    /// What has to run the tests.
    pub runner: &'static str,
    /// What does not keep a line from counting, after "a line that no test ran counts as untested".
    pub counts: fn() -> String,
    /// What has to take the syntax of a file.
    pub reader: &'static str,
    /// What mends a tool that gave no report.
    pub unreported: &'static str,
}

/// The program that reads the sources of a language, with the version that would run.
pub struct Reader {
    pub pinned: &'static Pinned<'static>,
    pub tool: &'static str,
    pub version: Result<String, String>,
}

pub type Read = (String, String, Result<Source, String>);

/// What the sources of one side are read with.
pub struct Reading<'a> {
    pub code: &'a Adapters<'a>,
    pub tree: &'a Tree,
    /// What each text holds, by its language and what else it is read by. Most of them stand on
    /// both sides.
    pub known: &'a mut HashMap<(Language, String, String), Result<Source, String>>,
}

impl Reading<'_> {
    /// Reads one text, unless one like it was read before. `beside` is what else it is read by.
    pub fn once(
        &mut self,
        language: Language,
        beside: &str,
        (name, text): (String, String),
        read: impl FnOnce(&str, &str) -> Result<Source, String>,
    ) -> Read {
        let key = (language, beside.to_string(), text);
        let source = match self.known.get(&key) {
            Some(known) => known.clone(),
            None => {
                let source = read(&name, &key.2);
                self.known.insert(key.clone(), source.clone());
                source
            }
        };
        (name, key.2, source)
    }
}

/// What says which lines in one language the tests run.
pub trait Noting {
    fn state(&self) -> &State;

    /// Has the runners note those lines from now on.
    fn note<'n>(&'n self, notes: &mut Notes<'n>);

    /// The lines that ran in these layers, by file, or why nobody knows.
    fn hits(&self, layers: &[&Noted]) -> Ran;

    /// The other files of the project, each with every line that is judged, where the tool names
    /// none that no test reached.
    fn others(&self) -> Option<&[Edit]> {
        None
    }

    /// Whether the tool can say nothing of a file, whatever ran it.
    fn is_untold(&self, _name: &str) -> bool {
        false
    }
}

/// What notes the lines that the tests run, in each language whose coverage is judged.
#[derive(Clone, Copy, Default)]
pub struct Notes<'a> {
    /// What cargo-nextest builds the tests with.
    pub rust: Option<&'a LlvmCov<'a>>,
    pub shell: Option<&'a BashTrace>,
    pub python: Option<&'a Watch>,
}

impl Notes<'_> {
    /// Has every program that a command starts, itself or through others, note what it runs.
    pub fn follow(self, command: &mut Command) {
        if let Some(trace) = self.shell {
            trace.follow(command);
        }
        if let Some(watch) = self.python {
            watch.follow(command);
        }
    }

    /// Stops the notes that slow a test down, but for those of these languages. Rust's stay: a
    /// build without them is another one, which takes longer than they do.
    pub fn keep(&mut self, languages: &[Language]) {
        self.shell = self.shell.filter(|_| languages.contains(&Language::Shell));
        self.python = self
            .python
            .filter(|_| languages.contains(&Language::Python));
    }
}

/// Whether a test of this command that runs a line of the language has it noted.
pub fn is_noted(language: Language, command: &Named) -> bool {
    let runner = command.selection.as_ref().and_then(|one| one.language());
    runner == Some(language) || of(language).notes_itself
}

/// Takes out of a side's settings of its test runners, each in its language, what would leave a
/// test out or count a failed one as passed. Returns what dod took out, for the report, and adds
/// each setting that has a failed test run again to `retries`, with its file.
pub fn seal(
    tree: &Tree,
    retries: &mut Vec<(String, String)>,
) -> Result<Vec<(Language, String)>, String> {
    let mut taken = nextest_config::seal(tree, retries)?;
    taken.extend(contract::seal(tree)?);
    let of_rust = taken.into_iter().map(|saw| (Language::Rust, saw));
    let of_python = pytest_settings::seal(tree, retries)?.into_iter();
    let of_python = of_python.map(|saw| (Language::Python, saw));
    Ok(of_rust.chain(of_python).collect())
}
