//! Which lines of a file hold code, as dod's own reading of its syntax says.

use std::collections::{BTreeMap, BTreeSet};

use dod_core::Command;

/// A first and a last line.
pub type Range = (usize, usize);

#[derive(Default)]
pub struct Lines {
    /// For each line of code, the smallest statement around it.
    pub statements: BTreeMap<usize, Range>,
    /// The lines that are judged: in Rust each that holds more than a comment, in Shell those of
    /// `statements`.
    pub written: BTreeSet<usize>,
    /// Each command of Shell that stands on more than one line.
    pub commands: Vec<Range>,
    /// The functions with a test's attribute, by the names of their modules and their own.
    pub tests: Vec<(Vec<String>, Range)>,
    /// What each part spans whose own lines no tool names: a `macro_rules!`, whose lines are code
    /// only where a call puts them, and a command substitution of Shell.
    pub unnamed: Vec<Range>,
}

impl Lines {
    /// Notes a statement around a line, unless a smaller one is known.
    pub fn around(&mut self, line: usize, statement: Range) {
        let known = self.statements.entry(line).or_insert(statement);
        if statement.1 - statement.0 < known.1 - known.0 {
            *known = statement;
        }
    }

    /// The commands of Shell that stand on more than one line, as the core judges them.
    pub fn commands(&self) -> impl Iterator<Item = Command> {
        let is_shared = |line: usize, span: Range| {
            let statement = self.statements.get(&line);
            statement.is_some_and(|statement| *statement != span)
        };
        self.commands.iter().map(move |span| Command {
            span: *span,
            shares_first: is_shared(span.0, *span),
            shares_last: is_shared(span.1, *span),
        })
    }
}
