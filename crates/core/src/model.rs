//! The model layer: whether each config of the model checker gave the verdict it declares.

use crate::Test;

/// What a model checker says of one config.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// It looked at every state and each promise held.
    Holds,
    /// The promise of this name broke.
    Breaks(String),
}

/// One config as a test, by the verdict it declares and the one it gave after `states` states.
/// A checker that looked at no state has shown nothing, so no promise held in it.
pub fn model_test(declared: Option<&Verdict>, gave: Option<&Verdict>, states: usize) -> Test {
    Test {
        passed: match declared {
            Some(Verdict::Holds) => gave == declared && states > 0,
            Some(Verdict::Breaks(_)) => gave == declared,
            None => false,
        },
        cases: states,
        must_fail: matches!(declared, Some(Verdict::Breaks(_))),
    }
}
