//! A layer that may wait for the merge: where the gate gets its result from.

use crate::{Layer, Test, ToolRun, can_fail};

/// The Runs column of a layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runs {
    Gate,
    /// The workflow that runs the layer on main.
    AfterMerge(String),
}

/// Main's run of that workflow, on its newest commit or the last one that was tested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Newest<'a> {
    /// The host gave no answer.
    Unknown,
    Missing,
    /// Whether the run passed, and the layer's tests in the report that it left.
    Finished {
        passed: bool,
        tests: &'a [Test],
    },
}

/// Where a layer's result comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Gate,
    Main,
    Unknown,
}

/// Whether the layer waits for the merge. Main and the change have to name one workflow: the gate
/// is the stricter place, and a change that names another workflow would choose its own judge.
pub fn waits(layer: Layer, own: &Runs, mains: Option<&Runs>) -> bool {
    matches!(layer, Layer::EndToEnd | Layer::Model) && *own != Runs::Gate && mains == Some(own)
}

/// Main's run stands for the layer only when it passed with a test that passed and none that
/// failed. After any other the gate runs the layer on the change, so that a repair can pass.
pub fn source(waits: bool, newest: Newest) -> Source {
    match newest {
        _ if !waits => Source::Gate,
        Newest::Unknown => Source::Unknown,
        Newest::Finished {
            passed: true,
            tests,
        } if !tests.is_empty() && tests.iter().all(|test| test.passed) => Source::Main,
        Newest::Missing | Newest::Finished { .. } => Source::Gate,
    }
}

/// What a change still holds of a layer that main's run stands for. `found` has every test that
/// the change's own command finds, by whether it has to break a promise. None of them ran here, but
/// main's run says nothing of a change that takes them all out, or the last one that can fail.
pub fn tests_found(layer: Layer, found: Option<&[bool]>) -> Option<ToolRun> {
    let found = found?;
    Some(
        if !found.is_empty() && can_fail(layer, found.iter().copied()) {
            ToolRun::Clean
        } else {
            ToolRun::Findings
        },
    )
}
