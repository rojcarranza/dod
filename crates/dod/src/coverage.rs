//! The coverage rule: tests of the unit, integration and property layers run at least 95% of the
//! lines of code that the change adds or edits. The layers' own run notes which lines those are. The
//! end-to-end, fuzz, smoke and contract layers count for the lines of their own tests alone.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use dod_core::{
    Changed, File, Hits, Language, Pin, Reach, Share, Status, counted, coverage_status, reach,
    share,
};

use crate::adapters::Adapters;
use crate::changed_lines::{self, Edited};
use crate::check::Outcome;
use crate::code_lines::Lines;
use crate::coverage_words as words;
use crate::covered_lines::{ChangedLine, CoveredLines, FileLines, LongCommand, Whole};
use crate::files::text;
use crate::issues::Wait;
use crate::report::{Check, Fix, timed};
use crate::sides::Sides;
use crate::systems::Systems;
use crate::tested::{Notes, Noting, TESTED, Tested};
use crate::tests_run::{Judged, Last, Noted};
use crate::{languages, progress};

pub const RULE: &str = "coverage";
pub const LLVM_COV: &str = "cargo-llvm-cov";
pub const BASHCOV: &str = "bashcov";
pub const COVERAGE_PY: &str = "coverage.py";

/// What the rule is judged on.
pub struct Project<'a> {
    pub root: &'a Path,
    pub tracked: &'a [File],
    /// `None` when no file is tracked in a language that dod judges.
    pub sides: Option<&'a Sides>,
    /// The code in each language, with its tools.
    pub code: &'a Adapters<'a>,
    /// Whether `--static` asked for no more than the first stage.
    pub only_static: bool,
    /// The systems that the gate runs on. Where main names more than one, `dod join` judges the
    /// lines.
    pub systems: &'a Systems,
}

/// The lines of the change that may be code, found before the tests run.
pub struct Coverage<'a> {
    sides: Option<&'a Sides>,
    /// Why nobody knows the lines, where main was not found.
    no_main: Option<Fix>,
    /// Each language whose coverage is judged.
    own: Vec<Own<'a>>,
    /// The other edited files, of which a coverage file may still hold one.
    others: Vec<Edited>,
    systems: &'a Systems,
}

/// What is known of one language.
struct Own<'a> {
    tested: &'static Tested,
    edits: Edits,
    /// `None` where the tests are not to run, or the change edits none of the language.
    noting: Option<Box<dyn Noting + 'a>>,
}

/// The files in one language that the change edits, or why one of them cannot be read.
type Edits = Result<Vec<Edit>, Fix>;

pub struct Edit {
    pub name: String,
    /// Whether it holds tests alone, which a layer of the last stage may be the only one to run.
    is_test: bool,
    /// The changed lines that hold more than a comment.
    changed: BTreeSet<usize>,
    lines: Lines,
}

/// The lines that ran, by file, or why nobody knows.
pub type Ran = Result<BTreeMap<String, Hits>, String>;

/// What the tests before the last stage ran.
pub struct Before {
    /// Of each language, in the order of `TESTED`, with when its tool ran.
    ran: Vec<Option<(Ran, (u64, u64))>>,
    /// The languages in which the change edits a line of a test that none of these ran.
    pub of_tests: Vec<Language>,
}

impl<'a> Coverage<'a> {
    pub fn gather(project: &Project<'a>) -> Result<Self, String> {
        let mut coverage = Self {
            sides: project.sides,
            no_main: None,
            own: Vec::new(),
            others: Vec::new(),
            systems: project.systems,
        };
        let Some(sides) = project.sides else {
            return Ok(coverage);
        };
        if let Err(why) = &sides.main {
            coverage.no_main = Some(words::no_main(why));
            return Ok(coverage);
        }
        coverage.others = changed_lines::read(sides)?;
        for tested in TESTED.into_iter().rev() {
            let edits = (tested.edits)(project, sides, &mut coverage.others);
            let edits: Edits = edits.into_iter().collect();
            let noting = match &edits {
                Ok(files) if is_edited(&edits) && !project.only_static => {
                    Some((tested.noting)(project, sides, files)?)
                }
                _ => None,
            };
            let own = Own {
                tested,
                edits,
                noting,
            };
            coverage.own.insert(0, own);
        }
        Ok(coverage)
    }

    /// What the layers are to run under, where each tool is the pinned one.
    pub fn notes(&self) -> Notes<'_> {
        let mut notes = Notes::default();
        let noting = self.own.iter().filter_map(|own| own.noting.as_ref());
        for one in noting.filter(|one| one.state().fix.is_none()) {
            one.note(&mut notes);
        }
        notes
    }

    /// The lines that the layers before the last stage ran.
    pub fn read(&self, layers: &Judged) -> Before {
        let mut before = Before {
            ran: Vec::new(),
            of_tests: Vec::new(),
        };
        for own in &self.own {
            let state = own.noting.as_ref().map(|one| one.state());
            let is_noted = state.is_some_and(|state| state.fix.is_none());
            let ran = (is_noted && layers.waits.is_none()).then(|| {
                progress::on(RULE, own.tested.words.tool);
                timed(|| own.hits(&[&layers.ran]))
            });
            if let Some((Ok(hits), _)) = &ran
                && own.has_untested_test(hits, &[&layers.ran])
            {
                before.of_tests.push(own.tested.language);
            }
            before.ran.push(ran);
        }
        before
    }

    /// The languages in which an edited line of a test is still untested after `last`, which is what
    /// the last stage ran so far. One whose lines nobody knows is among them.
    pub fn left(&self, layers: &Judged, before: &Before, last: &Noted) -> Vec<Language> {
        let layers = [&layers.ran, last];
        let is_left = |own: &&Own| {
            progress::on(RULE, own.tested.words.tool);
            match own.hits(&layers) {
                Ok(hits) => own.has_untested_test(&hits, &layers),
                Err(_) => true,
            }
        };
        let own = self.own.iter();
        let own = own.filter(|own| before.of_tests.contains(&own.tested.language));
        let left = own.filter(is_left).map(|own| own.tested.language);
        left.collect()
    }

    /// The rule's checks, where no test of the last stage can change them: only the lines of an
    /// edited test that no stage before it ran can still come to count.
    pub fn settled(&self, layers: &Judged, before: &Before) -> Option<Vec<Check>> {
        let is_settled = before.of_tests.is_empty();
        is_settled.then(|| self.check(layers, before, None))
    }

    /// `last` is what the last stage ran, where it was waited for.
    pub fn check(&self, layers: &Judged, before: &Before, last: Option<&Last>) -> Vec<Check> {
        if let Some(fix) = &self.no_main {
            let status = coverage_status(Pin::Absent, None, false);
            let outcome = Outcome::refused(status, fix.clone(), String::new());
            return vec![outcome.check(RULE, (LLVM_COV, None), Vec::new(), None)];
        }
        let ran = before.ran.iter().cloned();
        let own = self
            .own
            .iter()
            .zip(ran.chain(std::iter::repeat_with(|| None)));
        let mut checks: Vec<Check> = own
            .filter_map(|(own, ran)| {
                let is_last = before.of_tests.contains(&own.tested.language);
                self.of(own, layers, ran, last.filter(|_| is_last))
            })
            .collect();
        if checks.is_empty() {
            let status = coverage_status(Pin::Matches, Some(&[]), false);
            let outcome = Outcome::new(status, words::no_code());
            checks.push(outcome.check(RULE, (LLVM_COV, None), Vec::new(), None));
        }
        checks
    }

    /// The check of one language, or `None` when the change edits none of it. `last` is there where
    /// the change edits a test that the last stage was to run.
    fn of(
        &self,
        own: &Own,
        layers: &Judged,
        ran: Option<(Ran, (u64, u64))>,
        last: Option<&Last>,
    ) -> Option<Check> {
        let edits = &own.edits;
        let state = own.noting.as_ref().map(|one| one.state());
        let (tested, tool) = (own.tested, own.tested.words.tool);
        let named = Some(languages::name(tested.language));
        let files = match edits {
            Ok(files) => files,
            Err(fix) => {
                let status = coverage_status(Pin::Absent, None, false);
                let outcome = Outcome::refused(status, fix.clone(), String::new());
                let mut check = outcome.check(RULE, (tool, None), Vec::new(), None);
                check.language = named;
                return Some(check);
            }
        };
        if !is_edited(edits) {
            return None;
        }
        let names = files.iter().map(|file| file.name.clone()).collect();
        let version = state.and_then(|state| state.version.clone());
        let pin = state.map_or(Pin::Absent, |state| state.pin);
        let not_run = |fix: &Fix, log: &str| {
            let lines = self.lines(own, files, &BTreeMap::new(), &[]);
            Outcome::refused(lines.unmeasured(pin), fix.clone(), log.into())
        };
        let waits = layers.waits.as_ref();
        let waits = waits.or_else(|| last.and_then(|last| last.waits.as_ref()));
        let mut waited = None;
        let mut left = None;
        let mut took = None;
        let outcome = match (state.and_then(|state| state.fix.as_ref()), waits, ran) {
            (Some(fix), ..) => Outcome {
                issues: state.map_or(Vec::new(), |state| state.issues.clone()),
                ..not_run(fix, state.map_or("", |state| &state.log))
            },
            (None, Some((wait, fix)), _) => {
                waited = Some(wait.clone());
                not_run(fix, "")
            }
            (None, None, None) => not_run(&words::no_report(&tested.words), UNNOTED),
            (None, None, Some((hits, (started, mut length)))) => {
                let mut of_layers = vec![&layers.ran];
                let hits = match last {
                    Some(last) => {
                        of_layers.push(&last.ran);
                        let (hits, more) = timed(|| own.after(hits, &of_layers));
                        length += more.1;
                        hits
                    }
                    None => hits,
                };
                took = Some((started, length));
                match hits {
                    Ok(hits) => {
                        let lines = self.lines(own, files, &hits, &of_layers);
                        let systems = &self.systems.of_main;
                        if systems.len() < 2 {
                            let hint = words::alone(&self.systems.named);
                            lines.judge(tested, pin, hint, |name| self.text(name))
                        } else {
                            let outcome = lines.left(pin, systems);
                            waited = Some(Wait::Join(systems.clone()));
                            left = Some(lines);
                            outcome
                        }
                    }
                    Err(why) => not_run(&words::no_report(&tested.words), &why),
                }
            }
        };
        let is_aside = outcome.status == Status::DoesNotApply;
        let mut check = outcome.check(RULE, (tool, version), names, took);
        // The report says of a language set aside that no file of it is tracked.
        check.language = named.filter(|_| !is_aside);
        check.log = self.sides?.plain(&check.log);
        check.waits = waited;
        check.lines = left;
        Some(check)
    }

    fn text(&self, name: &str) -> Option<String> {
        let tree = &self.sides?.change.tree;
        text(&tree.root, &tree.tracked, name).ok().flatten()
    }

    /// The changed lines beside the hits, with those of a file that dod did not take for Rust.
    fn lines(
        &self,
        own: &Own,
        files: &[Edit],
        hits: &BTreeMap<String, Hits>,
        layers: &[&Noted],
    ) -> CoveredLines {
        // The first is what ran before the last stage, which alone counts for the product.
        let language = own.tested.language;
        let all = names(language, layers);
        let before = names(language, &layers[..layers.len().min(1)]);
        let whole = vec![self.whole(own, files, hits)];
        let of_files = files.iter().map(|file| {
            let tests = if file.is_test { &all } else { &before };
            file.lines(&file.changed, hits, tests)
        });
        let others = self.others.iter();
        let others = others.filter_map(|other| Some(held(other, hits.get(&other.name)?)));
        let mut files: Vec<FileLines> = of_files.chain(others).collect();
        if let Some(noting) = &own.noting {
            for file in &mut files {
                file.is_not_bash = noting.is_untold(&file.name);
            }
        }
        CoveredLines { files, whole }
    }

    /// How much of the whole project ran.
    fn whole(&self, own: &Own, files: &[Edit], hits: &BTreeMap<String, Hits>) -> Whole {
        let others = own.noting.as_ref().and_then(|one| one.others());
        let ran = match others {
            Some(others) => {
                let files = files.iter().chain(others);
                let whole = files.map(|file| {
                    let lines = file.lines(&file.lines.written, hits, &[]);
                    lines.covered()
                });
                share(&whole.collect::<Vec<_>>())
            }
            None => {
                let tracked = self.sides.into_iter().flat_map(|s| &s.change.tree.tracked);
                let hits = || tracked.clone().filter_map(|name| hits.get(name)).flatten();
                Share {
                    ran: hits().filter(|(_, times)| **times > 0).count(),
                    of: hits().count(),
                }
            }
        };
        Whole {
            system: std::env::consts::OS.into(),
            ran: ran.ran,
            of: ran.of,
        }
    }
}

impl Own<'_> {
    /// Whether the change edits a line of a test that none of these layers ran.
    fn has_untested_test(&self, hits: &BTreeMap<String, Hits>, layers: &[&Noted]) -> bool {
        let tests = names(self.tested.language, layers);
        let mut files = self.edits.iter().flatten();
        files.any(|file| {
            let covered = file.lines(&file.changed, hits, &tests).covered();
            let mut lines = covered.changed.iter();
            file.is_test && lines.any(|line| reach(line, &covered.hits) == Reach::Untested)
        })
    }

    /// The lines that the tests ran, as the language's own tool counts them.
    fn hits(&self, layers: &[&Noted]) -> Ran {
        self.noting.as_ref().ok_or(UNNOTED)?.hits(layers)
    }

    /// What `before` holds, with the lines of the edited tests that the last stage ran.
    fn after(&self, before: Ran, layers: &[&Noted]) -> Ran {
        let mut hits = before?;
        progress::on(RULE, self.tested.words.tool);
        let after = self.hits(layers)?;
        let none = Hits::new();
        for file in self.edits.iter().flatten() {
            let of = |ran: &BTreeMap<String, Hits>| ran.get(&file.name).unwrap_or(&none).clone();
            let own = counted(file.is_test, &of(&hits), &of(&after));
            if !own.is_empty() {
                hits.insert(file.name.clone(), own);
            }
        }
        Ok(hits)
    }
}

const UNNOTED: &str = "the tests ran without notes";

/// The path of each test in its target, of the runs that a language's own runner made.
fn names<'l>(language: Language, layers: &[&'l Noted]) -> Vec<&'l str> {
    let ran = layers.iter().copied().flatten();
    let own = ran.filter(|(selection, _)| selection.language() == Some(language));
    let paths = own.flat_map(|(_, tests)| tests);
    let paths = paths.filter_map(|test| test.split_once(' '));
    paths.map(|(_, path)| path).collect()
}

/// The tracked files in a language.
pub fn files_of(language: Language, project: &Project) -> HashSet<String> {
    let files = languages::only(language, project.tracked);
    files.into_iter().collect()
}

fn is_edited(edits: &Edits) -> bool {
    let mut files = edits.iter().flatten();
    files.any(|file| !file.changed.is_empty())
}

impl Edit {
    /// One whose `lines` were read, given those that the change adds or edits.
    pub fn new(
        language: Language,
        name: String,
        changed: &BTreeSet<usize>,
        is_test: bool,
        lines: Result<Lines, String>,
    ) -> Result<Self, Fix> {
        let lines = lines.map_err(|why| words::unread(language, &name, why.trim()))?;
        Ok(Self {
            name,
            is_test,
            changed: changed.intersection(&lines.written).copied().collect(),
            lines,
        })
    }

    pub fn unchanged(name: String, lines: Lines) -> Self {
        Self {
            name,
            is_test: false,
            changed: BTreeSet::new(),
            lines,
        }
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

    /// Some lines of the file beside its hits. `tests` ran.
    fn lines(
        &self,
        lines: &BTreeSet<usize>,
        hits: &BTreeMap<String, Hits>,
        tests: &[&str],
    ) -> FileLines {
        let hits = hits.get(&self.name).cloned().unwrap_or_default();
        let changed = lines.iter().map(|line| Changed {
            line: *line,
            statement: self.lines.statements.get(line).copied(),
            in_macro_test: self.is_in_macro_test(*line, &hits, tests),
        });
        FileLines {
            name: self.name.clone(),
            changed: changed.map(ChangedLine::from).collect(),
            commands: self.lines.commands().map(LongCommand::from).collect(),
            unnamed: self.lines.unnamed.clone(),
            is_not_bash: false,
            hits,
        }
    }
}

/// Whether a test's path, such as `tests::adds::case_1`, holds these names next to each other.
fn is_within(path: &[String], test: &str) -> bool {
    let parts: Vec<&str> = test.split("::").collect();
    parts.windows(path.len()).any(|part| part == path)
}

/// The changed lines that the coverage file holds of a file that dod did not take for Rust.
fn held(other: &Edited, hits: &Hits) -> FileLines {
    let changed = other.lines.iter().filter(|line| hits.contains_key(line));
    let changed = changed.map(|line| Changed {
        line: *line,
        statement: None,
        in_macro_test: false,
    });
    FileLines {
        name: other.name.clone(),
        changed: changed.map(ChangedLine::from).collect(),
        hits: hits.clone(),
        ..FileLines::default()
    }
}
