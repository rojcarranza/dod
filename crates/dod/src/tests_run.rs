//! The tests run rule: the layers of the rule file's table, in stages, the cheapest first. A stage
//! that fails is finished, and the ones after it are not started.

use std::cell::{OnceCell, RefCell};
use std::path::Path;

use dod_core::{
    File, Language, Layer, LayerFacts, Pin, RanTest, Status, Test, UNIT_MILLISECONDS, done,
    layer_status, left_out, stage_tests,
};

use crate::check::Outcome;
use crate::files::text;
use crate::issues::{Issue, Wait};
use crate::layer_table::{self, Command, Row};
use crate::report::{self, Check, Fix, Listed, timed};
use crate::runners::{Notes, Ran, Runners, Selection};
use crate::sides::{Sides, Tree};
use crate::toolchain::Toolchain;
use crate::{languages, nextest, progress, rule_file};

pub const RULE: &str = "tests run";

/// The layers after the static one, stage by stage.
const STAGES: [&[Layer]; 2] = [&[Layer::Unit], &[Layer::Integration, Layer::Property]];

/// The rule's checks, apart by what the first stage alone can judge.
pub struct Judged {
    pub first: Vec<Check>,
    pub later: Vec<Check>,
    /// What cargo-nextest ran in the later stages, with the names of the tests in each.
    pub ran: Vec<(nextest::Selection, Vec<String>)>,
    /// Every test that ran, whichever runner has it.
    pub tests: Vec<RanTest>,
    /// Why nothing that rests on every layer can start, where one did not pass.
    pub waits: Option<(Wait, Fix)>,
}

/// What the layers are judged on.
pub struct Project<'a> {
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

/// `first` holds the other checks of the first stage, which are the static layer's tests.
pub fn check(project: &Project, first: &[Check]) -> Judged {
    let code = languages::code(project.root, project.tracked);
    let language = if languages::only(Language::Rust, project.tracked).is_empty() {
        Language::Shell
    } else {
        Language::Rust
    };
    let table = text(project.root, project.names, rule_file::FILE)
        .and_then(|text| layer_table::read(text.as_deref(), language));
    let layers = Layers {
        project,
        code: &code,
        runners: project.sides.map(|sides| Runners {
            project: project.root,
            tracked: project.tracked,
            tree: &sides.change.tree,
            toolchain: project.toolchain,
            notes: project.notes,
        }),
        others: table.as_deref().unwrap_or_default(),
        mains: mains(project, language),
        change: OnceCell::new(),
        ran: RefCell::default(),
        tests: RefCell::default(),
    };
    let mut judged = Judged {
        first: Vec::new(),
        later: Vec::new(),
        ran: Vec::new(),
        tests: Vec::new(),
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
            judged
                .first
                .push(entry(None, no_table(status, why, language)));
            judged.waits = Some((
                Wait::Stage(vec![RULE.into()]),
                waits_for("the table of the test layers"),
            ));
            return judged;
        }
    };

    let results = report::results(first);
    judged.first.push(layers.first(&rows[0], &results));
    for row in &rows[1..] {
        if let Err(fix) = layers.runs(row) {
            let status = layers.status(row.layer, &[], Pin::Matches, Gathered::default());
            judged
                .first
                .push(entry(Some(row.layer), bad_row(status, fix)));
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
        Some((Wait::Gate, only_static()))
    } else {
        (!left.is_empty()).then(|| (Wait::Stage(names(&before)), waits_for(&left)))
    };
    judged.ran = layers.ran.take();
    judged.tests = layers.tests.take();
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
fn no_files(layer: Layer, command: &Command, language: Language) -> Fix {
    let language = languages::name(language);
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
        issues: outcome.issues,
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
    /// `None` when no file is tracked in a language that dod judges.
    runners: Option<Runners<'a>>,
    /// The change's own table.
    others: &'a [Row],
    mains: Option<Vec<Row>>,
    /// Every test the change's commands choose, once a layer has to know it.
    change: OnceCell<Result<Vec<(Layer, String)>, String>>,
    ran: RefCell<Vec<(nextest::Selection, Vec<String>)>>,
    tests: RefCell<Vec<RanTest>>,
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
        let is_rust = matches!(&command.selection, Some(Selection::Nextest(_)));
        if is_rust && self.project.toolchain.is_none() {
            return Err(no_files(row.layer, command, Language::Rust));
        }
        Ok(command)
    }

    /// The static layer, whose tests are the other checks of the first stage.
    fn first(&self, row: &Row, results: &[(&str, Status)]) -> Check {
        let command = match &row.command {
            Ok(command) => command,
            Err(fix) => {
                let status = self.status(row.layer, &[], Pin::Matches, Gathered::default());
                return entry(Some(row.layer), bad_row(status, fix.clone()));
            }
        };
        let statuses: Vec<Status> = results.iter().map(|(_, status)| *status).collect();
        let known = Gathered {
            tests: stage_tests(&statuses)
                .map(|tests| tests.into_iter().map(|t| (String::new(), t)).collect()),
            mains: Some(Vec::new()),
        };
        let status = self.status(row.layer, &command.words, Pin::Matches, known);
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

    /// A layer of a later stage. `before` holds every result of the stages in front of it.
    fn judge(&self, layer: Layer, command: &Command, before: &[(String, Status)]) -> Check {
        let not_run = |fix: Fix| {
            let status = self.status(layer, &command.words, Pin::Matches, Gathered::default());
            entry(Some(layer), bad_row(status, fix))
        };
        let waits = |wait: Wait, fix: Fix| Check {
            waits: Some(wait),
            ..not_run(fix)
        };
        let Some(selection) = &command.selection else {
            return not_run(Fix {
                saw: format!("this version of dod does not run `{}`", command.text),
                cause: "it runs the tests of cargo-nextest, bats and `dod prop` so far".into(),
                write: "name a command that starts one of those, or wait for the version that \
                        runs this one"
                    .into(),
            });
        };
        if self.project.only_static {
            return waits(Wait::Gate, only_static());
        }
        let results: Vec<Status> = before.iter().map(|(_, status)| *status).collect();
        if !done(&results) {
            return waits(Wait::Stage(names(before)), waits_for(&left(before)));
        }

        let (Some(sides), Some(runners)) = (self.project.sides, &self.runners) else {
            let known = Gathered {
                tests: Some(Vec::new()),
                mains: Some(Vec::new()),
            };
            let status = self.status(layer, &command.words, Pin::Matches, known);
            let fix = no_files(layer, command, selection.language());
            return entry(Some(layer), bad_row(status, fix));
        };
        progress::on(RULE, selection.tool());
        let state = runners.state(selection, layer);
        let mut ran = None;
        let outcome = if let Some(fix) = state.fix {
            let status = self.status(layer, &command.words, state.pin, Gathered::default());
            Outcome {
                issues: state.issue.into_iter().collect(),
                ..Outcome::refused(status, fix, state.log)
            }
        } else {
            let (outcome, took) = timed(|| self.tests(layer, command, selection, runners));
            ran = Some(took);
            outcome
        };
        let mut check = entry(Some(layer), outcome);
        check.log = sides.plain(&check.log);
        sides.plain_issues(&mut check.issues);
        Check {
            language: Some(languages::name(selection.language())),
            tool: selection.tool(),
            tool_version: state.version,
            files: languages::only(selection.language(), self.project.tracked),
            ran,
            ..check
        }
    }

    fn tests(
        &self,
        layer: Layer,
        command: &Command,
        selection: &Selection,
        runners: &Runners,
    ) -> Outcome {
        let (ran, log) = runners.run(selection, layer);
        let mut listed = Vec::new();
        let mains = self.of_main(layer, selection, runners, &mut listed);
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
                    Ok(ran) => faults.of_run(layer, command, ran, runners.tree),
                    Err(()) => faults.unread(
                        &format!(
                            "{} left no report of the tests that agrees with how it ended",
                            selection.tool()
                        ),
                        "mend what the log names",
                    ),
                }
                match &mains {
                    Ok(mains) => faults.of_main(&left_out(layer, mains, self.known_change())),
                    Err(_) => faults.unread(
                        "the tests of main's command for this layer could not be compared",
                        "mend what the log names, or change the command in a change of its own",
                    ),
                }
                let why = mains.as_ref().err().map_or("", String::as_str);
                let log = format!("{log}{why}");
                let (fix, issues) = faults.end(layer, &log);
                Outcome {
                    issues,
                    ..Outcome::refused(status, fix, log)
                }
            }
        };
        if let Ok(ran) = &ran {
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
        runners: &Runners,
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
                    let tests = runners.list(selection)?;
                    change.extend(tests.into_iter().map(|test| (row.layer, test)));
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
    issues: Vec<Issue>,
    /// Which of those the log tells more of.
    from_log: Vec<usize>,
}

impl Faults {
    fn add(&mut self, saw: &str, write: &str) {
        self.saw.push(saw.into());
        self.write.push(write.into());
    }

    /// One that only the log tells more of.
    fn unread(&mut self, saw: &str, write: &str) {
        self.add(saw, write);
        self.from_log.push(self.issues.len());
        self.issue(saw, write, Issue::default());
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
            self.add(
                &format!("tests that failed: {}", failed.join(", ")),
                "mend the code or the test that the log names",
            );
            for name in failed {
                let said = ran.said.get(name).map_or("", String::as_str);
                let known = failure(name, said, tree);
                let own = known.name.clone().unwrap_or_default();
                self.issue(&format!("{own} failed"), "mend the code or the test", known);
            }
        }
        if !untried.is_empty() {
            let write = match command.selection.as_ref().map(Selection::language) {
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

    fn of_main(&mut self, left: &[&String]) {
        let left: Vec<&str> = left.iter().map(|name| name.as_str()).collect();
        if !left.is_empty() {
            let write = "have the change's commands run them too, and a property test in the property layer";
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
