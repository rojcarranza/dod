//! The rows of the change's table beside those of main's. A layer has one for each command it names.

use dod_core::{Layer, Runs};

use crate::layer_table::{Command, Row};
use crate::runners::Selection;

pub struct Rows {
    /// The change's own, or none where there is no table to judge by.
    pub own: Vec<Row>,
    /// `None` when main is not known. A main with no table names none.
    pub mains: Option<Vec<Row>>,
}

impl Rows {
    pub fn of(&self, layer: Layer) -> impl Iterator<Item = &Row> {
        self.own.iter().filter(move |row| row.layer == layer)
    }

    /// The layer's commands that dod can start.
    pub fn commands(&self, layer: Layer) -> impl Iterator<Item = &Command> {
        self.of(layer).flat_map(|row| &row.command)
    }

    /// The row's command, where its layer has more than one and the report has to say which it means.
    pub fn told_apart(&self, row: &Row) -> Option<String> {
        let command = row.command.as_ref().ok()?;
        (self.of(row.layer).count() > 1).then(|| command.text.clone())
    }

    /// Whether this is the layer's first command, whose check says what is known of the layer as a
    /// whole.
    pub fn is_first(&self, layer: Layer, command: &Command) -> bool {
        self.commands(layer).next() == Some(command)
    }

    pub fn of_main(&self, layer: Layer) -> impl Iterator<Item = &Row> {
        let rows = self.mains.iter().flatten();
        rows.filter(move |row| row.layer == layer)
    }

    /// Main's commands for the layer that dod can start.
    pub fn mains_commands(&self, layer: Layer) -> impl Iterator<Item = &Command> {
        self.of_main(layer).flat_map(|row| &row.command)
    }

    /// Where main runs the layer. `None` where one of its rows does not say.
    pub fn mains_runs(&self, layer: Layer) -> Option<&Runs> {
        let is_known = self.of_main(layer).all(|row| row.command.is_ok());
        let first = self.mains_commands(layer).next()?;
        is_known.then_some(&first.runs)
    }

    /// What main's commands for the layer choose, but for those that the change has kept there.
    pub fn gone(&self, layer: Layer) -> Vec<&Selection> {
        let mains = self.mains_commands(layer);
        let mains = mains.filter_map(|command| command.selection.as_ref());
        let is_kept = |main: &&Selection| {
            let mut own = self.commands(layer);
            own.any(|own| own.selection.as_ref() == Some(*main))
        };
        mains.filter(|main| !is_kept(main)).collect()
    }
}
