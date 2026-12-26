//! The coverage rule: tests of the unit, integration and property layers run at least 95% of the
//! lines of code that the change adds or edits. The layers' own run notes which lines those are.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use dod_core::{
    Changed, Covered, File, Hits, LEAST_PERCENT, Language, Pin, Reach, Share, Status,
    coverage_status, reach, share,
};

use crate::changed_lines::{self, Edited};
use crate::check::Outcome;
use crate::included::Included;
use crate::languages;
use crate::llvm_cov::LlvmCov;
use crate::nextest::Selection;
use crate::pins::{self, State};
use crate::report::{Check, Fix, Listed, timed};
use crate::rust_lines::{self, Lines};
use crate::sides::Sides;
use crate::tests_run::Judged;
use crate::toolchain::Toolchain;

pub const RULE: &str = "coverage";
pub const LLVM_COV: &str = "cargo-llvm-cov";
const BASHCOV: &str = "bashcov";

/// What the rule is judged on.
pub struct Project<'a> {
    pub root: &'a Path,
    pub tracked: &'a [File],
    /// `None` when no file is tracked in a language that dod judges.
    pub sides: Option<&'a Sides>,
    /// `None` when no Rust file is tracked.
    pub toolchain: Option<&'a Toolchain>,
    /// Whether `--static` asked for no more than the first stage.
    pub only_static: bool,
}

/// The lines of the change that may be code, found before the tests run.
pub struct Coverage<'a> {
    sides: Option<&'a Sides>,
    /// Or why nobody knows them.
    rust: Result<Vec<Rust>, Fix>,
    /// The Shell files with a changed line that is more than a comment.
    shell: Vec<String>,
    /// The other edited files, of which the coverage file may still hold one.
    others: Vec<Edited>,
    /// `None` where the tests are not to run, or the change edits no Rust.
    tool: Option<(LlvmCov<'a>, State)>,
}

/// A Rust file that the change edits.
struct Rust {
    name: String,
    /// The changed lines that hold more than a comment.
    changed: BTreeSet<usize>,
    lines: Lines,
}

impl<'a> Coverage<'a> {
    pub fn gather(project: &Project<'a>) -> Result<Self, String> {
        let mut coverage = Self {
            sides: project.sides,
            rust: Ok(Vec::new()),
            shell: Vec::new(),
            others: Vec::new(),
            tool: None,
        };
        let Some(sides) = project.sides else {
            return Ok(coverage);
        };
        if let Err(why) = &sides.main {
            coverage.rust = Err(no_main(why));
            return Ok(coverage);
        }
        let only = |language| -> HashSet<String> {
            let files = languages::only(language, project.tracked);
            files.into_iter().collect()
        };
        let (rust, shell) = (only(Language::Rust), only(Language::Shell));
        let mut included = Included::new(&sides.change.tree, project.tracked);
        let mut read = Vec::new();
        for edited in changed_lines::read(sides)? {
            if shell.contains(&edited.name) {
                if is_shell_edited(&edited) {
                    coverage.shell.push(edited.name);
                }
            } else if rust.contains(&edited.name) || included.holds(&edited.name) {
                read.push(edited);
            } else {
                coverage.others.push(edited);
            }
        }
        coverage.rust = read.into_iter().map(Rust::read).collect();
        let edits_rust = coverage.rust.as_ref().is_ok_and(|files| {
            let mut files = files.iter();
            files.any(|file| !file.changed.is_empty())
        });
        if let Some(toolchain) = project.toolchain
            && edits_rust
            && !project.only_static
        {
            let tree = &sides.change.tree;
            let notes = LlvmCov::new(project.root, toolchain, tree);
            let found = notes.version();
            let state = pins::LLVM_COV.judge(&tree.root, project.tracked, found, RULE, LLVM_COV);
            coverage.tool = Some((notes, state));
        }
        Ok(coverage)
    }

    /// What the layers are to run under, where the tool is the pinned one.
    pub fn notes(&self) -> Option<&LlvmCov<'a>> {
        let (notes, state) = self.tool.as_ref()?;
        state.fix.is_none().then_some(notes)
    }

    pub fn check(&self, layers: &Judged) -> Vec<Check> {
        let mut checks: Vec<Check> = self.rust(layers).into_iter().collect();
        checks.extend(self.shell());
        if checks.is_empty() {
            let status = coverage_status(Pin::Matches, Some(&[]), false);
            let detail = "the change adds no line of code in Rust or Shell";
            let outcome = Outcome::new(status, detail.into());
            checks.push(outcome.check(RULE, (LLVM_COV, None), Vec::new(), None));
        }
        checks
    }

    /// `None` when the change edits no Rust.
    fn rust(&self, layers: &Judged) -> Option<Check> {
        let files = match &self.rust {
            Ok(files) => files,
            Err(fix) => {
                let status = coverage_status(Pin::Absent, None, false);
                let outcome = Outcome::refused(status, fix.clone(), String::new());
                return Some(outcome.check(RULE, (LLVM_COV, None), Vec::new(), None));
            }
        };
        if files.iter().all(|file| file.changed.is_empty()) {
            return None;
        }
        let names = files.iter().map(|file| file.name.clone()).collect();
        let state = self.tool.as_ref().map(|(_, state)| state);
        let version = state.and_then(|state| state.version.clone());
        let pin = state.map_or(Pin::Absent, |state| state.pin);
        let not_run = |fix: &Fix, log: &str| {
            let covered = covered(files, &BTreeMap::new(), &[]);
            let status = coverage_status(pin, Some(&covered), false);
            Outcome::refused(status, fix.clone(), log.into())
        };
        let mut ran = None;
        let outcome = match (state.and_then(|state| state.fix.as_ref()), &layers.waits) {
            (Some(fix), _) => not_run(fix, state.map_or("", |state| &state.log)),
            (None, Some(fix)) => not_run(fix, ""),
            (None, None) => {
                let (notes, _) = self.tool.as_ref()?;
                let selections: Vec<Selection> =
                    layers.ran.iter().map(|(of, _)| of.clone()).collect();
                let (hits, took) = timed(|| notes.hits(&selections));
                ran = Some(took);
                match hits {
                    Ok(hits) => self.judge(files, &hits, pin, layers),
                    Err(why) => not_run(&no_report(), &why),
                }
            }
        };
        let is_aside = outcome.status == Status::DoesNotApply;
        let mut check = outcome.check(RULE, (LLVM_COV, version), names, ran);
        // The report says of a language set aside that no file of it is tracked.
        check.language = (!is_aside).then(|| languages::name(Language::Rust));
        check.log = self.sides?.plain(&check.log);
        Some(check)
    }

    fn judge(
        &self,
        files: &[Rust],
        hits: &BTreeMap<String, Hits>,
        pin: Pin,
        layers: &Judged,
    ) -> Outcome {
        let tests: Vec<&str> = layers
            .ran
            .iter()
            .flat_map(|(_, tests)| tests)
            .filter_map(|test| test.split_once(' ').map(|(_, path)| path))
            .collect();
        let mut names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
        let mut covered = covered(files, hits, &tests);
        for other in &self.others {
            if let Some(hits) = hits.get(&other.name) {
                names.push(&other.name);
                covered.push(held(other, hits));
            }
        }
        let status = coverage_status(pin, Some(&covered), true);
        let named = |which: &dyn Fn(&Changed, &Hits) -> bool| {
            let files = names.iter().zip(&covered).filter_map(|(name, file)| {
                let lines = file.changed.iter().filter(|line| which(line, &file.hits));
                let lines = ranges(lines.map(|line| line.line));
                (!lines.is_empty()).then(|| format!("{name} {lines}"))
            });
            files.collect::<Vec<_>>().join("; ")
        };
        let is_untested = |line: &Changed, hits: &Hits| reach(line, hits) == Reach::Untested;
        let untested = named(&is_untested);
        let left_out =
            named(&|line, hits| is_untested(line, hits) && !hits.contains_key(&line.line));
        let untold = untold(files, &covered);

        if status == Status::DoesNotApply {
            let detail = match &*untold {
                "" => "the change adds no line of code in Rust or Shell".into(),
                untold => format!("the change adds no line of code but {untold}"),
            };
            return Outcome::new(status, detail);
        }
        let lines = share(&covered);
        let whole = self.whole(hits);
        let mut outcome = if status == Status::Pass {
            Outcome::new(status, format!("{}. {whole}", told(lines)))
        } else {
            Outcome::refused(
                status,
                too_few(lines, &whole, &untested, &left_out),
                "".into(),
            )
        };
        outcome.counts = Some((lines.ran, lines.of - lines.ran));
        if status == Status::Pass && !untested.is_empty() {
            outcome.listed.push(Listed {
                saw: format!("changed lines of code that no test ran: {untested}"),
                write: "a test that runs them, since the target is 100%".into(),
            });
        }
        if !untold.is_empty() {
            outcome.listed.push(Listed {
                saw: format!("changed lines that count neither way: {untold}"),
                write: "move the code into a function that these call, whose lines are counted"
                    .into(),
            });
        }
        outcome
    }

    /// How much of the whole project ran, which is compared with nothing.
    fn whole(&self, hits: &BTreeMap<String, Hits>) -> String {
        let tracked = self.sides.into_iter().flat_map(|s| &s.change.tree.tracked);
        let hits = || tracked.clone().filter_map(|name| hits.get(name)).flatten();
        let ran = hits().filter(|(_, times)| **times > 0).count();
        let of = hits().count();
        format!(
            "Of the whole project's, {ran} of {of} ran ({})",
            percent(ran, of)
        )
    }

    /// `None` when the change edits no Shell.
    fn shell(&self) -> Option<Check> {
        if self.shell.is_empty() {
            return None;
        }
        let fix = Fix {
            saw: format!(
                "this version of dod does not judge the coverage of Shell, and the change edits {}",
                self.shell.join(", ")
            ),
            cause: "a test has to run the changed lines of a Shell file too".into(),
            write: "wait for the version that judges it".into(),
        };
        let status = coverage_status(Pin::Absent, None, false);
        let outcome = Outcome::refused(status, fix, String::new());
        Some(Check {
            language: Some(languages::name(Language::Shell)),
            ..outcome.check(RULE, (BASHCOV, None), self.shell.clone(), None)
        })
    }
}

impl Rust {
    fn read(edited: Edited) -> Result<Self, Fix> {
        let text = String::from_utf8(edited.text).map_err(|why| why.to_string());
        let lines = text.and_then(|text| rust_lines::read(&text));
        let lines = lines.map_err(|why| Fix {
            saw: format!("{} cannot be read as Rust: {why}", edited.name),
            cause: "dod reads the syntax of each changed file to find the lines that are code"
                .into(),
            write: "mend the file, or write it in syntax that a stable compiler takes".into(),
        })?;
        let changed = edited.lines.intersection(&lines.written);
        Ok(Self {
            name: edited.name,
            changed: changed.copied().collect(),
            lines,
        })
    }

    /// Whether the line stands in a test that ran, and that a macro wrote anew: the coverage tool
    /// files such a test under the macro's own source, or nowhere. The test runner knows better.
    fn is_in_macro_test(&self, line: usize, hits: &Hits, ran: &[&str]) -> bool {
        self.lines.tests.iter().any(|(path, (first, last))| {
            let named = || self.lines.tests.iter().filter(|(other, _)| other == path);
            (*first..=*last).contains(&line)
                && hits.range(first..=last).next().is_none()
                && named().count() == 1
                && ran.iter().any(|test| is_within(path, test))
        })
    }
}

/// Whether a test's path, such as `tests::adds::case_1`, holds these names next to each other.
fn is_within(path: &[String], test: &str) -> bool {
    let parts: Vec<&str> = test.split("::").collect();
    parts.windows(path.len()).any(|part| part == path)
}

fn covered(files: &[Rust], hits: &BTreeMap<String, Hits>, tests: &[&str]) -> Vec<Covered> {
    let files = files.iter().map(|file| {
        let hits = hits.get(&file.name).cloned().unwrap_or_default();
        let changed = file.changed.iter().map(|line| Changed {
            line: *line,
            statement: file.lines.statements.get(line).copied(),
            in_macro_test: file.is_in_macro_test(*line, &hits, tests),
        });
        Covered {
            changed: changed.collect(),
            hits,
        }
    });
    files.collect()
}

/// The changed lines that the coverage file holds of a file that dod did not take for Rust.
fn held(other: &Edited, hits: &Hits) -> Covered {
    let changed = other.lines.iter().filter(|line| hits.contains_key(line));
    let changed = changed.map(|line| Changed {
        line: *line,
        statement: None,
        in_macro_test: false,
    });
    Covered {
        changed: changed.collect(),
        hits: hits.clone(),
    }
}

/// The changed lines of code that no coverage file can hold, whether or not they ran.
fn untold(files: &[Rust], covered: &[Covered]) -> String {
    let mut said = Vec::new();
    for (file, covered) in files.iter().zip(covered) {
        let lines = || covered.changed.iter();
        let is_defined = |line: &&Changed| {
            let mut definitions = file.lines.definitions.iter();
            let is_held = covered.hits.contains_key(&line.line);
            !is_held && definitions.any(|(first, last)| (*first..=*last).contains(&line.line))
        };
        let of_macros = ranges(lines().filter(is_defined).map(|line| line.line));
        let is_test = |line: &&Changed| line.in_macro_test && line.statement.is_some();
        let of_tests = ranges(lines().filter(is_test).map(|line| line.line));
        for (lines, what) in [
            (of_macros, "in the definition of a macro"),
            (of_tests, "in a test that a macro wrote"),
        ] {
            if !lines.is_empty() {
                said.push(format!("{} {lines}, {what}", file.name));
            }
        }
    }
    said.join("; ")
}

fn is_shell_edited(edited: &Edited) -> bool {
    let lines = edited.text.split(|byte| *byte == b'\n').zip(1..);
    let mut lines = lines.filter(|(_, line)| edited.lines.contains(line));
    lines.any(|(text, _)| {
        let text = text.trim_ascii();
        !text.is_empty() && !text.starts_with(b"#")
    })
}

fn told(Share { ran, of }: Share) -> String {
    format!(
        "a test ran {ran} of {of} changed lines of code ({}), and the target is 100%",
        percent(ran, of)
    )
}

/// Rounded down, so that 94.99% never reads as 95%.
fn percent(ran: usize, of: usize) -> String {
    let tenths = (ran * 1000).checked_div(of).unwrap_or(1000);
    format!("{}.{}%", tenths / 10, tenths % 10)
}

/// Lines such as `3, 5 to 8`.
fn ranges(lines: impl Iterator<Item = usize>) -> String {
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

fn too_few(lines: Share, whole: &str, untested: &str, left_out: &str) -> Fix {
    let mut write = format!(
        "a test of the unit, integration or property layer that runs these lines, or take them \
         out: {untested}"
    );
    if !left_out.is_empty() {
        write.push_str(&format!(
            "\nno build of these tests holds {left_out}, so look for a `cfg`, a feature that is \
             off, a mark that turns coverage off, or a macro that drops its code"
        ));
    }
    Fix {
        saw: format!("{}. {whole}", told(lines)),
        cause: format!(
            "under {LEAST_PERCENT}% refuses, and a line that no test ran counts as untested \
             whatever mark it carries and whatever leaves it out of the build"
        ),
        write,
    }
}

fn no_main(why: &str) -> Fix {
    Fix {
        saw: format!("main was not found: {why}"),
        cause: "coverage is judged on the lines that main does not have".into(),
        write: "fetch the branch main with its history, such as by `git fetch --unshallow` in a \
                shallow clone, then run dod check again"
            .into(),
    }
}

fn no_report() -> Fix {
    Fix {
        saw: "cargo-llvm-cov gave no report of the lines that the tests ran".into(),
        cause: "a changed line counts as run only when that report says so".into(),
        write: "mend what the log names. Where that is llvm-tools, name `llvm-tools` under \
                `components` in rust-toolchain.toml, or run `rustup component add llvm-tools`"
            .into(),
    }
}
