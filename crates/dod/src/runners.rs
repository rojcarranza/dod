//! The programs that run a project's tests: which tests a command chooses, whether the program is
//! the pinned one, and what each of its tests gave.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use dod_core::{File, Language, Layer, PROPERTY_INPUTS, Pin, Runner, Test};

use crate::adapters::Adapters;
use crate::bats::{self, Bats};
use crate::contract::{self, Contract};
use crate::generators;
use crate::github::without_token;
use crate::needs::Library;
use crate::nextest::{self, Nextest};
use crate::pins::{self, State};
use crate::prop;
use crate::pytest::{self, Pytest};
use crate::report::Listed;
use crate::shell::LOCALE;
use crate::sides::Tree;
use crate::tested::Notes;
use crate::tests_run::RULE;
use crate::tlc::{self, Tlc};
use crate::toolchain::{Toolchain, without};

/// The inputs that dod has each property and fuzz test try, and where they start.
pub const CASES: usize = PROPERTY_INPUTS;
pub const SEED: u64 = 1;

/// Which tests a layer's command chooses.
#[derive(Clone, PartialEq, Eq)]
pub enum Selection {
    Nextest(nextest::Selection),
    Bats(bats::Selection),
    Prop(prop::Selection),
    Pytest(pytest::Selection),
    Tlc(tlc::Selection),
    /// Every library that a registry may take.
    Libraries,
}

impl Selection {
    /// `None` for dod's own first stage, which starts no runner.
    pub fn parse(runner: Runner, words: &[String]) -> Result<Option<Self>, String> {
        Ok(Some(match runner {
            Runner::Nextest => Self::Nextest(nextest::Selection::parse(&words[3..])?),
            Runner::Bats => Self::Bats(bats::Selection::parse(&words[1..])?),
            Runner::Prop => Self::Prop(prop::Selection::parse(&words[2..])?),
            Runner::Pytest => Self::Pytest(pytest::Selection::parse(&words[1..])?),
            Runner::Tlc => Self::Tlc(tlc::Selection::parse(&words[1..])?),
            Runner::SemverChecks => Self::Libraries,
            Runner::Static => return Ok(None),
        }))
    }

    /// The language of the tests that its runner finds. A model is written in none that dod judges.
    pub fn language(&self) -> Option<Language> {
        match self {
            Self::Nextest(_) | Self::Libraries => Some(Language::Rust),
            Self::Bats(_) | Self::Prop(_) => Some(Language::Shell),
            Self::Pytest(_) => Some(Language::Python),
            Self::Tlc(_) => None,
        }
    }

    /// The language that something has to be tracked in for its runner to start.
    pub fn needs_files_of(&self) -> Option<Language> {
        match self {
            Self::Nextest(_) => Some(Language::Rust),
            Self::Pytest(_) => Some(Language::Python),
            _ => None,
        }
    }

    /// The files and folders that it names, where its runner finds tests by them.
    pub fn paths(&self) -> &[String] {
        match self {
            Self::Bats(chosen) => chosen.paths(),
            Self::Pytest(chosen) => chosen.paths(),
            _ => &[],
        }
    }

    /// The test that a name of one of its tests is a case of. pytest writes `test_adds[1-2]`, and an
    /// issue may name `test_adds`.
    pub fn whole<'n>(&self, test: &'n str) -> Option<&'n str> {
        let (whole, _) = test.strip_suffix(']')?.split_once('[')?;
        matches!(self, Self::Pytest(_)).then_some(whole)
    }

    /// The profile of cargo that it builds its tests with, where it names one.
    pub fn profile(&self) -> Option<&str> {
        match self {
            Self::Nextest(chosen) => chosen.profile(),
            _ => None,
        }
    }

    pub fn tool(&self) -> &'static str {
        match self {
            Self::Nextest(_) => "cargo-nextest",
            Self::Bats(_) => "bats",
            Self::Prop(_) => "dod",
            Self::Pytest(_) => "pytest",
            Self::Tlc(_) => "TLC",
            Self::Libraries => contract::TOOL,
        }
    }
}

/// Why a run gave no verdict on the tests, and what mends it, where that is known.
pub type Undone = Option<(String, String)>;

/// A run that left a report which agrees with how it ended.
pub struct Ran {
    /// Each test by the name of its file or target, and its own.
    pub tests: Vec<(String, Test)>,
    /// What each failed test said, by the same name.
    pub said: BTreeMap<String, String>,
    /// Each script that may not be started, with the file that lacks the executable mark.
    pub unmarked: BTreeMap<String, String>,
    /// What the run shows that refuses nothing.
    pub noted: Vec<Listed>,
    pub milliseconds: u64,
}

impl Ran {
    pub fn none() -> Self {
        Self {
            tests: Vec::new(),
            said: BTreeMap::new(),
            unmarked: BTreeMap::new(),
            noted: Vec::new(),
            milliseconds: 0,
        }
    }

    /// A report that says another thing than the exit code is no proof of either. `failed` is the
    /// runner's code for a test that failed.
    pub fn agrees(&self, code: i32, failed: i32) -> bool {
        let all_passed = self.tests.iter().all(|(_, test)| test.passed);
        code == 0 && all_passed || code == failed && !all_passed
    }
}

/// Every runner that dod starts, on a copy of the change.
pub struct Runners<'a> {
    pub project: &'a Path,
    pub tracked: &'a [File],
    pub tree: &'a Tree,
    /// `None` when main is not known.
    pub main: Option<&'a Tree>,
    pub libraries: Vec<Library>,
    /// The code in each language, with its tools.
    pub code: &'a Adapters<'a>,
    pub notes: Notes<'a>,
    /// The model checker, found once: what runs has to be the file whose checksum was compared.
    pub tlc: OnceCell<Tlc<'a>>,
}

impl<'a> Runners<'a> {
    fn tlc(&self) -> &Tlc<'a> {
        self.tlc.get_or_init(|| Tlc::new(self.project, self.tree))
    }

    fn toolchain(&self) -> Result<&'a Toolchain, String> {
        let rust = self.code.rust.as_ref();
        Ok(&rust.ok_or("no Rust file is tracked")?.tools)
    }

    fn nextest(&self) -> Result<Nextest<'a>, String> {
        Ok(Nextest::new(
            self.project,
            self.toolchain()?,
            self.tree,
            self.notes,
        ))
    }

    fn contract(&self) -> Result<Contract<'a>, String> {
        Ok(Contract::new(
            self.project,
            self.toolchain()?,
            self.tree,
            self.main,
        ))
    }

    fn bats(&self) -> Bats<'a> {
        Bats::new(self.project, self.tree, self.notes)
    }

    fn pytest(&self) -> Result<Pytest<'a>, String> {
        let python = self.code.python.as_ref();
        Ok(Pytest::new(
            self.project,
            &python.ok_or("no Python file is tracked")?.tools,
            self.tree,
            self.notes,
        ))
    }

    /// How the runner stands against the pins that have to hold before it runs a layer.
    pub fn state(&self, selection: &Selection, layer: Layer) -> State {
        let judge = |pinned: &pins::Pinned, found| {
            pinned.judge(&self.tree.root, self.tracked, found, RULE, selection.tool())
        };
        match selection {
            Selection::Nextest(chosen) => {
                let found = self.nextest().and_then(|nextest| nextest.version());
                let state = judge(&pins::NEXTEST, found);
                if state.fix.is_some() {
                    return state;
                }
                match generators::pinned(self.tree, chosen, layer) {
                    Ok(()) => state,
                    Err((pin, fix)) => State {
                        pin,
                        fix: Some(fix),
                        ..state
                    },
                }
            }
            Selection::Bats(_) => judge(&pins::BATS, self.bats().version()),
            Selection::Pytest(_) => match self.pytest() {
                Ok(pytest) => pytest.state(self.tracked),
                Err(why) => judge(&pins::PYTEST, Err(why)),
            },
            Selection::Tlc(_) => self.tlc().state(self.tracked, RULE),
            Selection::Libraries => {
                let found = self.contract().and_then(|contract| contract.version());
                judge(&pins::SEMVER_CHECKS, found)
            }
            // The runner is the dod that judges.
            Selection::Prop(_) => State {
                pin: Pin::Matches,
                version: Some(env!("CARGO_PKG_VERSION").into()),
                fix: None,
                issues: Vec::new(),
                log: String::new(),
            },
        }
    }

    /// The tests that a command would run on the change.
    pub fn list(&self, selection: &Selection) -> Result<Vec<String>, String> {
        match selection {
            // main's command may still name the runner of a language that the change took out.
            Selection::Nextest(_) if self.code.rust.is_none() => Ok(Vec::new()),
            Selection::Nextest(chosen) => self.nextest()?.list(chosen),
            Selection::Bats(chosen) => self.bats().list(chosen),
            Selection::Prop(chosen) => Ok(prop::list(&self.tree.root, chosen)),
            Selection::Pytest(_) if self.code.python.is_none() => Ok(Vec::new()),
            Selection::Pytest(chosen) => self.pytest()?.list(chosen),
            Selection::Tlc(chosen) => Ok(tlc::list(&self.tree.root, chosen)),
            Selection::Libraries => Ok(self.libraries.iter().map(contract::name).collect()),
        }
    }

    /// Each test that a command would run on the change, by whether it has to break a promise.
    pub fn found(&self, selection: &Selection) -> Result<Vec<bool>, String> {
        match selection {
            Selection::Tlc(chosen) => tlc::must_break(&self.tree.root, chosen),
            _ => Ok(vec![false; self.list(selection)?.len()]),
        }
    }

    /// Runs every test that the command chooses, once each, and stops at none. `Err` comes with the
    /// log of a run that did not do its work.
    pub fn run(&self, selection: &Selection, layer: Layer) -> (Result<Ran, Undone>, String) {
        match selection {
            Selection::Nextest(chosen) => match self.nextest() {
                Ok(nextest) => nextest.run(chosen, layer),
                Err(why) => (Err(None), why),
            },
            Selection::Bats(chosen) => self.bats().run(chosen, layer),
            Selection::Prop(chosen) => {
                let (ran, log) = prop::run(&self.tree.root, self.project, chosen, self.notes);
                (Ok(ran), log)
            }
            Selection::Pytest(chosen) => match self.pytest() {
                Ok(pytest) => pytest.run(chosen, layer),
                Err(why) => (Err(None), why),
            },
            Selection::Tlc(chosen) => {
                let (ran, log) = self.tlc().run(chosen);
                (Ok(ran), log)
            }
            Selection::Libraries => match self.contract() {
                Ok(contract) => contract.run(&self.libraries),
                Err(why) => (Err(None), why),
            },
        }
    }

    /// The tests of the unit layer that fail once no program is on their search path, all of which
    /// passed before, or the log that says why nobody knows them.
    pub fn starting(&self, selection: &Selection, limit: Duration) -> Result<Vec<String>, String> {
        let (ran, log) = match selection {
            Selection::Nextest(chosen) => self.nextest()?.alone(chosen, Layer::Unit, limit),
            Selection::Bats(chosen) => self.bats().alone(chosen, limit),
            Selection::Pytest(chosen) => self.pytest()?.alone(chosen, limit),
            // None is for the unit layer, and each finds what it runs in the project.
            Selection::Prop(_) | Selection::Tlc(_) | Selection::Libraries => return Ok(Vec::new()),
        };
        let tests = ran.map_err(|_| log)?.tests.into_iter();
        let failed = tests.filter(|(_, test)| !test.passed);
        Ok(failed.map(|(name, _)| name).collect())
    }
}

/// A program that runs Shell tests, with no setting of this shell: one commit has to get one
/// verdict. bash reads the file that `BASH_ENV` names before it reads any script, and takes the
/// functions that a `BASH_FUNC_` variable holds in place of programs.
pub fn shell(program: &Path, at: &Path) -> Command {
    const SET: [&str; 5] = [
        "BASH_ENV",
        "BASHOPTS",
        "ENV",
        "POSIXLY_CORRECT",
        "SHELLOPTS",
    ];
    let mut command = Command::new(program);
    without(&mut command, |name| {
        SET.contains(&name) || name.starts_with("BASH_FUNC_")
    });
    without_token(&mut command)
        .current_dir(at)
        .env("LC_ALL", LOCALE)
        .stdin(Stdio::null());
    command
}
