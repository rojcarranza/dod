//! What the issue asks that a sample's change names.

use crate::common::{Sample, github, issue};

/// Has GitHub answer with this text for the sample's issue 1.
pub fn asks(sample: &Sample, text: &str) {
    let answer = format!("200\n{}", issue(text));
    std::fs::write(github(&sample.root).join("sample_sample_issues_1"), answer).unwrap();
}
