//! What the report says of a test layer that ran: what a pass shows, and why a layer does not pass
//! with what mends each point.

use dod_core::{Layer, UNIT_MILLISECONDS, fewest_inputs, is_generated};

use crate::issues::Issue;
use crate::layer_table::Command;
use crate::prop;
use crate::report::{Fix, Listed};
use crate::runners::{Ran, Selection};
use crate::sides::Tree;
use crate::tested::{self, TESTED};

pub fn passed(layer: Layer, ran: &Ran) -> String {
    let passed = format!("tests that passed: {}", ran.tests.len());
    let must_fail = ran.tests.iter().filter(|(_, test)| test.must_fail).count();
    match ran.tests.iter().map(|(_, test)| test.cases).min() {
        Some(fewest) if layer == Layer::Model => format!(
            "configs that gave the verdict they declare: {}. Those that break a promise: \
             {must_fail}. States that the smallest found: {fewest}",
            ran.tests.len()
        ),
        Some(fewest) if is_generated(layer) => {
            format!("{passed}, each on {fewest} generated inputs or more")
        }
        _ if layer == Layer::LibraryContract => {
            format!("libraries that keep main's contract: {}", ran.tests.len())
        }
        _ => passed,
    }
}

pub fn failed(ran: &Ran) -> Vec<&str> {
    let failed = ran.tests.iter().filter(|(_, test)| !test.passed);
    failed.map(|(name, _)| name.as_str()).collect()
}

/// The property or fuzz tests that passed on fewer inputs than their layer asks for, each with how
/// many those were.
pub fn untried(layer: Layer, ran: &Ran) -> Vec<(&str, usize)> {
    let tests = ran.tests.iter();
    let untried = tests.filter(|(_, test)| test.passed && test.cases < fewest_inputs(layer));
    untried
        .map(|(name, test)| (name.as_str(), test.cases))
        .collect()
}

/// What a run of the unit tests with no program on their search path shows.
pub fn without_programs(starting: Result<Vec<String>, String>) -> Option<Listed> {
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

pub fn slow(layer: Layer, ran: &Ran) -> Option<Listed> {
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
pub struct Faults {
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
    pub fn alone(&mut self, saw: &str, write: &str) {
        self.add(saw, write);
        self.issue(saw, write, Issue::default());
    }

    /// One that only the log tells more of.
    pub fn unread(&mut self, saw: &str, write: &str) {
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

    pub fn of_run(&mut self, layer: Layer, command: &Command, ran: &Ran, tree: &Tree) {
        if ran.tests.is_empty() {
            self.unread(
                &format!("no test ran for `{}`", command.text),
                "add a test that the command finds",
            );
        }
        let (unmarked, failed): (Vec<_>, Vec<_>) = failed(ran)
            .into_iter()
            .partition(|name| ran.unmarked.contains_key(*name));
        if !failed.is_empty() {
            let (saw, each, write) = match layer {
                Layer::Model => (
                    "configs that did not give the verdict they declare",
                    "did not give the verdict it declares",
                    "mend the design, its spec or the config",
                ),
                Layer::LibraryContract => (
                    "libraries that break main's contract",
                    "breaks main's contract",
                    "raise the version as far as such a break asks, or keep what users have",
                ),
                _ => ("tests that failed", "failed", "mend the code or the test"),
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
        if !unmarked.is_empty() {
            self.unmarked(&unmarked, ran, tree);
        }
        let must_fail = ran.tests.iter().any(|(_, test)| test.must_fail);
        if layer == Layer::Model && !ran.tests.is_empty() && !must_fail {
            self.none_breaks();
        }
        let (few, none): (Vec<_>, Vec<_>) = untried(layer, ran)
            .into_iter()
            .partition(|(_, inputs)| *inputs > 0);
        let language = command.selection.as_ref().and_then(Selection::language);
        let tested = language.map_or(TESTED[0], tested::of);
        let generated = &tested.generated;
        if !none.is_empty() {
            let write = match layer {
                Layer::Fuzz => generated.none_of_fuzz,
                _ => generated.none,
            };
            let names: Vec<&str> = none.iter().map(|(name, _)| *name).collect();
            self.add(
                &format!("tests that ran no generated input: {}", names.join(", ")),
                write,
            );
            for name in names {
                self.issue(
                    &format!("{name} ran no generated input"),
                    write,
                    Issue::default(),
                );
            }
        }
        if !few.is_empty() {
            self.few(layer, &few, generated.few);
        }
    }

    /// Scripts that may not be started, each for want of the executable mark on a file.
    fn unmarked(&mut self, names: &[&str], ran: &Ran, tree: &Tree) {
        let file = |name: &&str| ran.unmarked[*name].clone();
        let mut files: Vec<String> = names.iter().map(file).collect();
        files.sort();
        files.dedup();
        self.add(
            &format!(
                "tests that did not start, with no executable mark: {}",
                names.join(", ")
            ),
            &prop::mark(&files),
        );
        for name in names {
            self.issue(
                &format!("{name} did not start: it has no executable mark"),
                &prop::mark(&[file(name)]),
                failure(name, &ran.said[*name], tree),
            );
        }
    }

    /// Tests that ran on fewer inputs than dod asks for.
    fn few(&mut self, layer: Layer, few: &[(&str, usize)], write: &str) {
        let fewest = fewest_inputs(layer);
        let each = few
            .iter()
            .map(|(name, inputs)| format!("{name} ({inputs})"));
        let each: Vec<String> = each.collect();
        self.add(
            &format!(
                "tests that ran on fewer than {fewest} generated inputs: {}",
                each.join(", ")
            ),
            write,
        );
        for (name, inputs) in few {
            let saw = format!("{name} ran on {inputs} of the {fewest} generated inputs it needs");
            self.issue(&saw, write, Issue::default());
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
    pub fn of_found(&mut self, layer: Layer, command: &Command, found: &[bool]) {
        if found.is_empty() {
            self.alone(
                &format!("`{}` finds no test in this change", command.text),
                "add a test that the command finds",
            );
        } else if layer == Layer::Model && !found.contains(&true) {
            self.none_breaks();
        }
    }

    pub fn of_main(&mut self, left: &[&String]) {
        let left: Vec<&str> = left.iter().map(|name| name.as_str()).collect();
        if !left.is_empty() {
            let write = "have the change's commands run them too, a property or fuzz test in its \
                         own layer and one that main runs in the gate in a layer of the gate";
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

    pub fn end(mut self, layer: Layer, log: &str) -> (Fix, Vec<Issue>) {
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
                Layer::LibraryContract => "whoever uses a library from a registry gets the next \
                                           version by its number, so a break has to show there"
                    .into(),
                _ => format!(
                    "a layer passes when a test of it ran, every one passed{}, and none that \
                     main's command runs is left out",
                    match layer {
                        Layer::Property =>
                            format!(" on {} generated inputs or more", fewest_inputs(layer)),
                        Layer::Fuzz => " on generated inputs".into(),
                        _ => String::new(),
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
    // The last line that pytest writes of a frame, such as `tests/test_one.py:5: AssertionError`.
    let in_pytest = said.lines().rev().find_map(|line| {
        let (place, _) = line.split_once(": ")?;
        let (file, line) = place.rsplit_once(':')?;
        let is_own = tree.tracked.iter().any(|name| name == file);
        is_own.then_some((file, line.parse().ok()?, None))
    });
    let place = panicked.or(in_bats).or(in_pytest);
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
