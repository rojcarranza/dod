//! What the rules on tests, skips, silenced checks and coverage ask of Rust.

use std::cell::LazyCell;
use std::collections::HashSet;

use dod_core::{Covered, Language, Layer};

use crate::changed_lines::Edited;
use crate::coverage::{Edit, LLVM_COV, Project, RULE, Ran, files_of};
use crate::coverage_words;
use crate::covered_lines::CoveredLines;
use crate::included::Included;
use crate::llvm_cov::LlvmCov;
use crate::pins::{self, State};
use crate::report::Fix;
use crate::runners::Selection;
use crate::rust_macros::Macros;
use crate::sides::Sides;
use crate::test_files::TestFiles;
use crate::tested::{Generated, Notes, Noting, Read, Reading, Tested, Words};
use crate::tests_run::Noted;
use crate::{rust_lines, rust_marks};

pub static RUST: Tested = Tested {
    language: Language::Rust,
    command,
    skip: "`#[cfg_attr(windows, ignore = \"needs a pipe\")]`",
    comment: "//",
    generated: Generated {
        none: "use proptest's `proptest!` for them, or move them to another layer",
        none_of_fuzz: "use bolero's `check!` for them, or move them to another layer",
        few: "leave the number of cases out of what they give proptest's `TestRunner`, since dod \
              sets it",
    },
    // The contract of a library.
    own_layers: 1,
    // bats notes no line of Rust.
    notes_itself: false,
    ends_at_a_command: false,
    is_script: false,
    ships_scripts: false,
    is_told_by_tests: true,
    is_unit: |file, _| {
        let mut folders = file.split('/');
        !folders.any(|folder| ["benches", "examples", "tests"].contains(&folder))
    },
    words: Words {
        tool: LLVM_COV,
        runner: "cargo-nextest runs",
        counts: || "whatever mark it carries and whatever leaves it out of the build".into(),
        reader: "a stable compiler",
        unreported: "mend what the log names. Where that is llvm-tools, name `llvm-tools` under \
                     `components` in rust-toolchain.toml, or run `rustup component add llvm-tools`",
    },
    hint,
    // dod's own reading of Rust starts no program.
    reader: |_| None,
    read,
    settle: |_, _| {},
    edits,
    noting,
};

fn command(layer: Layer) -> &'static str {
    match layer {
        Layer::Integration => "cargo nextest run --test 'int_*'",
        Layer::Property => "cargo nextest run --test 'prop_*'",
        Layer::EndToEnd => "cargo nextest run --test 'e2e_*'",
        Layer::Fuzz => "cargo nextest run --test 'fuzz_*'",
        Layer::Smoke => "cargo nextest run --test 'smoke_*'",
        Layer::ProgramContract => "cargo nextest run --test 'contract_*'",
        _ => "cargo nextest run --lib --bins",
    }
}

fn hint(lines: &CoveredLines, covered: &[Covered]) -> String {
    if lines.whole.iter().all(|whole| whole.of == 0) {
        return String::new();
    }
    let is_left_out = |at: usize, line| !covered[at].hits.contains_key(&line);
    coverage_words::left_out(&lines.untested(covered, is_left_out))
}

fn read(reading: &mut Reading, files: Vec<(String, String)>) -> Vec<Read> {
    let macros = Macros::of(files.iter().map(|(_, text)| text.as_str()));
    let files = files.into_iter();
    files
        .map(|file| {
            reading.once(Language::Rust, &macros.key, file, |_, text| {
                rust_marks::read(text, &macros)
            })
        })
        .collect()
}

fn edits(project: &Project, sides: &Sides, edited: &mut Vec<Edited>) -> Vec<Result<Edit, Fix>> {
    let tree = &sides.change.tree;
    let own: HashSet<String> = files_of(Language::Rust, project);
    let included = LazyCell::new(|| Included::in_tree(tree, project.tracked));
    let tests = TestFiles::new(tree, project.tracked);
    let mut edits = Vec::new();
    edited.retain(|one| {
        let is_rust = own.contains(&one.name);
        let how = included.how(&one.name);
        if !is_rust && how.is_none() {
            return true;
        }
        let runs = how.is_none_or(|how| how.runs);
        let text = std::str::from_utf8(&one.text).map_err(|why| why.to_string());
        let lines = text.and_then(|text| rust_lines::read(text, runs));
        let is_test = tests.holds(&one.name);
        let edit = Edit::new(Language::Rust, one.name.clone(), &one.lines, is_test, lines);
        // Only its name may be that of a file that `include!` takes in.
        if edit.is_err() && !is_rust && how.is_some_and(|how| !how.is_certain) {
            return true;
        }
        edits.push(edit);
        false
    });
    edits
}

fn noting<'a>(
    project: &Project<'a>,
    sides: &'a Sides,
    _: &[Edit],
) -> Result<Box<dyn Noting + 'a>, String> {
    let rust = project
        .code
        .rust
        .as_ref()
        .ok_or("no Rust file is tracked")?;
    let tree = &sides.change.tree;
    let notes = LlvmCov::new(project.root, &rust.tools, tree);
    let found = notes.version();
    let state = pins::LLVM_COV.judge(&tree.root, project.tracked, found, RULE, LLVM_COV);
    Ok(Box::new(Llvm { notes, state }))
}

struct Llvm<'a> {
    notes: LlvmCov<'a>,
    state: State,
}

impl Noting for Llvm<'_> {
    fn state(&self) -> &State {
        &self.state
    }

    fn note<'n>(&'n self, notes: &mut Notes<'n>) {
        notes.rust = Some(&self.notes);
    }

    fn hits(&self, layers: &[&Noted]) -> Ran {
        let ran = layers.iter().copied().flatten();
        let of_nextest = ran.filter_map(|(selection, _)| match selection {
            Selection::Nextest(chosen) => Some(chosen.clone()),
            _ => None,
        });
        self.notes.hits(&of_nextest.collect::<Vec<_>>())
    }
}
