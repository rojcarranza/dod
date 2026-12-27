//! The coverage rule: tests of the unit, integration and property layers run at least 95% of the
//! lines of code that the change adds or edits. The layers' own run notes which lines those are. The
//! end-to-end, fuzz, smoke and contract layers count for the lines of their own tests alone.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use dod_core::{
    Changed, Covered, File, Hits, Language, Pin, Reach, Share, Status, count_once, counted,
    coverage_status, reach, share,
};

use crate::bash_trace::BashTrace;
use crate::bashcov::Bashcov;
use crate::changed_lines::{self, Edited};
use crate::check::Outcome;
use crate::code_lines::Lines;
use crate::coverage_words::{self as words, percent, ranges, told};
use crate::files::text;
use crate::included::Included;
use crate::issues::Issue;
use crate::llvm_cov::LlvmCov;
use crate::pins::{self, State};
use crate::report::{Check, Fix, Listed, timed};
use crate::runners::Notes;
use crate::shell::Shell;
use crate::sides::{Sides, Tree};
use crate::test_files::TestFiles;
use crate::tests_run::{Judged, Last, Noted};
use crate::toolchain::Toolchain;
use crate::{languages, progress, rust_lines, shell_lines};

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
    /// `None` when no Shell file is tracked.
    pub shell: Option<&'a Shell>,
    /// Whether `--static` asked for no more than the first stage.
    pub only_static: bool,
}

/// The lines of the change that may be code, found before the tests run.
pub struct Coverage<'a> {
    sides: Option<&'a Sides>,
    /// Why nobody knows the lines, where main was not found.
    no_main: Option<Fix>,
    rust: Edits,
    shell: Edits,
    /// The other edited files, of which the coverage file of Rust may still hold one.
    others: Vec<Edited>,
    /// `None` where the tests are not to run, or the change edits no Rust.
    llvm_cov: Option<(LlvmCov<'a>, State)>,
    /// `None` where the tests are not to run, or the change edits no Shell.
    bash: Option<Bash>,
}

/// The files in one language that the change edits, or why one of them cannot be read.
type Edits = Result<Vec<Edit>, Fix>;

struct Edit {
    name: String,
    /// Whether it holds tests alone, which a layer of the last stage may be the only one to run.
    is_test: bool,
    /// The changed lines that hold more than a comment.
    changed: BTreeSet<usize>,
    lines: Lines,
}

/// What notes the lines of Shell that the tests run.
struct Bash {
    trace: BashTrace,
    bashcov: Bashcov,
    state: State,
    /// Every line of the scripts that the change leaves as they are, for the project's own figure.
    others: Vec<Edit>,
    /// The scripts whose first line names another shell than Bash.
    not_bash: HashSet<String>,
}

/// The lines that ran, by file, or why nobody knows.
type Ran = Result<BTreeMap<String, Hits>, String>;

/// What the tests before the last stage ran, by language.
pub struct Before {
    rust: Option<(Ran, (u64, u64))>,
    shell: Option<(Ran, (u64, u64))>,
    /// The languages in which the change edits a line of a test that none of these ran.
    pub of_tests: Vec<Language>,
}

impl<'a> Coverage<'a> {
    pub fn gather(project: &Project<'a>) -> Result<Self, String> {
        let mut coverage = Self {
            sides: project.sides,
            no_main: None,
            rust: Ok(Vec::new()),
            shell: Ok(Vec::new()),
            others: Vec::new(),
            llvm_cov: None,
            bash: None,
        };
        let Some(sides) = project.sides else {
            return Ok(coverage);
        };
        if let Err(why) = &sides.main {
            coverage.no_main = Some(words::no_main(why));
            return Ok(coverage);
        }
        let tree = &sides.change.tree;
        let only = |language| -> HashSet<String> {
            let files = languages::only(language, project.tracked);
            files.into_iter().collect()
        };
        let (rust, scripts) = (only(Language::Rust), only(Language::Shell));
        let mut included = Included::new(tree, project.tracked);
        let tests = TestFiles::new(tree, project.tracked);
        let (mut of_rust, mut of_shell) = (Vec::new(), Vec::new());
        for edited in changed_lines::read(sides)? {
            if let (true, Some(shell)) = (scripts.contains(&edited.name), project.shell) {
                let is_test = tests.holds(Language::Shell, &edited.name);
                of_shell.push(Edit::shell(shell, tree, edited, is_test));
            } else if rust.contains(&edited.name) || included.holds(&edited.name) {
                let is_test = tests.holds(Language::Rust, &edited.name);
                of_rust.push(Edit::rust(edited, is_test));
            } else {
                coverage.others.push(edited);
            }
        }
        coverage.rust = of_rust.into_iter().collect();
        coverage.shell = of_shell.into_iter().collect();
        if project.only_static {
            return Ok(coverage);
        }
        if let Some(toolchain) = project.toolchain
            && is_edited(&coverage.rust)
        {
            let notes = LlvmCov::new(project.root, toolchain, tree);
            let found = notes.version();
            let state = pins::LLVM_COV.judge(&tree.root, project.tracked, found, RULE, LLVM_COV);
            coverage.llvm_cov = Some((notes, state));
        }
        if let (Some(shell), Ok(edits)) = (project.shell, &coverage.shell)
            && is_edited(&coverage.shell)
        {
            coverage.bash = Some(Bash::gather(project, shell, tree, edits)?);
        }
        Ok(coverage)
    }

    /// What the layers are to run under, where each tool is the pinned one.
    pub fn notes(&self) -> Notes<'_> {
        let rust = self.llvm_cov.as_ref().filter(|(_, s)| s.fix.is_none());
        let shell = self.bash.as_ref().filter(|bash| bash.state.fix.is_none());
        Notes {
            rust: rust.map(|(notes, _)| notes),
            shell: shell.map(|bash| &bash.trace),
        }
    }

    /// The lines that the layers before the last stage ran.
    pub fn read(&self, layers: &Judged) -> Before {
        let read = |language| {
            let (edits, state, tool) = self.known(language);
            let is_noted = state.is_some_and(|state| state.fix.is_none());
            (is_noted && layers.waits.is_none() && is_edited(edits)).then(|| {
                progress::on(RULE, tool);
                timed(|| self.hits(language, &[&layers.ran]))
            })
        };
        let mut before = Before {
            rust: read(Language::Rust),
            shell: read(Language::Shell),
            of_tests: Vec::new(),
        };
        for (language, ran) in [
            (Language::Rust, &before.rust),
            (Language::Shell, &before.shell),
        ] {
            if let Some((Ok(hits), _)) = ran
                && self.has_untested_test(language, hits, &[&layers.ran])
            {
                before.of_tests.push(language);
            }
        }
        before
    }

    /// The languages in which an edited line of a test is still untested after `last`, which is what
    /// the last stage ran so far. One whose lines nobody knows is among them.
    pub fn left(&self, layers: &Judged, before: &Before, last: &Noted) -> Vec<Language> {
        let layers = [&layers.ran, last];
        let is_left = |language: &Language| {
            progress::on(RULE, self.known(*language).2);
            match self.hits(*language, &layers) {
                Ok(hits) => self.has_untested_test(*language, &hits, &layers),
                Err(_) => true,
            }
        };
        let languages = before.of_tests.iter().copied();
        languages.filter(is_left).collect()
    }

    /// Whether the change edits a line of a test that none of these layers ran.
    fn has_untested_test(
        &self,
        language: Language,
        hits: &BTreeMap<String, Hits>,
        layers: &[&Noted],
    ) -> bool {
        let tests = names(layers);
        let mut files = self.known(language).0.iter().flatten();
        files.any(|file| {
            let covered = file.covered(&file.changed, hits, &tests);
            let mut lines = covered.changed.iter();
            file.is_test && lines.any(|line| reach(line, &covered.hits) == Reach::Untested)
        })
    }

    /// The files of a language that the change edits, and the tool that says which lines ran.
    fn known(&self, language: Language) -> (&Edits, Option<&State>, &'static str) {
        match language {
            Language::Rust => {
                let state = self.llvm_cov.as_ref().map(|(_, state)| state);
                (&self.rust, state, LLVM_COV)
            }
            Language::Shell => {
                let state = self.bash.as_ref().map(|bash| &bash.state);
                (&self.shell, state, BASHCOV)
            }
        }
    }

    /// What `before` holds, with the lines of the edited tests that the last stage ran.
    fn after(&self, language: Language, before: Ran, layers: &[&Noted]) -> Ran {
        let mut hits = before?;
        let (edits, _, tool) = self.known(language);
        progress::on(RULE, tool);
        let after = self.hits(language, layers)?;
        let none = Hits::new();
        for file in edits.iter().flatten() {
            let of = |ran: &BTreeMap<String, Hits>| ran.get(&file.name).unwrap_or(&none).clone();
            let own = counted(file.is_test, &of(&hits), &of(&after));
            if !own.is_empty() {
                hits.insert(file.name.clone(), own);
            }
        }
        Ok(hits)
    }

    pub fn check(&self, layers: &Judged, mut before: Before, last: &Last) -> Vec<Check> {
        if let Some(fix) = &self.no_main {
            let status = coverage_status(Pin::Absent, None, false);
            let outcome = Outcome::refused(status, fix.clone(), String::new());
            return vec![outcome.check(RULE, (LLVM_COV, None), Vec::new(), None)];
        }
        let languages = [Language::Rust, Language::Shell].into_iter();
        let mut checks: Vec<Check> = languages
            .filter_map(|language| {
                let ran = match language {
                    Language::Rust => before.rust.take(),
                    Language::Shell => before.shell.take(),
                };
                let last = before.of_tests.contains(&language).then_some(last);
                self.of(language, layers, ran, last)
            })
            .collect();
        if checks.is_empty() {
            let status = coverage_status(Pin::Matches, Some(&[]), false);
            let outcome = Outcome::new(status, words::NO_CODE.into());
            checks.push(outcome.check(RULE, (LLVM_COV, None), Vec::new(), None));
        }
        checks
    }

    /// The check of one language, or `None` when the change edits none of it. `last` is there where
    /// the change edits a test that the last stage was to run.
    fn of(
        &self,
        language: Language,
        layers: &Judged,
        ran: Option<(Ran, (u64, u64))>,
        last: Option<&Last>,
    ) -> Option<Check> {
        let (edits, state, tool) = self.known(language);
        let named = Some(languages::name(language));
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
            let covered = covered(files, &BTreeMap::new(), &[]);
            let status = coverage_status(pin, Some(&covered), false);
            Outcome::refused(status, fix.clone(), log.into())
        };
        let waits = layers.waits.as_ref();
        let waits = waits.or_else(|| last.and_then(|last| last.waits.as_ref()));
        let mut waited = None;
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
            (None, None, None) => not_run(&words::no_report(language), UNNOTED),
            (None, None, Some((hits, (started, mut length)))) => {
                let mut of_layers = vec![&layers.ran];
                let hits = match last {
                    Some(last) => {
                        of_layers.push(&last.ran);
                        let (hits, more) = timed(|| self.after(language, hits, &of_layers));
                        length += more.1;
                        hits
                    }
                    None => hits,
                };
                took = Some((started, length));
                match hits {
                    Ok(hits) => self.judge(language, files, &hits, pin, &of_layers),
                    Err(why) => not_run(&words::no_report(language), &why),
                }
            }
        };
        let is_aside = outcome.status == Status::DoesNotApply;
        let mut check = outcome.check(RULE, (tool, version), names, took);
        // The report says of a language set aside that no file of it is tracked.
        check.language = named.filter(|_| !is_aside);
        check.log = self.sides?.plain(&check.log);
        check.waits = waited;
        Some(check)
    }

    /// The lines that the tests ran, as the language's own tool counts them.
    fn hits(&self, language: Language, layers: &[&Noted]) -> Ran {
        match language {
            Language::Rust => {
                let (notes, _) = self.llvm_cov.as_ref().ok_or(UNNOTED)?;
                let ran = layers.iter().copied().flatten();
                let selections: Vec<_> = ran.map(|(of, _)| of.clone()).collect();
                notes.hits(&selections)
            }
            Language::Shell => {
                let bash = self.bash.as_ref().ok_or(UNNOTED)?;
                let root = &self.sides.ok_or(UNNOTED)?.change.tree.root;
                bash.bashcov.hits(&bash.trace.read(root)?)
            }
        }
    }

    fn judge(
        &self,
        language: Language,
        files: &[Edit],
        hits: &BTreeMap<String, Hits>,
        pin: Pin,
        layers: &[&Noted],
    ) -> Outcome {
        let mut names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
        let mut covered = covered(files, hits, layers);
        for other in &self.others {
            if let Some(hits) = hits.get(&other.name) {
                names.push(&other.name);
                covered.push(held(other, hits));
            }
        }
        let status = coverage_status(pin, Some(&covered), true);
        let untested = untested(&names, &covered, |_, _| true);
        let untold = untold(files, &covered);

        if status == Status::DoesNotApply {
            let detail = match &*untold {
                "" => words::NO_CODE.into(),
                untold => format!("the change adds no line of code but {untold}"),
            };
            return Outcome::new(status, detail);
        }
        let lines = share(&covered);
        let whole = self.whole(language, files, hits);
        let mut outcome = if status == Status::Pass {
            Outcome::new(status, format!("{}. {whole}", told(lines)))
        } else {
            let hint = match language {
                Language::Rust if hits.is_empty() => String::new(),
                Language::Rust => {
                    let is_left_out = |at: usize, line| !covered[at].hits.contains_key(&line);
                    words::left_out(&self::untested(&names, &covered, is_left_out))
                }
                Language::Shell => self.unnoted(files, &covered),
            };
            let fix = words::too_few(language, lines, &whole, &untested, &hint);
            let issues = names.iter().zip(&covered).filter_map(|(name, file)| {
                let lines = file.changed.iter();
                let lines = lines.filter(|line| reach(line, &file.hits) == Reach::Untested);
                self.issue(name, &lines.map(|line| line.line).collect::<Vec<_>>(), &fix)
            });
            Outcome {
                issues: issues.collect(),
                ..Outcome::refused(status, fix.clone(), String::new())
            }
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

    /// One line of the list for each file, at the first line that no test ran.
    fn issue(&self, name: &str, lines: &[usize], fix: &Fix) -> Option<Issue> {
        /// A new file may hold hundreds of them.
        const QUOTED: usize = 10;
        let first = *lines.first()?;
        let of = if lines.len() == 1 { "line" } else { "lines" };
        let tree = &self.sides?.change.tree;
        let text = text(&tree.root, &tree.tracked, name).ok().flatten();
        let text: Vec<&str> = text.as_deref().unwrap_or_default().lines().collect();
        let quoted = lines.iter().take(QUOTED);
        let quoted = quoted.filter_map(|line| Some(format!("{line} | {}", text.get(line - 1)?)));
        let words = format!("no test runs {of} {}", ranges(lines.iter().copied()));
        Some(Issue {
            line: Some(first),
            saw: words.clone(),
            code: quoted.collect::<Vec<_>>().join("\n"),
            fix: fix.write.clone(),
            cause: fix.cause.clone(),
            ..Issue::default().at(name).says(words)
        })
    }

    /// The untested lines of Shell that Bash may have run and does not name.
    fn unnoted(&self, files: &[Edit], covered: &[Covered]) -> String {
        let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
        let is_within = |at: usize, line| {
            let mut ranges = files[at].lines.unnamed.iter();
            ranges.any(|(first, last)| (*first..=*last).contains(&line))
        };
        let within = untested(&names, covered, is_within);
        let not_bash = self.bash.as_ref().map(|bash| &bash.not_bash);
        let is_other = |at: &usize| {
            let has_untested =
                !untested(&names[*at..=*at], &covered[*at..=*at], |_, _| true).is_empty();
            has_untested && not_bash.is_some_and(|others| others.contains(names[*at]))
        };
        let others = (0..names.len()).filter(is_other).map(|at| names[at]);
        words::unnoted(&within, &others.collect::<Vec<_>>().join(", "))
    }

    /// How much of the whole project ran, which is compared with nothing.
    fn whole(&self, language: Language, files: &[Edit], hits: &BTreeMap<String, Hits>) -> String {
        let Share { ran, of } = match (language, &self.bash) {
            (Language::Shell, Some(bash)) => {
                let files = files.iter().chain(&bash.others);
                let whole = files.map(|file| file.covered(&file.lines.written, hits, &[]));
                share(&whole.collect::<Vec<_>>())
            }
            _ => {
                let tracked = self.sides.into_iter().flat_map(|s| &s.change.tree.tracked);
                let hits = || tracked.clone().filter_map(|name| hits.get(name)).flatten();
                Share {
                    ran: hits().filter(|(_, times)| **times > 0).count(),
                    of: hits().count(),
                }
            }
        };
        if of == 0 {
            return "No line of the whole project was noted, which only a test that cargo-nextest \
                    runs does"
                .into();
        }
        format!(
            "Of the whole project's, {ran} of {of} ran ({})",
            percent(ran, of)
        )
    }
}

impl Bash {
    fn gather(
        project: &Project,
        shell: &Shell,
        tree: &Tree,
        edits: &[Edit],
    ) -> Result<Self, String> {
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
                    && let Ok(lines) = shell_lines::read(shell, &tree.root, &name)
                {
                    let changed = BTreeSet::new();
                    others.push(Edit {
                        name,
                        is_test: false,
                        changed,
                        lines,
                    });
                }
            }
        }
        let is_other = |file: &&File| {
            let program = file.program.as_deref();
            program.is_some_and(|program| !["bash", "bats"].contains(&program))
        };
        let not_bash = project.tracked.iter().filter(is_other);
        Ok(Self {
            trace: BashTrace::new(&folder)?,
            bashcov,
            state,
            others,
            not_bash: not_bash.map(|file| file.path.clone()).collect(),
        })
    }
}

const UNNOTED: &str = "the tests ran without notes";

/// The path of each test in its target.
fn names<'l>(layers: &[&'l Noted]) -> Vec<&'l str> {
    let tests = layers
        .iter()
        .copied()
        .flatten()
        .flat_map(|(_, tests)| tests);
    let paths = tests.filter_map(|test| test.split_once(' '));
    paths.map(|(_, path)| path).collect()
}

fn is_edited(edits: &Edits) -> bool {
    let mut files = edits.iter().flatten();
    files.any(|file| !file.changed.is_empty())
}

impl Edit {
    fn rust(edited: Edited, is_test: bool) -> Result<Self, Fix> {
        let text = String::from_utf8(edited.text).map_err(|why| why.to_string());
        let lines = text.and_then(|text| rust_lines::read(&text));
        let edit = Self::new(Language::Rust, edited.name, &edited.lines, lines)?;
        Ok(Self { is_test, ..edit })
    }

    fn shell(shell: &Shell, tree: &Tree, edited: Edited, is_test: bool) -> Result<Self, Fix> {
        let lines = shell_lines::read(shell, &tree.root, &edited.name);
        let edit = Self::new(Language::Shell, edited.name, &edited.lines, lines)?;
        Ok(Self { is_test, ..edit })
    }

    fn new(
        language: Language,
        name: String,
        changed: &BTreeSet<usize>,
        lines: Result<Lines, String>,
    ) -> Result<Self, Fix> {
        let lines = lines.map_err(|why| words::unread(language, &name, why.trim()))?;
        Ok(Self {
            name,
            is_test: false,
            changed: changed.intersection(&lines.written).copied().collect(),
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

    /// Some lines of the file beside its hits. `tests` ran.
    fn covered(
        &self,
        lines: &BTreeSet<usize>,
        hits: &BTreeMap<String, Hits>,
        tests: &[&str],
    ) -> Covered {
        let mut hits = hits.get(&self.name).cloned().unwrap_or_default();
        let changed = lines.iter().map(|line| Changed {
            line: *line,
            statement: self.lines.statements.get(line).copied(),
            in_macro_test: self.is_in_macro_test(*line, &hits, tests),
        });
        let changed: Vec<Changed> = changed.collect();
        for command in self.lines.commands() {
            hits = count_once(&command, &changed, &hits);
        }
        Covered { changed, hits }
    }
}

/// Whether a test's path, such as `tests::adds::case_1`, holds these names next to each other.
fn is_within(path: &[String], test: &str) -> bool {
    let parts: Vec<&str> = test.split("::").collect();
    parts.windows(path.len()).any(|part| part == path)
}

/// The first of `layers` is what ran before the last stage, which alone counts for the product.
fn covered(files: &[Edit], hits: &BTreeMap<String, Hits>, layers: &[&Noted]) -> Vec<Covered> {
    let (all, before) = (names(layers), names(&layers[..layers.len().min(1)]));
    let tests = |file: &Edit| if file.is_test { &all } else { &before };
    let files = files.iter();
    files
        .map(|file| file.covered(&file.changed, hits, tests(file)))
        .collect()
}

/// The untested lines that `which` holds for, given the place of the file and the line.
fn untested(names: &[&str], covered: &[Covered], which: impl Fn(usize, usize) -> bool) -> String {
    let files = names.iter().zip(covered).enumerate();
    let named = files.filter_map(|(at, (name, file))| {
        let lines = file
            .changed
            .iter()
            .filter(|line| reach(line, &file.hits) == Reach::Untested && which(at, line.line));
        let lines = ranges(lines.map(|line| line.line));
        (!lines.is_empty()).then(|| format!("{name} {lines}"))
    });
    named.collect::<Vec<_>>().join("; ")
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
fn untold(files: &[Edit], covered: &[Covered]) -> String {
    let mut said = Vec::new();
    for (file, covered) in files.iter().zip(covered) {
        let is_uncounted = |line: &&Changed| reach(line, &covered.hits) == Reach::Uncounted;
        let lines = || covered.changed.iter().filter(is_uncounted);
        let is_defined = |line: &&Changed| {
            let mut definitions = file.lines.unnamed.iter();
            line.statement.is_none()
                && definitions.any(|(first, last)| (*first..=*last).contains(&line.line))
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
