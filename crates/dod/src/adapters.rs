//! Each language whose code dod judges, with what gathers its code and the checks of it. A language
//! joins dod here, and `dod_core::Language` says which files are its own.

use std::collections::BTreeSet;
use std::path::Path;

use dod_core::{File, Language};

use crate::check::Code;
use crate::python::Python;
use crate::report::{Check, Fix};
use crate::shell::Shell;
use crate::sides::Sides;
use crate::toolchain::Toolchain;
use crate::{
    clippy, format, function_lines, languages, lint, mypy, python_format, python_functions, ruff,
    rustfmt, shellcheck, shfmt, types,
};

/// The code in each language, or `None` for one that no tracked file is in.
#[derive(Default)]
pub struct Adapters<'a> {
    /// Every tracked file.
    pub tracked: &'a [File],
    pub rust: Option<Code<'a, Toolchain>>,
    pub shell: Option<Code<'a, Shell>>,
    pub python: Option<Code<'a, Python>>,
}

impl<'a> Adapters<'a> {
    /// `reader` has read the scripts, to tell which files they have a shell run.
    pub fn gather(
        root: &Path,
        files: &'a [File],
        sides: &'a Sides,
        reader: Option<Shell>,
    ) -> Result<Self, String> {
        let mut shell = match reader {
            Some(reader) => Code::gather(Language::Shell, files, sides, |own| {
                reader.beside_main(sides, own)
            })?,
            None => None,
        };
        if let Some(shell) = &mut shell {
            let relaid = shfmt::relaid(shell)?;
            shell.lay_back(relaid)?;
        }
        let mut rust = Code::gather(Language::Rust, files, sides, |_| Ok(Toolchain::of(root)))?;
        if let Some(rust) = &mut rust {
            rust.relaid = rustfmt::relaid(rust);
        }
        let mut python = Code::gather(Language::Python, files, sides, |own| {
            Python::gather(root, sides, own)
        })?;
        if let Some(python) = &mut python {
            let relaid = python_format::relaid(python)?;
            python.lay_back(relaid)?;
        }
        Ok(Self {
            tracked: files,
            rust,
            shell,
            python,
        })
    }

    /// The files that hold only main's code, laid out anew.
    pub fn relaid(&self) -> BTreeSet<String> {
        let rust = self.rust.as_ref().map(|rust| &rust.relaid);
        let shell = self.shell.as_ref().map(|shell| &shell.relaid);
        let python = self.python.as_ref().map(|python| &python.relaid);
        [rust, shell, python]
            .into_iter()
            .flatten()
            .flatten()
            .cloned()
            .collect()
    }

    /// The checks of the code itself, those of one rule beside each other.
    pub fn check(&self, files: &[File], stop: Option<&Fix>) -> Vec<Check> {
        let all = languages::JUDGED.into_iter();
        let mut checks: Vec<Check> = all
            .flat_map(|language| self.of(language, files, stop))
            .collect();
        let order = [format::RULE, lint::RULE, types::NAME];
        checks.sort_by_key(|check| order.iter().position(|rule| *rule == check.rule));
        checks
    }

    fn of(&self, language: Language, files: &[File], stop: Option<&Fix>) -> Vec<Check> {
        match language {
            Language::Rust => {
                let code = self.rust.as_ref();
                let rules = [rustfmt::RULE, clippy::RULE, types::RULE];
                rules.map(|rule| rule.check(files, code, stop)).into()
            }
            Language::Shell => {
                let code = self.shell.as_ref();
                let rules = [shfmt::RULE, shellcheck::RULE, function_lines::RULE];
                rules.map(|rule| rule.check(files, code, stop)).into()
            }
            Language::Python => {
                let code = self.python.as_ref();
                let mut checks = vec![python_format::check(files, code, stop)];
                let rules = [ruff::LINT, python_functions::RULE, mypy::RULE];
                checks.extend(rules.map(|rule| rule.check(files, code, stop)));
                checks
            }
        }
    }
}

/// How many checks of the code itself a run on these files may start.
pub fn at_most(files: &[File]) -> usize {
    let held = languages::JUDGED.into_iter();
    let held = held.filter(|language| files.iter().any(|file| language.holds(file)));
    // With no code gathered each of them is made and none starts a tool.
    let none = Adapters::default();
    held.map(|language| none.of(language, &[], None).len())
        .sum()
}
