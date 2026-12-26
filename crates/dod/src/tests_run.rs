//! The tests run rule: the layers of the rule file's table, in stages, the cheapest first. A stage
//! that fails is finished, and the ones after it are not started.

use std::cell::{OnceCell, RefCell};
use std::path::Path;

use dod_core::{
    Chosen, File, Language, Layer, LayerFacts, Pin, RanTest, Runs, Source, Status, Test,
    UNIT_MILLISECONDS, done, layer_status, left_out, source, stage_tests, waits,
};

use crate::after_merge::{self, Newest};
use crate::check::Outcome;
use crate::files::{self, text};
use crate::github::{Answer, Host};
use crate::issues::{Issue, Wait};
use crate::layer_table::{self, Command, Row};
use crate::report::{self, Check, Fix, Listed, timed};
use crate::runners::{Notes, Ran, Runners, Selection};
use crate::sides::{Sides, Tree};
use crate::toolchain::Toolchain;
use crate::{alone, languages, nextest, progress, rule_file, tlc};

pub const RULE: &str = "tests run";

/// The stages after the static layer whose tests show which lines ran.
const STAGES: [&[Layer]; 2] = [&[Layer::Unit], &[Layer::Integration, Layer::Property]];
/// The last stage: the slowest layers, and the only ones that may wait for the merge.
const LAST: &[Layer] = &[Layer::EndToEnd, Layer::Model];

/// The rule's checks up to the last stage, apart by what the first stage alone can judge.
#[derive(Default)]
pub struct Judged {
    pub first: Vec<Check>,
    pub later: Vec<Check>,
    /// What cargo-nextest ran in the later stages, with the names of the tests in each.
    pub ran: Vec<(nextest::Selection, Vec<String>)>,
    /// Why nothing that rests on every one of these layers can start, where one did not pass.
    pub waits: Option<(Wait, Fix)>,
    /// What a second run of the unit tests shows, for Honest tests to list.
    pub alone: Option<Listed>,
}

/// What the last stage gave, and what every layer gave together.
pub struct Last {
    pub checks: Vec<Check>,
    /// Every test that ran here, whichever runner has it. Main's run of a layer adds none.
    pub tests: Vec<RanTest>,
    /// Why nothing that rests on every layer can start, where one did not pass.
    pub waits: Option<(Wait, Fix)>,
    /// What GitHub answered for the layers that wait for the merge.
    pub answers: Vec<Answer>,
}

/// What the layers are judged on.
pub struct Project<'a> {
    pub files: &'a files::Project,
    pub host: &'a Host,
    pub root: &'a Path,
    pub names: &'a [String],
    pub tracked: &'a [File],
    /// `None` when no file is tracked in a language that dod judges.
    pub sides: Option<&'a Sides>,
    /// `None` when no Rust file is tracked.
    pub toolchain: Option<&'a Toolchain>,
    /// Whether `--static` asked for no more than the first stage.
    pub only_static: bool,
    /// What notes the lines that the tests run, where coverage is judged.
    pub notes: Notes<'a>,
}

/// Every stage but the last. `first` holds the other checks of the first stage, which are the
/// static layer's tests.
pub fn check<'a>(project: &'a Project<'a>, first: &[Check]) -> (Judged, Layers<'a>) {
    let language = if languages::only(Language::Rust, project.tracked).is_empty() {
        Language::Shell
    } else {
        Language::Rust
    };
    let table = text(project.root, project.names, rule_file::FILE)
        .and_then(|text| layer_table::read(text.as_deref(), language));
    let mut layers = Layers {
        project,
        code: languages::code(project.root, project.tracked),
        runners: project.sides.map(|sides| Runners {
            project: project.root,
            tracked: project.tracked,
            tree: &sides.change.tree,
            toolchain: project.toolchain,
            notes: project.notes,
            tlc: OnceCell::new(),
        }),
        rows: Vec::new(),
        mains: mains(project, language),
        change: OnceCell::new(),
        ran: RefCell::default(),
        tests: RefCell::default(),
        before: Vec::new(),
        answers: RefCell::default(),
        alone: RefCell::default(),
    };
    let mut judged = Judged::default();
    if !layers.code.contains(&true) {
        let status = layers.status(Layer::Static, None, Pin::Matches, Gathered::default());
        let outcome = Outcome::new(status, "no code is tracked".into());
        judged.first.push(entry(None, outcome));
        return (judged, layers);
    }
    match table {
        Ok(rows) => layers.rows = rows,
        Err(why) => {
            let status = layers.status(Layer::Static, None, Pin::Matches, Gathered::default());
            judged
                .first
                .push(entry(None, no_table(status, &why, language)));
            judged.waits = Some((
                Wait::Stage(vec![RULE.into()]),
                waits_for("the table of the test layers"),
            ));
            return (judged, layers);
        }
    }

    let (is_static_named, results) = (layers.rows[0].command.is_ok(), report::results(first));
    judged.first.push(layers.first(&layers.rows[0], &results));
    for row in &layers.rows[1..] {
        if let Err(fix) = layers.runs(row) {
            let status = layers.status(row.layer, None, Pin::Matches, Gathered::default());
            judged
                .first
                .push(entry(Some(row.layer), bad_row(status, fix)));
        }
    }

    layers.before = named(&results);
    // The static layer says again what the rules did, unless its own row is at fault.
    let says_again = is_static_named && !left(&layers.before).is_empty();
    let of_layers = judged.first.iter().skip(says_again.into()).map(label);
    layers.before.extend(of_layers);
    for stage in STAGES {
        judged.later.extend(layers.stage(stage));
    }
    judged.waits = if project.only_static {
        Some((Wait::Gate, only_static()))
    } else {
        layers.unmet()
    };
    judged.ran = layers.ran.take();
    judged.alone = layers.alone.take();
    (judged, layers)
}

/// The files and folders that the unit layer's command has bats run.
pub fn unit_paths(root: &Path, tracked: &[File]) -> Vec<String> {
    let names: Vec<String> = tracked.iter().map(|file| file.path.clone()).collect();
    let text = text(root, &names, rule_file::FILE).ok().flatten();
    // The language is that of the example in a refusal, which nobody reads here.
    let rows = layer_table::read(text.as_deref(), Language::Shell).unwrap_or_default();
    let unit = rows.into_iter().find(|row| row.layer == Layer::Unit);
    match unit.and_then(|row| row.command.ok()?.selection) {
        Some(Selection::Bats(chosen)) => chosen.paths().to_vec(),
        _ => Vec::new(),
    }
}

/// Why nothing of the later stages runs under `--static`.
fn only_static() -> Fix {
    Fix {
        saw: "`--static` asks for the first stage alone".into(),
        cause: "the tests run in the stages after it".into(),
        write: "run `dod check`, which is the gate".into(),
    }
}

fn waits_for(left: &str) -> Fix {
    Fix {
        saw: format!("a stage before this one did not pass: {left}"),
        cause: "the cheapest checks run first, and a stage starts once the ones before it passed"
            .into(),
        write: "mend what those say, then run dod check again".into(),
    }
}

/// The commands on main, or `None` when main is not known. A main with no table names none.
fn mains(project: &Project, language: Language) -> Option<Vec<Row>> {
    let main = &project.sides?.main.as_ref().ok()?.side.tree;
    let text = text(&main.root, &main.tracked, rule_file::FILE)
        .ok()
        .flatten();
    Some(layer_table::read(text.as_deref(), language).unwrap_or_default())
}

fn no_table(status: Status, why: &str, language: Language) -> Outcome {
    let fix = Fix {
        saw: why.into(),
        cause: "dod runs the tests of the commands that the rule file names, and of no others"
            .into(),
        write: format!(
            "add a table such as this one to {}, with a command that runs tests in each layer:\n{}",
            rule_file::FILE,
            layer_table::example(language).trim_end()
        ),
    };
    let words = why.strip_prefix("AGENTS.md has ").unwrap_or(why);
    Outcome {
        issues: vec![Issue::of(&fix).at(rule_file::FILE).says(words)],
        ..Outcome::refused(status, fix, String::new())
    }
}

/// For a row of the table that names no command dod can run.
fn bad_row(status: Status, fix: Fix) -> Outcome {
    Outcome {
        issues: vec![Issue::of(&fix).at(rule_file::FILE)],
        ..Outcome::refused(status, fix, String::new())
    }
}

/// For a command whose runner finds no test, since nothing is written in its language.
fn no_files(layer: Layer, command: &Command, language: Option<Language>) -> Fix {
    let language = language.map_or("TLA+", languages::name);
    Fix {
        saw: format!(
            "`{}` of the {} layer runs {language} tests, and no {language} file is tracked",
            command.text,
            layer_table::name(layer)
        ),
        cause: "a layer has at least one test that ran and passed".into(),
        write: "name a command whose runner runs this project's own tests".into(),
    }
}

fn entry(layer: Option<Layer>, outcome: Outcome) -> Check {
    Check {
        layer: layer.map(layer_table::name),
        status: outcome.status,
        detail: outcome.detail,
        files: outcome.files.unwrap_or_default(),
        counts: outcome.counts,
        log: outcome.log,
        fix: outcome.fix,
        issues: outcome.issues,
        listed: outcome.listed,
        older_findings: outcome.older,
        ..Check::new(RULE, None, "dod")
    }
}

/// What is known of one layer's tests, and of those that main's command finds.
#[derive(Default)]
struct Gathered<'a> {
    tests: Option<Vec<(String, Test)>>,
    /// The tests that the change's command finds, where main's run stands for the layer.
    found: Option<Vec<bool>>,
    mains: Option<Vec<String>>,
    /// Main's newest run, for a layer that waits for the merge.
    newest: Option<&'a Newest>,
}

/// What one layer gave, where it was started or main's run was asked for.
struct Known<'c> {
    selection: &'c Selection,
    /// `None` where the gate did not start the layer, and `Err` where its runner did not do its
    /// work.
    ran: Option<Result<Ran, ()>>,
    /// The tests that the change's command finds, or why nobody knows, where main's run stands for
    /// the layer.
    found: Option<Result<Vec<bool>, String>>,
    /// The tests that main's command finds on the change, or why nobody knows.
    mains: Result<Vec<String>, String>,
    /// The workflow of a layer that waits for the merge, and its newest run.
    after: Option<(&'c str, Newest)>,
    log: String,
}

pub struct Layers<'a> {
    project: &'a Project<'a>,
    code: Vec<bool>,
    /// `None` when no file is tracked in a language that dod judges.
    runners: Option<Runners<'a>>,
    /// The change's own table, or no row where there is none to judge by.
    rows: Vec<Row>,
    mains: Option<Vec<Row>>,
    /// Every test the change's commands choose, once a layer has to know it.
    change: OnceCell<Result<Vec<Chosen<String>>, String>>,
    ran: RefCell<Vec<(nextest::Selection, Vec<String>)>>,
    tests: RefCell<Vec<RanTest>>,
    /// Every result of the stages so far.
    before: Vec<(String, Status)>,
    answers: RefCell<Vec<Answer>>,
    alone: RefCell<Option<Listed>>,
}

impl Layers<'_> {
    /// The last stage. It comes after the lines that the other layers ran are read, since its tests
    /// count for none. `waits` is why it cannot start.
    pub fn last(mut self, waits: Option<(Wait, Fix)>) -> Last {
        // Bash takes several times as long where it notes each command.
        if let Some(runners) = &mut self.runners {
            runners.notes.shell = None;
        }
        Last {
            checks: self.stage(LAST),
            waits: waits.or_else(|| self.unmet()),
            tests: self.tests.take(),
            answers: self.answers.take(),
        }
    }

    /// The stages so far that did not pass, for what starts once they did.
    fn unmet(&self) -> Option<(Wait, Fix)> {
        let left = left(&self.before);
        (!left.is_empty()).then(|| (Wait::Stage(names(&self.before)), waits_for(&left)))
    }

    fn stage(&mut self, stage: &[Layer]) -> Vec<Check> {
        let mut ran = Vec::new();
        for row in self.rows.iter().filter(|row| stage.contains(&row.layer)) {
            if let Ok(command) = self.runs(row) {
                ran.push(self.judge(row.layer, command));
            }
        }
        // The layers that wait all name the one stage they wait for.
        if left(&self.before).is_empty() {
            self.before.extend(ran.iter().map(label));
        }
        ran
    }

    /// `command` is `None` where the table names none that dod can start.
    fn status(&self, layer: Layer, command: Option<&Command>, pin: Pin, known: Gathered) -> Status {
        let tests: Option<Vec<Test>> = known
            .tests
            .map(|tests| tests.into_iter().map(|(_, test)| test).collect());
        let newest = known.newest.map(Newest::facts);
        let facts = LayerFacts {
            layer,
            command: command.map_or(&[], |command| &command.words),
            pin,
            runs: command.map_or(&Runs::Gate, |command| &command.runs),
            mains_runs: self.mains_command(layer).map(|command| &command.runs),
            newest: newest.unwrap_or(dod_core::Newest::Unknown),
            tests: tests.as_deref(),
            found: known.found.as_deref(),
            mains: known.mains.as_deref(),
            change: self.known_change(),
        };
        layer_status(&self.code, &facts)
    }

    /// Main's command for a layer, where main is known and names one that dod can start.
    fn mains_command(&self, layer: Layer) -> Option<&Command> {
        let mut rows = self.mains.iter().flatten();
        rows.find(|row| row.layer == layer)?.command.as_ref().ok()
    }

    /// The workflow that runs the layer after the merge, where main's table names it too.
    fn waits<'c>(&self, layer: Layer, command: &'c Command) -> Option<&'c str> {
        let mains = self.mains_command(layer).map(|command| &command.runs);
        match &command.runs {
            Runs::AfterMerge(workflow) if waits(layer, &command.runs, mains) => Some(workflow),
            _ => None,
        }
    }

    /// The row's command, where its runner has something in the project to run.
    fn runs<'r>(&self, row: &'r Row) -> Result<&'r Command, Fix> {
        let command = row.command.as_ref().map_err(Fix::clone)?;
        let is_rust = matches!(&command.selection, Some(Selection::Nextest(_)));
        if is_rust && self.project.toolchain.is_none() {
            return Err(no_files(row.layer, command, Some(Language::Rust)));
        }
        Ok(command)
    }

    /// The static layer, whose tests are the other checks of the first stage.
    fn first(&self, row: &Row, results: &[(&str, Status)]) -> Check {
        let command = match &row.command {
            Ok(command) => command,
            Err(fix) => {
                let status = self.status(row.layer, None, Pin::Matches, Gathered::default());
                return entry(Some(row.layer), bad_row(status, fix.clone()));
            }
        };
        let statuses: Vec<Status> = results.iter().map(|(_, status)| *status).collect();
        let known = Gathered {
            tests: stage_tests(&statuses)
                .map(|tests| tests.into_iter().map(|t| (String::new(), t)).collect()),
            mains: Some(Vec::new()),
            ..Gathered::default()
        };
        let status = self.status(row.layer, Some(command), Pin::Matches, known);
        let mut waits = None;
        let mut outcome = if status == Status::Pass {
            let passed = statuses.iter().filter(|s| **s == Status::Pass).count();
            let mut outcome = Outcome::new(
                status,
                format!("rules of the first stage that passed: {passed}"),
            );
            outcome.counts = Some((passed, 0));
            outcome
        } else {
            let fix = Fix {
                saw: format!(
                    "rules of the first stage that did not pass: {}",
                    left(&named(results))
                ),
                cause: "the static layer is the other rules of the first stage".into(),
                write: "mend what those say, then run dod check again".into(),
            };
            // The line of the list is that of the rule itself.
            waits = Some(Wait::Stage(names(&named(results))));
            Outcome::refused(status, fix, String::new())
        };
        if let (Some(sides), Some(_)) = (self.project.sides, self.project.toolchain) {
            let listed = sides.change.unfollowed.iter().map(|saw| Listed {
                saw: saw.clone(),
                write: "take that setting out once the tests pass without it".into(),
            });
            outcome.listed.extend(listed);
        }
        Check {
            waits,
            ..entry(Some(row.layer), outcome)
        }
    }

    /// A layer of a later stage.
    fn judge(&self, layer: Layer, command: &Command) -> Check {
        let waits = |wait: Wait, fix: Fix| {
            let status = self.status(layer, Some(command), Pin::Matches, Gathered::default());
            Check {
                waits: Some(wait),
                ..entry(Some(layer), Outcome::refused(status, fix, String::new()))
            }
        };
        let selection = match &command.selection {
            Some(selection) if !self.project.only_static => selection,
            _ => return waits(Wait::Gate, only_static()),
        };
        let results: Vec<Status> = self.before.iter().map(|(_, status)| *status).collect();
        if !done(&results) {
            let stage = Wait::Stage(names(&self.before));
            return waits(stage, waits_for(&left(&self.before)));
        }

        let (Some(sides), Some(runners)) = (self.project.sides, &self.runners) else {
            let known = Gathered {
                tests: Some(Vec::new()),
                mains: Some(Vec::new()),
                ..Gathered::default()
            };
            let status = self.status(layer, Some(command), Pin::Matches, known);
            let fix = no_files(layer, command, selection.language());
            return entry(Some(layer), bad_row(status, fix));
        };
        progress::on(RULE, selection.tool());
        let state = runners.state(selection, layer);
        let mut ran = None;
        let outcome = if let Some(fix) = state.fix {
            let status = self.status(layer, Some(command), state.pin, Gathered::default());
            Outcome {
                issues: state.issues,
                ..Outcome::refused(status, fix, state.log)
            }
        } else {
            let outcome;
            (outcome, ran) = self.tests(layer, command, selection, runners);
            outcome
        };
        let mut check = entry(Some(layer), outcome);
        check.log = sides.plain(&check.log);
        sides.plain_issues(&mut check.issues);
        Check {
            language: selection.language().map(languages::name),
            tool: selection.tool(),
            tool_version: state.version,
            files: match selection.language() {
                Some(language) => languages::only(language, self.project.tracked),
                None => runners.list(selection).unwrap_or_default(),
            },
            ran,
            ..check
        }
    }

    /// What the layer gave, and when its runner ran, where the gate started it.
    fn tests(
        &self,
        layer: Layer,
        command: &Command,
        selection: &Selection,
        runners: &Runners,
    ) -> (Outcome, Option<(u64, u64)>) {
        let after = self.waits(layer, command).map(|workflow| {
            let mut answers = self.answers.borrow_mut();
            let Project { files, host, .. } = self.project;
            let name = layer_table::name(layer);
            let newest = after_merge::newest(files, host, &mut answers, workflow, name);
            (workflow, newest)
        });
        let newest = after.as_ref().map(|(_, newest)| newest);
        let place = source(
            newest.is_some(),
            newest.map_or(dod_core::Newest::Unknown, Newest::facts),
        );
        let (ran, log, took) = match place {
            Source::Gate => {
                let ((ran, log), took) = timed(|| runners.run(selection, layer));
                (Some(ran), log, Some(took))
            }
            Source::Main | Source::Unknown => (None, String::new(), None),
        };
        let known = Known {
            selection,
            ran,
            // Main's run says nothing of the tests that the change holds.
            found: (place == Source::Main).then(|| runners.found(selection)),
            mains: self.of_main(layer, selection, runners),
            after,
            log,
        };
        let gathered = Gathered {
            tests: known
                .ran
                .as_ref()
                .and_then(|ran| Some(ran.as_ref().ok()?.tests.clone())),
            found: known.found.as_ref().and_then(|found| found.clone().ok()),
            mains: known.mains.as_ref().ok().cloned(),
            newest: known.after.as_ref().map(|(_, newest)| newest),
        };
        let status = self.status(layer, Some(command), Pin::Matches, gathered);
        let mut outcome = match (&known.ran, &known.after, status) {
            (Some(Ok(ran)), _, Status::Pass) => Outcome::new(status, passed(layer, ran)),
            (_, Some((workflow, newest)), Status::Pass) => {
                Outcome::new(status, newest.says(workflow))
            }
            _ => self.refused(status, layer, command, runners, &known),
        };
        let Known { ran, after, .. } = known;
        if let Some(Ok(ran)) = &ran {
            let tests = ran.tests.iter().map(|(name, test)| RanTest {
                layer,
                name: name.clone(),
                test: *test,
            });
            self.tests.borrow_mut().extend(tests);
            if let Selection::Nextest(chosen) = selection {
                let names = ran.tests.iter().map(|(name, _)| name.clone());
                let ran_too = (chosen.clone(), names.collect());
                self.ran.borrow_mut().push(ran_too);
            }
            let faulty = failed(ran).len() + untried(layer, ran).len();
            outcome.counts = Some((ran.tests.len() - faulty, faulty));
            outcome.listed.extend(slow(layer, ran));
            if layer == Layer::Unit && status == Status::Pass {
                let starting = self.starting(selection, runners, ran.milliseconds);
                self.alone.replace(starting);
            }
        }
        outcome.listed.extend(self.not_held(layer));
        outcome.listed.extend(self.here(layer, command, &after));
        outcome.listed.extend(self.redeclared(selection, runners));
        (outcome, took)
    }

    /// What a second run of the unit tests shows, after a first one of so many milliseconds.
    fn starting(
        &self,
        selection: &Selection,
        runners: &Runners,
        milliseconds: u64,
    ) -> Option<Listed> {
        let starting = if milliseconds > UNIT_MILLISECONDS {
            Err("the first run took too long to do it twice".into())
        } else {
            runners.starting(selection, alone::limit(milliseconds))
        };
        without_programs(starting.map_err(|log| match self.project.sides {
            Some(sides) => sides.plain(&log),
            None => log,
        }))
    }

    /// A layer that was started, or that main's run stands for, and that does not pass.
    fn refused(
        &self,
        status: Status,
        layer: Layer,
        command: &Command,
        runners: &Runners,
        known: &Known,
    ) -> Outcome {
        let mut faults = Faults::default();
        match (&known.ran, &known.after) {
            (Some(Ok(ran)), _) => faults.of_run(layer, command, ran, runners.tree),
            (Some(Err(())), _) => faults.unread(
                &format!(
                    "{} left no report of the tests that agrees with how it ended",
                    known.selection.tool()
                ),
                "mend what the log names",
            ),
            (None, Some((workflow, newest))) => {
                if let Newest::Unknown(gap) = newest {
                    faults.alone(&newest.says(workflow), &gap.mend);
                }
            }
            (None, None) => {}
        }
        match &known.found {
            Some(Ok(found)) => faults.of_found(layer, command, found),
            Some(Err(_)) => faults.unread(
                &format!("dod cannot read every test that `{}` finds", command.text),
                "mend what the log names",
            ),
            None => {}
        }
        match &known.mains {
            Ok(mains) => {
                let waits = known.after.is_some();
                faults.of_main(&left_out(layer, waits, mains, self.known_change()));
            }
            Err(_) => faults.unread(
                "the tests of main's command for this layer could not be compared",
                "mend what the log names, or change the command in a change of its own",
            ),
        }
        let mut log = known.log.clone();
        let found = known.found.as_ref().and_then(|found| found.as_ref().err());
        for why in [found, known.mains.as_ref().err()].into_iter().flatten() {
            log.push_str(why);
        }
        let (fix, issues) = faults.end(layer, &log);
        Outcome {
            issues,
            ..Outcome::refused(status, fix, log)
        }
    }

    /// Main's row for the layer, where dod cannot start its command to learn which tests it finds.
    fn not_held(&self, layer: Layer) -> Option<Listed> {
        let row = self.mains.iter().flatten().find(|row| row.layer == layer)?;
        let fix = row.command.as_ref().err()?;
        Some(Listed {
            saw: format!(
                "the tests of main's command for this layer are not known: on main, {}",
                fix.saw
            ),
            write: "see for yourself that its tests still run".into(),
        })
    }

    /// Why the gate ran a layer that the change's table has run after the merge.
    fn here(
        &self,
        layer: Layer,
        command: &Command,
        after: &Option<(&str, Newest)>,
    ) -> Option<Listed> {
        let Runs::AfterMerge(workflow) = &command.runs else {
            return None;
        };
        match after {
            None => Some(Listed {
                saw: format!(
                    "the gate ran this layer, because main's table does not have it run after the \
                     merge in {workflow}"
                ),
                write: "nothing: once this table is on main, the layer waits for the merge".into(),
            }),
            Some((_, newest)) if source(true, newest.facts()) == Source::Gate => Some(Listed {
                saw: format!("the gate ran this layer, because {}", newest.says(workflow)),
                write: format!(
                    "have {workflow} pass on main and keep its JUnit reports in an artifact named \
                     {}, so that the next change need not run the layer here",
                    layer_table::name(layer)
                ),
            }),
            Some(_) => None,
        }
    }

    /// The configs of a model that declare another verdict than on main.
    fn redeclared(&self, selection: &Selection, runners: &Runners) -> Vec<Listed> {
        let main = self
            .project
            .sides
            .and_then(|sides| sides.main.as_ref().ok());
        match (selection, main) {
            (Selection::Tlc(chosen), Some(main)) => {
                let configs = tlc::list(&runners.tree.root, chosen);
                tlc::redeclared(&main.side.tree.root, &runners.tree.root, &configs)
            }
            _ => Vec::new(),
        }
    }

    /// Every test of the change's commands, where a layer had to know them.
    fn known_change(&self) -> &[Chosen<String>] {
        let change = self.change.get().and_then(|known| known.as_ref().ok());
        change.map_or(&[], Vec::as_slice)
    }

    /// The tests that main's command for the layer finds on the change, or why nobody knows.
    fn of_main(
        &self,
        layer: Layer,
        own: &Selection,
        runners: &Runners,
    ) -> Result<Vec<String>, String> {
        if self.mains.is_none() {
            return Err("main was not found".into());
        }
        let command = self.mains_command(layer);
        let Some(selection) = command.and_then(|command| command.selection.as_ref()) else {
            return Ok(Vec::new());
        };
        if selection == own {
            return Ok(Vec::new());
        }
        let change = self.change.get_or_init(|| {
            let mut change = Vec::new();
            for row in &self.rows {
                let Ok(command) = &row.command else { continue };
                if let Some(selection) = &command.selection {
                    let tests = runners.list(selection)?;
                    let waits = self.waits(row.layer, command).is_some();
                    change.extend(tests.into_iter().map(|test| Chosen {
                        layer: row.layer,
                        waits,
                        test,
                    }));
                }
            }
            Ok(change)
        });
        change.as_ref().map_err(String::clone)?;
        runners.list(selection)
    }
}

fn passed(layer: Layer, ran: &Ran) -> String {
    let passed = format!("tests that passed: {}", ran.tests.len());
    let must_fail = ran.tests.iter().filter(|(_, test)| test.must_fail).count();
    match ran.tests.iter().map(|(_, test)| test.cases).min() {
        Some(fewest) if layer == Layer::Model => format!(
            "configs that gave the verdict they declare: {}. Those that break a promise: \
             {must_fail}. States that the smallest found: {fewest}",
            ran.tests.len()
        ),
        Some(fewest) if layer == Layer::Property => {
            format!("{passed}, each on {fewest} generated inputs or more")
        }
        _ => passed,
    }
}

fn failed(ran: &Ran) -> Vec<&str> {
    let failed = ran.tests.iter().filter(|(_, test)| !test.passed);
    failed.map(|(name, _)| name.as_str()).collect()
}

/// The property tests that passed with no input.
fn untried(layer: Layer, ran: &Ran) -> Vec<&str> {
    let is_empty = |test: &Test| layer == Layer::Property && test.passed && test.cases == 0;
    let untried = ran.tests.iter().filter(|(_, test)| is_empty(test));
    untried.map(|(name, _)| name.as_str()).collect()
}

/// What a run of the unit tests with no program on their search path shows.
fn without_programs(starting: Result<Vec<String>, String>) -> Option<Listed> {
    match starting {
        Ok(tests) => (!tests.is_empty()).then(|| Listed {
            saw: format!(
                "unit tests that fail with no program on the search path: {}",
                tests.join(", ")
            ),
            write: "test the code without that program, or move them to the integration layer"
                .into(),
        }),
        Err(log) => {
            let log = log.trim();
            // What a tool quotes stands below the first line, where a secret is looked for.
            let gap = if log.contains('\n') { "\n" } else { " " };
            Some(Listed {
                saw: format!(
                    "the unit tests did not run a second time with no program on the search \
                     path:{gap}{log}"
                ),
                write: "look for yourself which of them start a program".into(),
            })
        }
    }
}

fn slow(layer: Layer, ran: &Ran) -> Option<Listed> {
    (layer == Layer::Unit && ran.milliseconds > UNIT_MILLISECONDS).then(|| Listed {
        saw: format!(
            "the unit tests took {} seconds, over the {} they may take",
            ran.milliseconds / 1000,
            UNIT_MILLISECONDS / 1000
        ),
        write: "make the slow ones faster, or move them to the integration layer".into(),
    })
}

/// Why a layer that was started does not pass, and what mends each point.
#[derive(Default)]
struct Faults {
    saw: Vec<String>,
    write: Vec<String>,
    issues: Vec<Issue>,
    /// Which of those the log tells more of.
    from_log: Vec<usize>,
}

impl Faults {
    fn add(&mut self, saw: &str, write: &str) {
        self.saw.push(saw.into());
        self.write.push(write.into());
    }

    /// One that is an issue as it stands.
    fn alone(&mut self, saw: &str, write: &str) {
        self.add(saw, write);
        self.issue(saw, write, Issue::default());
    }

    /// One that only the log tells more of.
    fn unread(&mut self, saw: &str, write: &str) {
        self.from_log.push(self.issues.len());
        self.alone(saw, write);
    }

    fn issue(&mut self, saw: &str, write: &str, known: Issue) {
        self.issues.push(Issue {
            words: saw.into(),
            saw: saw.into(),
            fix: format!("{write}, then run `dod check` again"),
            ..known
        });
    }

    fn of_run(&mut self, layer: Layer, command: &Command, ran: &Ran, tree: &Tree) {
        if ran.tests.is_empty() {
            self.unread(
                &format!("no test ran for `{}`", command.text),
                "add a test that the command finds",
            );
        }
        let (failed, untried) = (failed(ran), untried(layer, ran));
        if !failed.is_empty() {
            let (saw, each, write) = if layer == Layer::Model {
                (
                    "configs that did not give the verdict they declare",
                    "did not give the verdict it declares",
                    "mend the design, its spec or the config",
                )
            } else {
                ("tests that failed", "failed", "mend the code or the test")
            };
            self.add(
                &format!("{saw}: {}", failed.join(", ")),
                &format!("{write} that the log names"),
            );
            for name in failed {
                let said = ran.said.get(name).map_or("", String::as_str);
                let known = failure(name, said, tree);
                let own = known.name.clone().unwrap_or_default();
                self.issue(&format!("{own} {each}"), write, known);
            }
        }
        let must_fail = ran.tests.iter().any(|(_, test)| test.must_fail);
        if layer == Layer::Model && !ran.tests.is_empty() && !must_fail {
            self.none_breaks();
        }
        if !untried.is_empty() {
            let write = match command.selection.as_ref().and_then(Selection::language) {
                Some(Language::Shell) => {
                    "write them as scripts that `dod prop` runs, or move them to another layer"
                }
                _ => "use proptest's `proptest!` for them, or move them to another layer",
            };
            self.add(
                &format!("tests that ran no generated input: {}", untried.join(", ")),
                write,
            );
            for name in untried {
                self.issue(
                    &format!("{name} ran no generated input"),
                    write,
                    Issue::default(),
                );
            }
        }
    }

    /// A model that shows nowhere that it can fail.
    fn none_breaks(&mut self) {
        self.alone(
            "no config there has to break a promise",
            "add a config that leaves out the step that keeps a promise, with the line \
             `\\* Verdict: breaks <name>` for that promise",
        );
    }

    /// The tests that the change's command finds, where main's run stands for the layer.
    fn of_found(&mut self, layer: Layer, command: &Command, found: &[bool]) {
        if found.is_empty() {
            self.alone(
                &format!("`{}` finds no test in this change", command.text),
                "add a test that the command finds",
            );
        } else if layer == Layer::Model && !found.contains(&true) {
            self.none_breaks();
        }
    }

    fn of_main(&mut self, left: &[&String]) {
        let left: Vec<&str> = left.iter().map(|name| name.as_str()).collect();
        if !left.is_empty() {
            let write = "have the change's commands run them too, a property test in the property \
                         layer and one that main runs in the gate in a layer of the gate";
            self.add(
                &format!(
                    "tests that main's command runs and the change's do not: {}",
                    left.join(", ")
                ),
                write,
            );
            for name in left {
                let saw = format!("main's command runs {name}, and the change's do not");
                self.issue(&saw, write, Issue::default());
            }
        }
    }

    fn end(mut self, layer: Layer, log: &str) -> (Fix, Vec<Issue>) {
        for at in self.from_log {
            self.issues[at].code = log.trim_end().into();
        }
        let fix = Fix {
            saw: self.saw.join("; "),
            cause: match layer {
                Layer::Model => "a model passes when each config gives the verdict it declares, \
                                 one of them breaks a promise, and none that main's command runs \
                                 is left out"
                    .into(),
                _ => format!(
                    "a layer passes when a test of it ran, every one passed{}, and none that \
                     main's command runs is left out",
                    if layer == Layer::Property {
                        " on generated inputs"
                    } else {
                        ""
                    }
                ),
            },
            write: format!("{}, then run dod check again", self.write.join("; ")),
        };
        for issue in &mut self.issues {
            issue.cause.clone_from(&fix.cause);
        }
        (fix, self.issues)
    }
}

/// A failed test, with the place that it names and what it said of it.
fn failure(name: &str, said: &str, tree: &Tree) -> Issue {
    let (target, own) = name.split_once(' ').unwrap_or((name, name));
    let mut lines = said.lines();
    // `thread 'two' (7) panicked at src/lib.rs:10:9:`, or bats' `(in test file two.bats, line 3)`.
    let panicked = lines.find_map(|line| {
        let mut place = line
            .split_once(" panicked at ")?
            .1
            .trim_end_matches(':')
            .rsplitn(3, ':');
        let column = place.next()?.parse().ok()?;
        let line = place.next()?.parse().ok()?;
        Some((place.next()?, line, Some(column)))
    });
    let is_note = |line: &&str| {
        line.starts_with("note: run with `RUST_BACKTRACE") || line.starts_with("stack backtrace:")
    };
    let after: Vec<&str> = lines.take_while(|line| !is_note(line)).collect();
    let in_bats = said.lines().find_map(|line| {
        let place = line.trim_start_matches('(').strip_suffix(')')?;
        let (file, line) = place.split_once("test file ")?.1.rsplit_once(", line ")?;
        Some((file, line.parse().ok()?, None))
    });
    let place = panicked.or(in_bats);
    let place = place.filter(|(file, ..)| tree.tracked.iter().any(|name| name == file));
    let file = place.map(|(file, ..)| file);
    // bats and `dod prop` call a test by its file.
    let file = file.or_else(|| {
        tree.tracked
            .iter()
            .map(String::as_str)
            .find(|f| *f == target)
    });
    let code = if panicked.is_some() {
        after.join("\n")
    } else {
        said.into()
    };
    Issue {
        file: file.map(String::from),
        line: place.map(|(_, line, _)| line),
        column: place.and_then(|(_, _, column)| column),
        name: Some(own.into()),
        code: code.trim_matches('\n').into(),
        ..Issue::default()
    }
}

fn named(results: &[(&str, Status)]) -> Vec<(String, Status)> {
    let results = results.iter();
    results
        .map(|(rule, status)| (rule.to_string(), *status))
        .collect()
}

fn label(check: &Check) -> (String, Status) {
    let layer = check.layer.unwrap_or_default();
    (format!("the {layer} layer"), check.status)
}

/// What keeps the next stage from starting.
fn left(results: &[(String, Status)]) -> String {
    names(results).join(", ")
}

fn names(results: &[(String, Status)]) -> Vec<String> {
    let left = results.iter().filter(|(_, status)| !done(&[*status]));
    left.map(|(name, _)| name.clone()).collect()
}
