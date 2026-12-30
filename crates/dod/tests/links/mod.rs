//! Links in a sample.

use std::os::unix::fs::symlink;

use crate::common::Sample;

/// Adds links to the change, each from its own name to the place it leads to.
pub fn link(sample: &Sample, links: &[(&str, &str)]) {
    for (from, to) in links {
        let from = sample.root.join(from);
        std::fs::create_dir_all(from.parent().unwrap()).unwrap();
        symlink(to, from).unwrap();
    }
    sample.commit(&[]);
}
