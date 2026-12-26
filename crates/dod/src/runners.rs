//! The programs that run a project's tests: which tests a command chooses, whether the program is
//! the pinned one, and what each of its tests gave.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

use dod_core::{File, Language, Layer, Pin, Runner, Test};

use crate::bash_trace::BashTrace;
use crate::bats::{self, Bats};
use crate::github::without_token;
use crate::llvm_cov::LlvmCov;
use crate::nextest::{self, Nextest};
use crate::pins::{self, State};
use crate::prop;
use crate::proptest;
use crate::shell::LOCALE;
use crate::sides::Tree;
use crate::tests_run::RULE;
use crate::toolchain::Toolchain;

/// The inputs of each property test, which is proptest's own default, and where they start.
pub const CASES: usize = 256;
pub const SEED: u64 = 1;

/// Which tests a layer's command chooses.
#[derive(Clone, PartialEq, Eq)]
pub enum Selection {
    Nextest(nextest::Selection),
    Bats(bats::Selection),
    Prop(prop::Selection),
}

impl Selection {
    /// `None` for a runner that this version of dod does not start.
    pub fn parse(runner: Runner, words: &[String]) -> Result<Option<Self>, String> {
        Ok(Some(match runner {
            Runner::Nextest => Self::Nextest(nextest::Selection::parse(&words[3..])?),
            Runner::Bats => Self::Bats(bats::Selection::parse(&words[1..])?),
            Runner::Prop => Self::Prop(prop::Selection::parse(&words[2..])?),
            Runner::Static | Runner::Tlc => return Ok(None),
        }))
    }

    /// The language of the tests that its runner finds.
    pub fn language(&self) -> Language {
        match self {
            Self::Nextest(_) => Language::Rust,
            Self::Bats(_) | Self::Prop(_) => Language::Shell,
        }
    }

    pub fn tool(&self) -> &'static str {
        match self {
            Self::Nextest(_) => "cargo-nextest",
            Self::Bats(_) => "bats",
            Self::Prop(_) => "dod",
        }
    }
}

/// A run that left a report which agrees with how it ended.
pub struct Ran {
    /// Each test by the name of its file or target, and its own.
    pub tests: Vec<(String, Test)>,
    /// What each failed test said, by the same name.
    pub said: BTreeMap<String, String>,
    pub milliseconds: u64,
}

impl Ran {
    pub fn none() -> Self {
        Self {
            tests: Vec::new(),
            said: BTreeMap::new(),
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
    /// `None` when no Rust file is tracked.
    pub toolchain: Option<&'a Toolchain>,
    pub notes: Notes<'a>,
}

/// What notes the lines that the tests run, in each language whose coverage is judged.
#[derive(Clone, Copy, Default)]
pub struct Notes<'a> {
    pub rust: Option<&'a LlvmCov<'a>>,
    pub shell: Option<&'a BashTrace>,
}

impl Notes<'_> {
    /// Has every Bash that a program starts note what it runs.
    pub fn of_bash(self, command: &mut Command) {
        if let Some(trace) = self.shell {
            trace.follow(command);
        }
    }
}

impl<'a> Runners<'a> {
    fn nextest(&self) -> Result<Nextest<'a>, String> {
        let toolchain = self.toolchain.ok_or("no Rust file is tracked")?;
        Ok(Nextest::new(self.project, toolchain, self.tree, self.notes))
    }

    fn bats(&self) -> Bats<'a> {
        Bats::new(self.project, self.tree, self.notes)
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
                if state.fix.is_some() || layer != Layer::Property {
                    return state;
                }
                match proptest::pinned(self.tree, chosen) {
                    Ok(()) => state,
                    Err((pin, fix)) => State {
                        pin,
                        fix: Some(fix),
                        ..state
                    },
                }
            }
            Selection::Bats(_) => judge(&pins::BATS, self.bats().version()),
            // The runner is the dod that judges.
            Selection::Prop(_) => State {
                pin: Pin::Matches,
                version: Some(env!("CARGO_PKG_VERSION").into()),
                fix: None,
                issue: None,
                log: String::new(),
            },
        }
    }

    /// The tests that a command would run on the change.
    pub fn list(&self, selection: &Selection) -> Result<Vec<String>, String> {
        match selection {
            // main's command may still name the runner of a language that the change took out.
            Selection::Nextest(_) if self.toolchain.is_none() => Ok(Vec::new()),
            Selection::Nextest(chosen) => self.nextest()?.list(chosen),
            Selection::Bats(chosen) => self.bats().list(chosen),
            Selection::Prop(chosen) => Ok(prop::list(&self.tree.root, chosen)),
        }
    }

    /// Runs every test that the command chooses, once each, and stops at none. `Err` comes with the
    /// log of a run that did not do its work.
    pub fn run(&self, selection: &Selection, layer: Layer) -> (Result<Ran, ()>, String) {
        match selection {
            Selection::Nextest(chosen) => match self.nextest() {
                Ok(nextest) => nextest.run(chosen, layer),
                Err(why) => (Err(()), why),
            },
            Selection::Bats(chosen) => self.bats().run(chosen, layer),
            Selection::Prop(chosen) => {
                let (ran, log) = prop::run(&self.tree.root, chosen, self.notes);
                (Ok(ran), log)
            }
        }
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
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if SET.contains(&&*text) || text.starts_with("BASH_FUNC_") {
            command.env_remove(&name);
        }
    }
    without_token(&mut command)
        .current_dir(at)
        .env("LC_ALL", LOCALE)
        .stdin(Stdio::null());
    command
}
