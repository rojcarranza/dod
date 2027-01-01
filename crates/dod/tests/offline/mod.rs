//! Takes the network away from a sample.

use crate::common::{Sample, github};

/// Why dod reads no main once the sample is offline.
pub const NO_MAIN: &str =
    "Git could not read https://github.com/sample/sample.git with no question";

pub fn go_offline(sample: &Sample) {
    std::fs::write(github(&sample.root).join("offline"), "").unwrap();
}
