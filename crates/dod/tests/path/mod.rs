//! Search paths that hold fewer programs than this computer's.

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use crate::common::{Sample, stand_in};

/// A folder that holds Git alone, in the root of the sample. To a question for the main of a project on
/// GitHub it gives no answer, unless a test puts one there.
pub fn only_git() -> Sample {
    let folder = Sample::new(&[]);
    stand_in(&folder.root, "git");
    std::fs::create_dir(folder.root.join("real")).unwrap();
    symlink(on_path("git"), folder.root.join("real/git")).unwrap();
    folder
}

/// The program that this computer starts for a name, and not the one that fails a test.
pub fn on_path(program: &str) -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    std::env::split_paths(&path)
        .filter(|folder| !folder.ends_with("tests/no_github"))
        .map(|folder| folder.join(program))
        .find(|path| path.is_file())
        .unwrap()
}
