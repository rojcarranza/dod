//! Has GitHub answer a sample as the sample names it.

use crate::common::{Sample, github};

/// Has GitHub answer this to a path of its API, which may leave `repos/` out.
pub fn answer(sample: &Sample, path: &str, status: u16, body: &str) {
    let file = github(&sample.root).join(path.replace('/', "_"));
    std::fs::write(file, format!("{status}\n{body}")).unwrap();
}
