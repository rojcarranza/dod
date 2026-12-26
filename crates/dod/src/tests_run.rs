//! The tests run rule: the layers of the rule file's table, in stages, the cheapest first. A stage
//! that fails is finished, and the ones after it are not started.

use std::cell::{OnceCell, RefCell};
use std::path::Path;

use dod_core::{
    File, Layer, LayerFacts, Pin, Runner, Status, Test, UNIT_MILLISECONDS, done, layer_status,
    left_out, stage_tests,
};

use crate::check::Outcome;
use crate::files::text;
use crate::layer_table::{self, Command, Row};
use crate::llvm_cov::LlvmCov;
use crate::nextest::{Nextest, Ran, Selection};
use crate::proptest;
use crate::report::{self, Check, Fix, Listed, timed};
use crate::sides::Sides;
use crate::toolchain::Toolchain;
use crate::{languages, pins, rule_file};

pub const RULE: &str = "tests run";
pub const NEXTEST: &str = "cargo-nextest";

/// The layers after the static one, stage by stage.
const STAGES: [&[Layer]; 2] = [&[Layer::Unit], &[Layer::Integration, Layer::Property]];

/// The rule's checks, apart by what the first stage alone can judge.
pub struct Judged {
    pub first: Vec<Check>,
    pub later: Vec<Check>,
    /// What ran in the later stages, with the names of the tests in each.
    pub ran: Vec<(Selection, Vec<String>)>,
    /// Why nothing that rests on every layer can start, where one did not pass.
    pub waits: Option<Fix>,
}

/// What the layers are judged on.
pub struct Project<'a> {
    pub root: &'a Path,
    pub names: &'a [String],
    pub tracked: &'a [File],
    /// `None` when no Rust file is tracked.
    pub rust: Option<(&'a Sides, &'a Toolchain)>,
    /// Whether `--static` asked for no more than the first stage.
    pub only_static: bool,
    /// What notes the lines that the tests run, where coverage is judged.
    pub notes: Option<&'a LlvmCov<'a>>,
}

/// `first` holds the other checks of the first stage, which are the static layer's tests.
pub fn check(project: &Project, first: &[Check]) -> Judged {
    let code = languages::code(project.root, project.tracked);
    let table = text(project.root, project.names, rule_file::FILE)
        .and_then(|text| layer_table::read(text.as_deref()));
    let layers = Layers {
        project,
        code: &code,
        files: languages::only(dod_core::Language::Rust, project.tracked),
        others: table.as_deref().unwrap_or_default(),
        mains: mains(project),
        change: OnceCell::new(),
        ran: RefCell::default(),
    };
    let mut judged = Judged {
        first: Vec::new(),
        later: Vec::new(),
        ran: Vec::new(),
        waits: None,
    };
    if !code.contains(&true) {
        let status = layers.status(Layer::Static, &[], Pin::Matches, Gathered::default());
        let outcome = Outcome::new(status, "no code is tracked".into());
        judged.first.push(entry(None, outcome));
        return judged;
    }
    let rows = match &table {
        Ok(rows) => rows,
        Err(why) => {
            let status = layers.status(Layer::Static, &[], Pin::Matches, Gathered::default());
            judged.first.push(entry(None, no_table(status, why)));
            judged.waits = Some(waits_for("the table of the test layers"));
            return judged;
        }
    };

    let results = report::results(first);
    judged.first.push(layers.first(&rows[0], &results));
    for row in &rows[1..] {
        if let Err(fix) = layers.runs(row) {
            let status = layers.status(row.layer, &[], Pin::Matches, Gathered::default());
            let outcome = Outcome::refused(status, fix, String::new());
            judged.first.push(entry(Some(row.layer), outcome));
        }
    }
    judged.first[0].listed.extend(later_pieces(rows));

    let mut before = named(&results);
    // The static layer says again what the rules did, unless its own row is at fault.
    let says_again = rows[0].command.is_ok() && !left(&before).is_empty();
    before.extend(judged.first.iter().skip(says_again.into()).map(label));
    for stage in STAGES {
        let mut ran = Vec::new();
        for row in rows.iter().filter(|row| stage.contains(&row.layer)) {
            if let Ok(command) = layers.runs(row) {
                ran.push(layers.judge(row.layer, command, &before));
            }
        }
        // The layers that wait all name the one stage they wait for.
        if left(&before).is_empty() {
            before.extend(ran.iter().map(label));
        }
        judged.later.extend(ran);
    }
    let left = left(&before);
    judged.waits = if project.only_static {
        Some(only_static())
    } else {
        (!left.is_empty()).then(|| waits_for(&left))
    };
    judged.ran = layers.ran.take();
    judged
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
fn mains(project: &Project) -> Option<Vec<Row>> {
    let main = &project.rust?.0.main.as_ref().ok()?.side.tree;
    let text = text(&main.root, &main.tracked, rule_file::FILE)
        .ok()
        .flatten();
    Some(layer_table::read(text.as_deref()).unwrap_or_default())
}

fn no_table(status: Status, why: &str) -> Outcome {
    let fix = Fix {
        saw: why.into(),
        cause: "dod runs the tests of the commands that the rule file names, and of no others"
            .into(),
        write: format!(
            "add a table such as this one to {}, with a command that runs tests in each layer:\n{}",
            rule_file::FILE,
            layer_table::example().trim_end()
        ),
    };
    Outcome::refused(status, fix, String::new())
}

/// The layers whose command is in order and that no version of dod runs so far.
fn later_pieces(rows: &[Row]) -> Vec<Listed> {
    let waits = |row: &&Row| matches!(row.layer, Layer::EndToEnd | Layer::Model);
    rows.iter()
        .filter(waits)
        .filter_map(|row| {
            let command = row.command.as_ref().ok()?;
            Some(Listed {
                saw: format!(
                    "dod does not run the {} layer yet, `{}`",
                    layer_table::name(row.layer),
                    command.text
                ),
                write: "run it yourself, since no result of dod's says that it passes".into(),
            })
        })
        .collect()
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
        listed: outcome.listed,
        older_findings: outcome.older,
        ..Check::new(RULE, None, "dod")
    }
}

/// What is known of one layer's tests, and of those that main's command finds.
#[derive(Default)]
struct Gathered {
    tests: Option<Vec<(String, Test)>>,
    mains: Option<Vec<String>>,
}

struct Layers<'a> {
    project: &'a Project<'a>,
    code: &'a [bool],
    /// The tracked Rust files.
    files: Vec<String>,
    /// The change's own table.
    others: &'a [Row],
    mains: Option<Vec<Row>>,
    /// Every test the change's commands choose, once a layer has to know it.
    change: OnceCell<Result<Vec<(Layer, String)>, String>>,
    ran: RefCell<Vec<(Selection, Vec<String>)>>,
}

impl Layers<'_> {
    fn status(&self, layer: Layer, command: &[String], pin: Pin, known: Gathered) -> Status {
        let tests: Option<Vec<Test>> = known
            .tests
            .map(|tests| tests.into_iter().map(|(_, test)| test).collect());
        let facts = LayerFacts {
            layer,
            command,
            pin,
            tests: tests.as_deref(),
            mains: known.mains.as_deref(),
            change: self.known_change(),
        };
        layer_status(self.code, &facts)
    }

    /// The row's command, where its runner has something in the project to run.
    fn runs<'r>(&self, row: &'r Row) -> Result<&'r Command, Fix> {
        let command = row.command.as_ref().map_err(Fix::clone)?;
        if command.runner == Runner::Nextest && self.files.is_empty() {
            return Err(Fix {
                saw: format!(
                    "`{}` of the {} layer runs Rust tests, and no Rust file is tracked",
                    command.text,
                    layer_table::name(row.layer)
                ),
                cause: "a layer has at least one test that ran and passed".into(),
                write: "name a command whose runner runs this project's own tests".into(),
            });
        }
        Ok(command)
    }

    /// The static layer, whose tests are the other checks of the first stage.
    fn first(&self, row: &Row, results: &[(&str, Status)]) -> Check {
        let command = match &row.command {
            Ok(command) => command,
            Err(fix) => {
                let status = self.status(row.layer, &[], Pin::Matches, Gathered::default());
                let outcome = Outcome::refused(status, fix.clone(), String::new());
                return entry(Some(row.layer), outcome);
            }
        };
        let statuses: Vec<Status> = results.iter().map(|(_, status)| *status).collect();
        let known = Gathered {
            tests: stage_tests(&statuses)
                .map(|tests| tests.into_iter().map(|t| (String::new(), t)).collect()),
            mains: Some(Vec::new()),
        };
        let status = self.status(row.layer, &command.words, Pin::Matches, known);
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
            Outcome::refused(status, fix, String::new())
        };
        if let Some((sides, _)) = self.project.rust {
            let listed = sides.change.unfollowed.iter().map(|saw| Listed {
                saw: saw.clone(),
                write: "take that setting out once the tests pass without it".into(),
            });
            outcome.listed.extend(listed);
        }
        entry(Some(row.layer), outcome)
    }

    /// A layer of a later stage. `before` holds every result of the stages in front of it.
    fn judge(&self, layer: Layer, command: &Command, before: &[(String, Status)]) -> Check {
        let not_run = |fix: Fix| {
            let status = self.status(layer, &command.words, Pin::Matches, Gathered::default());
            entry(Some(layer), Outcome::refused(status, fix, String::new()))
        };
        let (Some(selection), Some((sides, toolchain))) = (&command.selection, self.project.rust)
        else {
            return not_run(Fix {
                saw: format!("this version of dod does not run `{}`", command.text),
                cause: "it runs the tests of cargo-nextest alone so far".into(),
                write: "name a `cargo nextest run` command, or wait for the version that runs it"
                    .into(),
            });
        };
        if self.project.only_static {
            return not_run(only_static());
        }
        let results: Vec<Status> = before.iter().map(|(_, status)| *status).collect();
        if !done(&results) {
            return not_run(waits_for(&left(before)));
        }

        let tree = &sides.change.tree;
        let nextest = Nextest::new(self.project.root, toolchain, tree, self.project.notes);
        let state = pins::NEXTEST.judge(
            &tree.root,
            self.project.tracked,
            nextest.version(),
            RULE,
            NEXTEST,
        );
        let lock = (layer == Layer::Property)
            .then(|| proptest::pinned(tree, selection))
            .and_then(Result::err);
        let mut ran = None;
        let outcome = if let Some(fix) = state.fix {
            let status = self.status(layer, &command.words, state.pin, Gathered::default());
            Outcome::refused(status, fix, state.log)
        } else if let Some((pin, fix)) = lock {
            let status = self.status(layer, &command.words, pin, Gathered::default());
            Outcome::refused(status, fix, String::new())
        } else {
            let (outcome, took) = timed(|| self.tests(layer, command, selection, &nextest));
            ran = Some(took);
            outcome
        };
        let mut check = entry(Some(layer), outcome);
        check.log = sides.plain(&check.log);
        Check {
            language: Some("Rust"),
            tool: NEXTEST,
            tool_version: state.version,
            files: self.files.clone(),
            ran,
            ..check
        }
    }

    fn tests(
        &self,
        layer: Layer,
        command: &Command,
        selection: &Selection,
        nextest: &Nextest,
    ) -> Outcome {
        let (ran, log) = nextest.run(selection, layer);
        let mut listed = Vec::new();
        let mains = self.of_main(layer, selection, nextest, &mut listed);
        let known = Gathered {
            tests: ran.as_ref().ok().map(|ran| ran.tests.clone()),
            mains: mains.as_ref().ok().cloned(),
        };
        let status = self.status(layer, &command.words, Pin::Matches, known);
        let mut outcome = match (&ran, status) {
            (Ok(ran), Status::Pass) => Outcome::new(status, passed(layer, ran)),
            _ => {
                let mut faults = Faults::default();
                match &ran {
                    Ok(ran) => faults.of_run(layer, command, ran),
                    Err(()) => faults.add(
                        "cargo-nextest left no report of the tests that agrees with how it ended",
                        "mend what the log names",
                    ),
                }
                match &mains {
                    Ok(mains) => faults.of_main(&left_out(layer, mains, self.known_change())),
                    Err(_) => faults.add(
                        "the tests of main's command for this layer could not be compared",
                        "mend what the log names, or change the command in a change of its own",
                    ),
                }
                let why = mains.as_ref().err().map_or("", String::as_str);
                Outcome::refused(status, faults.fix(layer), format!("{log}{why}"))
            }
        };
        if let Ok(ran) = &ran {
            let names = ran.tests.iter().map(|(name, _)| name.clone());
            let ran_too = (selection.clone(), names.collect());
            self.ran.borrow_mut().push(ran_too);
            let faulty = failed(ran).len() + untried(layer, ran).len();
            outcome.counts = Some((ran.tests.len() - faulty, faulty));
            listed.extend(slow(layer, ran));
        }
        outcome.listed = listed;
        outcome
    }

    /// Every test of the change's commands, where a layer had to know them.
    fn known_change(&self) -> &[(Layer, String)] {
        let change = self.change.get().and_then(|known| known.as_ref().ok());
        change.map_or(&[], Vec::as_slice)
    }

    /// The tests that main's command for the layer finds on the change, or why nobody knows.
    fn of_main(
        &self,
        layer: Layer,
        own: &Selection,
        nextest: &Nextest,
        listed: &mut Vec<Listed>,
    ) -> Result<Vec<String>, String> {
        let mains = self.mains.as_ref().ok_or("main was not found")?;
        let row = mains.iter().find(|row| row.layer == layer);
        let Some(Ok(command)) = row.map(|row| &row.command) else {
            return Ok(Vec::new());
        };
        let Some(selection) = &command.selection else {
            listed.push(Listed {
                saw: format!(
                    "main's command for this layer is `{}`, which this version of dod does not run",
                    command.text
                ),
                write: "see for yourself that its tests still run".into(),
            });
            return Ok(Vec::new());
        };
        if selection == own {
            return Ok(Vec::new());
        }
        let change = self.change.get_or_init(|| {
            let mut change = Vec::new();
            for row in self.others.iter() {
                let command = row.command.as_ref().ok();
                let runs = STAGES.iter().any(|stage| stage.contains(&row.layer));
                if let Some(selection) = command.and_then(|c| c.selection.as_ref()).filter(|_| runs)
                {
                    let tests = nextest.list(selection)?;
                    change.extend(tests.into_iter().map(|test| (row.layer, test)));
                }
            }
            Ok(change)
        });
        change.as_ref().map_err(String::clone)?;
        nextest.list(selection)
    }
}

fn passed(layer: Layer, ran: &Ran) -> String {
    let passed = format!("tests that passed: {}", ran.tests.len());
    match ran.tests.iter().map(|(_, test)| test.cases).min() {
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
}

impl Faults {
    fn add(&mut self, saw: &str, write: &str) {
        self.saw.push(saw.into());
        self.write.push(write.into());
    }

    fn of_run(&mut self, layer: Layer, command: &Command, ran: &Ran) {
        if ran.tests.is_empty() {
            self.add(
                &format!("no test ran for `{}`", command.text),
                "add a test that the command finds",
            );
        }
        let (failed, untried) = (failed(ran), untried(layer, ran));
        if !failed.is_empty() {
            self.add(
                &format!("tests that failed: {}", failed.join(", ")),
                "mend the code or the test that the log names",
            );
        }
        if !untried.is_empty() {
            self.add(
                &format!("tests that ran no generated input: {}", untried.join(", ")),
                "use proptest's `proptest!` for them, or move them to another layer",
            );
        }
    }

    fn of_main(&mut self, left: &[&String]) {
        let left: Vec<&str> = left.iter().map(|name| name.as_str()).collect();
        if !left.is_empty() {
            self.add(
                &format!(
                    "tests that main's command runs and the change's do not: {}",
                    left.join(", ")
                ),
                "have the change's commands run them too, and a property test in the property layer",
            );
        }
    }

    fn fix(self, layer: Layer) -> Fix {
        Fix {
            saw: self.saw.join("; "),
            cause: format!(
                "a layer passes when a test of it ran, every one passed{}, and none that main's \
                 command runs is left out",
                if layer == Layer::Property {
                    " on generated inputs"
                } else {
                    ""
                }
            ),
            write: format!("{}, then run dod check again", self.write.join("; ")),
        }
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
    let left = results.iter().filter(|(_, status)| !done(&[*status]));
    let left: Vec<&str> = left.map(|(name, _)| name.as_str()).collect();
    left.join(", ")
}
