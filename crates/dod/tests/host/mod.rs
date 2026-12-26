//! Has GitHub answer a sample as the sample names it.

use crate::common::{Sample, github};

/// Why dod got no answer once the sample is offline.
pub const OFFLINE: &str = "GitHub gave no answer: its name cannot be looked up (curl 6)";

/// Has GitHub answer this to a path under `repos/`.
pub fn answer(sample: &Sample, path: &str, status: u16, body: &str) {
    let file = github(&sample.root).join(path.replace('/', "_"));
    std::fs::write(file, format!("{status}\n{body}")).unwrap();
}

pub fn go_offline(sample: &Sample) {
    std::fs::write(github(&sample.root).join("offline"), "").unwrap();
}
