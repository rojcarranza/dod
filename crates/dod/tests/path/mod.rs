//! Search paths that hold fewer programs than this computer's.

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use crate::common::Sample;

/// A folder that holds Git alone, in the root of the sample.
pub fn only_git() -> Sample {
    let folder = Sample::new(&[]);
    symlink(on_path("git"), folder.root.join("git")).unwrap();
    folder
}

/// The program that this computer starts for a name, and not the curl that fails a test.
pub fn on_path(program: &str) -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    std::env::split_paths(&path)
        .filter(|folder| !folder.ends_with("tests/no_github"))
        .map(|folder| folder.join(program))
        .find(|path| path.is_file())
        .unwrap()
}
