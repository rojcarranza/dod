//! What the rules on tests, skips, silenced checks and coverage ask of Shell.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use dod_core::{Covered, File, Language, Layer};

use crate::bash_trace::{BashTrace, OLDEST};
use crate::bashcov::Bashcov;
use crate::changed_lines::Edited;
use crate::command_line::is_at;
use crate::coverage::{BASHCOV, Edit, Project, RULE, Ran, files_of};
use crate::coverage_words::{self as words, release};
use crate::covered_lines::CoveredLines;
use crate::marks::Source;
use crate::own_skips::is_bats;
use crate::pins::{self, State};
use crate::report::Fix;
use crate::sides::{Sides, Tree};
use crate::sources::Files;
use crate::tested::{Generated, Notes, Noting, Read, Reader, Reading, Tested, Words};
use crate::tests_run::Noted;
use crate::{kept_from, languages, own_skips, shell_lines, shell_marks, shell_tree, shfmt};

pub static SHELL: Tested = Tested {
    language: Language::Shell,
    command,
    skip: "`[ -e /dev/kvm ] || skip \"needs KVM\"`",
    comment: "#",
    generated: Generated {
        none: "write them as scripts that `dod prop` runs, or move them to another layer",
        none_of_fuzz: "write them as scripts that `dod prop --bytes` runs, or move them to \
                       another layer",
        few: "write them as scripts that `dod prop` runs, or move them to another layer",
    },
    own_layers: 0,
    notes_itself: true,
    ends_at_a_command: true,
    is_script: false,
    ships_scripts: true,
    is_told_by_tests: false,
    is_unit: is_at,
    words: Words {
        tool: BASHCOV,
        runner: "a layer's command runs",
        counts: || {
            format!(
                "whatever mark it carries. Only what Bash {} or later runs counts as run",
                release(OLDEST)
            )
        },
        reader: "shfmt",
        unreported: "mend what the log names. Where that is a gem or Ruby itself, install bashcov \
                     anew with the Ruby on the search path",
    },
    hint,
    reader: |code| {
        let shell = code.shell.as_ref()?;
        Some(Reader {
            pinned: &pins::SHFMT,
            tool: "shfmt",
            version: shfmt::version(shell),
        })
    },
    read,
    settle: |files: &mut Files, tree: &Tree| {
        own_skips::take_out(files);
        kept_from::silence(files, tree);
    },
    edits,
    noting,
};

fn command(layer: Layer) -> &'static str {
    match layer {
        Layer::Integration => "bats tests/integration",
        Layer::Property => "dod prop tests/property",
        Layer::EndToEnd => "bats tests/e2e",
        Layer::Fuzz => "dod prop --bytes tests/fuzz",
        Layer::Smoke => "bats tests/smoke",
        Layer::ProgramContract => "bats tests/contract",
        _ => "bats tests/unit",
    }
}

/// The untested lines that Bash may have run and does not name.
fn hint(lines: &CoveredLines, covered: &[Covered]) -> String {
    let is_within = |at: usize, line| {
        let mut ranges = lines.files[at].unnamed.iter();
        ranges.any(|(first, last)| (*first..=*last).contains(&line))
    };
    let within = lines.untested(covered, is_within);
    let others = lines.untested_files(covered, |at| lines.files[at].is_not_bash);
    words::unnoted(&within, &others.join(", "))
}

fn read(reading: &mut Reading, files: Vec<(String, String)>) -> Vec<Read> {
    let (code, tree) = (reading.code, reading.tree);
    let files = files.into_iter();
    files
        .map(|file| {
            let is_bats = is_bats(&file.0);
            let beside = if is_bats { "bats" } else { "" };
            reading.once(Language::Shell, beside, file, |name, text| {
                match &code.shell {
                    Some(shell) if is_bats || shell_marks::may_hold(text) => {
                        shell_tree::read(&shell.tools, &tree.root, name, |tree| {
                            Some(shell_marks::read(tree, text, is_bats))
                        })
                    }
                    _ => Ok(Source::default()),
                }
            })
        })
        .collect()
}

fn edits(project: &Project, sides: &Sides, edited: &mut Vec<Edited>) -> Vec<Result<Edit, Fix>> {
    let Some(shell) = &project.code.shell else {
        return Vec::new();
    };
    let own = files_of(Language::Shell, project);
    let taken = edited.extract_if(.., |one| own.contains(&one.name));
    taken
        .map(|one| {
            let lines = shell_lines::read(&shell.tools, &sides.change.tree.root, &one.name);
            let mut folders = Path::new(&one.name).parent().into_iter().flatten();
            let is_test = folders.any(|folder| folder == "test" || folder == "tests");
            let is_test = is_test || is_bats(&one.name);
            Edit::new(Language::Shell, one.name, &one.lines, is_test, lines)
        })
        .collect()
}

/// What notes the lines of Shell that the tests run.
struct Bash {
    trace: BashTrace,
    bashcov: Bashcov,
    state: State,
    root: PathBuf,
    /// Every line of the scripts that the change leaves as they are, for the project's own figure.
    others: Vec<Edit>,
    /// The scripts whose first line names another shell than Bash.
    not_bash: HashSet<String>,
}

fn noting<'a>(
    project: &Project<'a>,
    sides: &'a Sides,
    edits: &[Edit],
) -> Result<Box<dyn Noting + 'a>, String> {
    let shell = project
        .code
        .shell
        .as_ref()
        .ok_or("no Shell file is tracked")?;
    let tree = &sides.change.tree;
    let folder = tree.target().join("shell-coverage");
    let bashcov = Bashcov::new(project.root, folder.join("bashcov"));
    let found = bashcov.version();
    let mut state = pins::BASHCOV.judge(&tree.root, project.tracked, found, RULE, BASHCOV);
    if state.fix.is_none() {
        state.fix = bashcov.too_old().map(|found| words::too_old(&found));
    }
    let mut others = Vec::new();
    if state.fix.is_none() {
        for name in languages::only(Language::Shell, project.tracked) {
            let is_edit = edits.iter().any(|edit| edit.name == name);
            let path = tree.root.join(&name);
            // One that does not parse has the format check refuse.
            if !is_edit
                && path.symlink_metadata().is_ok_and(|kind| kind.is_file())
                && let Ok(lines) = shell_lines::read(&shell.tools, &tree.root, &name)
            {
                others.push(Edit::unchanged(name, lines));
            }
        }
    }
    let is_other = |file: &&File| {
        let program = file.program.as_deref();
        program.is_some_and(|program| !["bash", "bats"].contains(&program))
    };
    let not_bash = project.tracked.iter().filter(is_other);
    Ok(Box::new(Bash {
        trace: BashTrace::new(&folder)?,
        bashcov,
        state,
        root: tree.root.clone(),
        others,
        not_bash: not_bash.map(|file| file.path.clone()).collect(),
    }))
}

impl Noting for Bash {
    fn state(&self) -> &State {
        &self.state
    }

    fn note<'n>(&'n self, notes: &mut Notes<'n>) {
        notes.shell = Some(&self.trace);
    }

    fn hits(&self, _: &[&Noted]) -> Ran {
        self.bashcov.hits(&self.trace.read(&self.root)?)
    }

    fn others(&self) -> Option<&[Edit]> {
        Some(&self.others)
    }

    fn is_untold(&self, name: &str) -> bool {
        self.not_bash.contains(name)
    }
}
