//! The tests run rule: the layers of the rule file's table that the project needs, in stages, the
//! cheapest first. A stage that fails is finished, and the ones after it are not started.

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use dod_core::{
    Chosen, File, Language, Layer, LayerFacts, Pin, RanTest, Runs, Source, Status, Test,
    UNIT_MILLISECONDS, done, layer_status, left_out, source, stage_tests, waits,
};

use crate::adapters::Adapters;
use crate::after_merge::{self, Newest};
use crate::check::Outcome;
use crate::files::{self, text};
use crate::github::{Answer, Host};
use crate::issues::{Issue, Wait};
use crate::layer_faults::{Faults, failed, passed, slow, untried, without_programs};
use crate::layer_rows::Rows;
use crate::layer_table::{self, Command, Row};
use crate::needs::Needs;
use crate::report::{self, Check, Fix, Listed, timed};
use crate::runners::{Ran, Runners, Selection, Undone};
use crate::sides::{Sides, Tree};
use crate::tested::{self, Notes, TESTED, Tested};
use crate::{alone, build_settings, contract, languages, progress, prop, rule_file, tlc};

pub const RULE: &str = "tests run";

/// The stages after the static layer whose tests show which lines ran.
const STAGES: [&[Layer]; 2] = [&[Layer::Unit], &[Layer::Integration, Layer::Property]];
/// The last stage but for the end-to-end layer: the slowest layers, whose tests count for no line
/// of the product. Of that stage only the end-to-end layer and the models may wait for the merge.
const BESIDE_END_TO_END: [Layer; 5] = [
    Layer::Model,
    Layer::Fuzz,
    Layer::Smoke,
    Layer::LibraryContract,
    Layer::ProgramContract,
];

/// What some layers ran, with the names of the tests in each.
pub type Noted = Vec<(Selection, Vec<String>)>;

/// The rule's checks up to the last stage, apart by what the first stage alone can judge.
#[derive(Default)]
pub struct Judged {
    pub first: Vec<Check>,
    pub later: Vec<Check>,
    /// Of the later stages.
    pub ran: Noted,
    /// Why nothing that rests on every one of these layers can start, where one did not pass.
    pub waits: Option<(Wait, Fix)>,
    /// What a second run of the unit tests shows, for Honest tests to list.
    pub alone: Vec<Listed>,
}

/// What the last stage gave, and what every layer gave together.
pub struct Last {
    pub checks: Vec<Check>,
    pub ran: Noted,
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
    /// The code in each language, with its tools.
    pub code: &'a Adapters<'a>,
    /// Whether `--static` asked for no more than the first stage.
    pub only_static: bool,
    /// What notes the lines that the tests run, where coverage is judged.
    pub notes: Notes<'a>,
}

/// Every stage but the last. `first` holds the other checks of the first stage, which are the
/// static layer's tests.
pub fn check<'a>(project: &'a Project<'a>, first: &[Check]) -> (Judged, Layers<'a>) {
    let holds = |language: Language| project.tracked.iter().any(|file| language.holds(file));
    let examples = tested::of_project(holds);
    let table = text(project.root, project.names, rule_file::FILE)
        .and_then(|text| layer_table::read(text.as_deref(), examples));
    let needs = Needs::read(project);
    let mut layers = Layers {
        project,
        runners: project.sides.map(|sides| Runners {
            project: project.root,
            tracked: project.tracked,
            tree: &sides.change.tree,
            main: sides.main.as_ref().ok().map(|main| &main.side.tree),
            libraries: needs.libraries.clone(),
            code: project.code,
            notes: project.notes,
            tlc: OnceCell::new(),
        }),
        needs,
        rows: Rows {
            own: Vec::new(),
            mains: mains(project, examples),
        },
        change: OnceCell::new(),
        ran: RefCell::default(),
        tests: RefCell::default(),
        before: Vec::new(),
        answers: RefCell::default(),
        newest: RefCell::default(),
        alone: RefCell::default(),
        edited: Vec::new(),
    };
    let mut judged = Judged::default();
    if !layers.needs.has_code() {
        let status = layers.status(Layer::Static, None, Pin::Matches, Gathered::default());
        let outcome = Outcome::new(status, "no code is tracked".into());
        judged.first.push(entry(None, outcome));
        return (judged, layers);
    }
    match table {
        // No test of a kind that the project does not need runs, and none is asked for.
        Ok(rows) => {
            let needs = |row: &Row| layers.needs.applies(row.layer) != Some(false);
            layers.rows.own = rows.into_iter().filter(needs).collect();
        }
        Err(why) => {
            let status = layers.status(Layer::Static, None, Pin::Matches, Gathered::default());
            let needs = |layer| layers.needs.applies(layer) == Some(true);
            judged
                .first
                .push(entry(None, no_table(status, &why, examples, needs)));
            judged.waits = Some((
                Wait::Stage(vec![RULE.into()]),
                waits_for("the table of the test layers"),
            ));
            return (judged, layers);
        }
    }

    let (is_static_named, results) = (layers.rows.own[0].command.is_ok(), report::results(first));
    judged
        .first
        .push(layers.first(&layers.rows.own[0], &results));
    for row in &layers.rows.own[1..] {
        let is_needed = layers.needs.applies(row.layer).is_some();
        if let (true, Err(fix)) = (is_needed, layers.runs(row)) {
            let status = layers.status(row.layer, None, Pin::Matches, Gathered::default());
            judged.first.push(Check {
                command: layers.rows.told_apart(row),
                ..entry(Some(row.layer), bad_row(status, fix))
            });
        }
    }

    judged.first.extend(layers.set_aside());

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

/// The files and folders that the unit layer's commands name.
pub fn unit_paths(root: &Path, tracked: &[File]) -> Vec<String> {
    let names: Vec<String> = tracked.iter().map(|file| file.path.clone()).collect();
    let rows = rows(root, &names).into_iter();
    let unit = rows.filter(|row| row.layer == Layer::Unit);
    let paths = unit.filter_map(|row| Some(row.command.ok()?.selection?.paths().to_vec()));
    paths.flatten().collect()
}

/// The scripts that the commands of `dod prop` run on one side, by their names there.
pub fn scripts(tree: &Tree) -> Vec<String> {
    let rows = rows(&tree.root, &tree.tracked).into_iter();
    let chosen = rows.filter_map(|row| match row.command.ok()?.selection {
        Some(Selection::Prop(chosen)) => Some(prop::list(&tree.root, &chosen)),
        _ => None,
    });
    chosen.flatten().collect()
}

/// The table of a rule file, or no row where dod cannot read one.
fn rows(root: &Path, names: &[String]) -> Vec<Row> {
    let text = text(root, names, rule_file::FILE).ok().flatten();
    // Nobody reads the examples of a refusal here.
    layer_table::read(text.as_deref(), TESTED[0]).unwrap_or_default()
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
fn mains(project: &Project, examples: &Tested) -> Option<Vec<Row>> {
    let main = &project.sides?.main.as_ref().ok()?.side.tree;
    let text = text(&main.root, &main.tracked, rule_file::FILE)
        .ok()
        .flatten();
    Some(layer_table::read(text.as_deref(), examples).unwrap_or_default())
}

fn no_table(
    status: Status,
    why: &str,
    examples: &Tested,
    needs: impl Fn(Layer) -> bool,
) -> Outcome {
    let fix = Fix {
        saw: why.into(),
        cause: "dod runs the tests of the commands that the rule file names, and of no others"
            .into(),
        write: format!(
            "add a table such as this one to {}, with a command that runs tests in each layer:\n{}",
            rule_file::FILE,
            layer_table::example(examples, needs).trim_end()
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
    ran: Option<Result<Ran, Undone>>,
    /// The tests that the change's command finds, or why nobody knows, where main's run stands for
    /// the layer.
    found: Option<Result<Vec<bool>, String>>,
    /// The tests that main's command finds on the change, or why nobody knows.
    mains: Result<Vec<String>, String>,
    /// The workflow of a layer that waits for the merge, and its newest run.
    after: Option<(&'c str, Rc<Newest>)>,
    log: String,
}

pub struct Layers<'a> {
    project: &'a Project<'a>,
    needs: Needs,
    /// `None` when no file is tracked in a language that dod judges.
    runners: Option<Runners<'a>>,
    rows: Rows,
    /// Every test the change's commands choose, once a layer has to know it.
    change: OnceCell<Result<Vec<Chosen<String>>, String>>,
    ran: RefCell<Noted>,
    tests: RefCell<Vec<RanTest>>,
    /// Every result of the stages so far.
    before: Vec<(String, Status)>,
    answers: RefCell<Vec<Answer>>,
    /// Main's newest run by the name of the layer, whose commands all wait for the same one.
    newest: RefCell<BTreeMap<&'static str, Rc<Newest>>>,
    alone: RefCell<Vec<Listed>>,
    /// The languages in which the change edits tests that no layer but the end-to-end one may run.
    edited: Vec<Language>,
}

impl Layers<'_> {
    /// The last stage. It comes after the lines that the stages before it ran are read, since its
    /// tests count for none but their own. `waits` is why it cannot start, and `edited` names the
    /// languages in which the change edits tests that no stage before it ran. `left` says for which
    /// of them that still holds, given what the last stage ran so far.
    pub fn last(
        mut self,
        waits: Option<(Wait, Fix)>,
        edited: &[Language],
        left: impl Fn(&Noted) -> Vec<Language>,
    ) -> Last {
        if let Some(runners) = &mut self.runners {
            runners.notes.keep(edited);
        }
        // Only what these ran tells whether an edited test is one of the end-to-end layer. Until
        // then that layer counts as waiting where it may, so that no test of theirs moves into it.
        let others = self.judge_all(&BESIDE_END_TO_END);
        if !edited.is_empty() && self.may_end_to_end_wait() {
            self.edited = left(&self.ran.borrow());
            // It says of each test whether its layer waits.
            self.change = OnceCell::new();
        }
        let mut checks = self.judge_all(&[Layer::EndToEnd]);
        checks.extend(others);
        self.end(&checks);
        Last {
            checks,
            waits: waits.or_else(|| self.unmet()),
            ran: self.ran.take(),
            tests: self.tests.take(),
            answers: self.answers.take(),
        }
    }

    /// Keeps the last stage from starting, over a rule that was judged before it and refused.
    pub fn stop_over(&mut self, rule: &str) {
        self.before.push((rule.into(), Status::Fail));
    }

    /// The stages so far that did not pass, for what starts once they did.
    fn unmet(&self) -> Option<(Wait, Fix)> {
        let left = left(&self.before);
        (!left.is_empty()).then(|| (Wait::Stage(names(&self.before)), waits_for(&left)))
    }

    fn stage(&mut self, stage: &[Layer]) -> Vec<Check> {
        let checks = self.judge_all(stage);
        self.end(&checks);
        checks
    }

    /// The layers that wait all name the one stage they wait for.
    fn end(&mut self, stage: &[Check]) {
        if left(&self.before).is_empty() {
            self.before.extend(stage.iter().map(label));
        }
    }

    /// The checks of these layers of one stage, none of which waits for another.
    fn judge_all(&self, layers: &[Layer]) -> Vec<Check> {
        let mut ran = Vec::new();
        let rows = self.rows.own.iter();
        for row in rows.filter(|row| layers.contains(&row.layer)) {
            if self.needs.applies(row.layer).is_none() {
                ran.push(self.unknown(row.layer));
            } else if let Ok(command) = self.runs(row)
                // Only the static layer's command starts no runner.
                && let Some(selection) = &command.selection
            {
                ran.push(Check {
                    command: self.rows.told_apart(row),
                    ..self.judge(row.layer, command, selection)
                });
            }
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
            runs: command.map_or(&Runs::Gate, |command| self.runs_in(layer, command)),
            mains_runs: self.rows.mains_runs(layer),
            newest: newest.unwrap_or(dod_core::Newest::Unknown),
            tests: tests.as_deref(),
            found: known.found.as_deref(),
            mains: known.mains.as_deref(),
            change: self.known_change(),
        };
        layer_status(self.needs.tracked(), &facts)
    }

    /// The workflow that runs the layer after the merge, where main's table names it too.
    fn waits<'c>(&self, layer: Layer, command: &'c Command) -> Option<&'c str> {
        match self.runs_in(layer, command) {
            Runs::AfterMerge(workflow) if self.may_wait(layer, command) => Some(workflow),
            _ => None,
        }
    }

    fn may_end_to_end_wait(&self) -> bool {
        let mut rows = self.rows.own.iter();
        rows.any(|row| {
            let command = row.command.as_ref();
            row.layer == Layer::EndToEnd && command.is_ok_and(|c| self.may_wait(row.layer, c))
        })
    }

    fn may_wait(&self, layer: Layer, command: &Command) -> bool {
        waits(layer, &command.runs, self.rows.mains_runs(layer))
    }

    /// Where the layer runs. Main's run says nothing of the tests that a change edits, so the gate
    /// runs their layer whatever the table says.
    fn runs_in<'c>(&self, layer: Layer, command: &'c Command) -> &'c Runs {
        let mut edited = self.edited.iter();
        let is_noted = |one: &Language| {
            let mut commands = self.rows.commands(layer);
            commands.any(|command| tested::is_noted(*one, command))
        };
        if layer == Layer::EndToEnd && edited.any(is_noted) {
            &Runs::Gate
        } else {
            &command.runs
        }
    }

    fn holds(&self, language: Language) -> bool {
        let mut tracked = self.project.tracked.iter();
        tracked.any(|file| language.holds(file))
    }

    /// The row's command, where its runner has something in the project to run.
    fn runs<'r>(&self, row: &'r Row) -> Result<&'r Command, Fix> {
        let command = row.command.as_ref().map_err(Fix::clone)?;
        let selection = command.selection.as_ref();
        match selection.and_then(Selection::needs_files_of) {
            Some(language) if !self.holds(language) => {
                Err(no_files(row.layer, command, Some(language)))
            }
            _ => Ok(command),
        }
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
        outcome.listed.extend(self.needs.gone());
        outcome.listed.extend(self.other_builds());
        if let Some(sides) = self.project.sides {
            let unfollowed = sides.change.unfollowed.iter();
            let unfollowed = unfollowed.filter(|(language, _)| self.holds(*language));
            outcome.listed.extend(unfollowed.map(|(_, saw)| Listed {
                saw: saw.clone(),
                write: "take that setting out once the tests pass without it".into(),
            }));
            if self.holds(Language::Rust) {
                outcome.listed.extend(build_settings::listed(sides));
            }
        }
        Check {
            waits,
            ..entry(Some(row.layer), outcome)
        }
    }

    /// The layers whose tests cargo builds with another profile than its debug ones, which stop a
    /// test at an overflow and at a failed `debug_assert!`. A project may want that, so it refuses
    /// nothing.
    fn other_builds(&self) -> Vec<Listed> {
        let profile = |command: &Command| {
            let profile = command.selection.as_ref()?.profile();
            profile.map(String::from)
        };
        let of_row = |row: &Row| {
            let own = profile(row.command.as_ref().ok()?)?;
            if ["dev", "test"].contains(&own.as_str()) {
                return None;
            }
            let mut mains = self.rows.mains_commands(row.layer).filter_map(profile);
            let main = match &self.rows.mains {
                None => "",
                Some(_) if mains.any(|main| main == own) => ", as on main",
                Some(_) => ", unlike on main",
            };
            Some(Listed {
                saw: format!(
                    "the {} layer builds its tests with cargo's `{own}` profile{main}, so one that \
                     fails only in a debug build may pass",
                    layer_table::name(row.layer)
                ),
                write: "take the profile out of the command, or see for yourself that its tests \
                        pass in a debug build too"
                    .into(),
            })
        };
        let mut listed: Vec<Listed> = Vec::new();
        for one in self.rows.own.iter().filter_map(of_row) {
            if !listed.contains(&one) {
                listed.push(one);
            }
        }
        listed
    }

    /// The kinds of test that the project does not need. The report names contract tests once,
    /// though a library and a program each have their own.
    fn set_aside(&self) -> Vec<Check> {
        let is_out = |layer| self.needs.applies(layer) == Some(false);
        let contracts = [Layer::LibraryContract, Layer::ProgramContract];
        let kinds = [
            (Layer::Smoke, is_out(Layer::Smoke)),
            (Layer::ProgramContract, contracts.into_iter().all(is_out)),
        ];
        let out = kinds.into_iter().filter(|(_, is_out)| *is_out);
        out.map(|(layer, _)| {
            let status = self.status(layer, None, Pin::Matches, Gathered::default());
            entry(Some(layer), Outcome::new(status, self.needs.why_not(layer)))
        })
        .collect()
    }

    /// Why a layer of a later stage cannot start yet, where something keeps it.
    fn waiting(&self, layer: Layer, command: Option<&Command>) -> Option<Check> {
        let results: Vec<Status> = self.before.iter().map(|(_, status)| *status).collect();
        let (wait, fix) = if self.project.only_static {
            (Wait::Gate, only_static())
        } else if !done(&results) {
            let stage = Wait::Stage(names(&self.before));
            (stage, waits_for(&left(&self.before)))
        } else {
            return None;
        };
        let status = self.status(layer, command, Pin::Matches, Gathered::default());
        Some(Check {
            waits: Some(wait),
            ..entry(Some(layer), Outcome::refused(status, fix, String::new()))
        })
    }

    /// A layer of which nobody can tell whether the project needs it.
    fn unknown(&self, layer: Layer) -> Check {
        self.waiting(layer, None).unwrap_or_else(|| {
            let status = self.status(layer, None, Pin::Matches, Gathered::default());
            let fix = Fix {
                saw: self.needs.why_not(layer),
                cause: "the packages of the change and of main say whether the project needs \
                        these tests"
                    .into(),
                write: "mend that, then run dod check again".into(),
            };
            entry(Some(layer), Outcome::refused(status, fix, String::new()))
        })
    }

    /// A layer of a later stage.
    fn judge(&self, layer: Layer, command: &Command, selection: &Selection) -> Check {
        if let Some(waiting) = self.waiting(layer, Some(command)) {
            return waiting;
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
            let mut known = self.newest.borrow_mut();
            let newest = known.entry(name).or_insert_with(|| {
                let newest = after_merge::newest(files, host, &mut answers, workflow, name);
                Rc::new(newest)
            });
            (workflow, Rc::clone(newest))
        });
        let newest = after.as_ref().map(|(_, newest)| &**newest);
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
            mains: self.of_main(layer, command, runners),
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
            newest: known.after.as_ref().map(|(_, newest)| &**newest),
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
            let tests = ran.tests.iter().flat_map(|(name, test)| {
                let names = [Some(name.as_str()), selection.whole(name)];
                names.into_iter().flatten().map(|name| RanTest {
                    layer,
                    name: name.into(),
                    test: *test,
                })
            });
            // An issue names tests that the project wrote, and dod itself compares a library.
            if layer != Layer::LibraryContract {
                self.tests.borrow_mut().extend(tests);
            }
            let names = ran.tests.iter().map(|(name, _)| name.clone());
            let ran_too = (selection.clone(), names.collect());
            self.ran.borrow_mut().push(ran_too);
            let faulty = failed(ran).len() + untried(layer, ran).len();
            outcome.counts = Some((ran.tests.len() - faulty, faulty));
            outcome.listed.extend(slow(layer, ran));
            if layer == Layer::Unit && status == Status::Pass {
                let starting = self.starting(selection, runners, ran.milliseconds);
                self.alone.borrow_mut().extend(starting);
            }
            outcome.listed.extend(ran.noted.iter().cloned());
        }
        if layer == Layer::LibraryContract {
            outcome
                .listed
                .extend(contract::new_ones(&runners.libraries));
        } else if self.rows.is_first(layer, command) {
            outcome.listed.extend(self.not_held(layer));
        }
        if self.rows.is_first(layer, command) {
            outcome.listed.extend(self.here(layer, command, &after));
        }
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
            (Some(Err(Some((saw, write)))), _) => faults.unread(saw, write),
            (Some(Err(None)), _) => {
                let tool = known.selection.tool();
                let saw = match layer {
                    Layer::LibraryContract => format!("{tool} could not compare every library"),
                    _ => {
                        format!("{tool} left no report of the tests that agrees with how it ended")
                    }
                };
                faults.unread(&saw, "mend what the log names");
            }
            (None, Some((workflow, newest))) => {
                if let Newest::Unknown(gap) = &**newest {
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

    /// Main's rows for the layer, where dod cannot start its command to learn which tests it finds.
    fn not_held(&self, layer: Layer) -> Vec<Listed> {
        let unknown = self.rows.of_main(layer).filter_map(|row| {
            let fix = row.command.as_ref().err()?;
            Some(Listed {
                saw: format!(
                    "the tests of main's command for this layer are not known: on main, {}",
                    fix.saw
                ),
                write: "see for yourself that its tests still run".into(),
            })
        });
        unknown.collect()
    }

    /// Why the gate ran a layer that the change's table has run after the merge.
    fn here(
        &self,
        layer: Layer,
        command: &Command,
        after: &Option<(&str, Rc<Newest>)>,
    ) -> Option<Listed> {
        let Runs::AfterMerge(workflow) = &command.runs else {
            return None;
        };
        match after {
            None if self.may_wait(layer, command) => Some(Listed {
                saw: format!(
                    "the gate ran this layer, because the change edits tests that no other layer \
                     ran, and main's run in {workflow} says nothing of them"
                ),
                write: "nothing: the layer waits for the merge again once these tests are on main"
                    .into(),
            }),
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

    /// The tests that main's commands for the layer find on the change, or why nobody knows. The
    /// layer's first command answers for them, and a command that the change has kept needs no
    /// comparing.
    fn of_main(
        &self,
        layer: Layer,
        own: &Command,
        runners: &Runners,
    ) -> Result<Vec<String>, String> {
        if self.rows.mains.is_none() {
            return Err("main was not found".into());
        }
        let gone = self.rows.gone(layer);
        if gone.is_empty() || !self.rows.is_first(layer, own) {
            return Ok(Vec::new());
        }
        let change = self.change.get_or_init(|| {
            let mut change = Vec::new();
            for row in &self.rows.own {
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
        let lists = gone.into_iter().map(|selection| runners.list(selection));
        Ok(lists.collect::<Result<Vec<_>, _>>()?.concat())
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
    let mut names: Vec<String> = left.map(|(name, _)| name.clone()).collect();
    // A library's contract and a program's are one layer to who reads this.
    names.dedup();
    names
}
