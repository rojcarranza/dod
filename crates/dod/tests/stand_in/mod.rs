//! Starts the stand-ins for curl and git from a folder of answers.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Puts the stand-in for curl or git in a folder of answers. It is started by its own path, since the
/// folder is gone when dod looks up which lines of its tests ran. Bash is named too, since a test may
/// leave none on the search path. The folder is named as the search path names it, which may be a link,
/// so that the stand-in for git finds the git after itself there.
pub fn stand_in(folder: &Path, program: &str) {
    let path = std::env::var_os("PATH").unwrap();
    let mut bash = std::env::split_paths(&path).map(|folder| folder.join("bash"));
    let text = format!(
        "#!/bin/sh\nANSWERS=${{0%/*}} exec '{}' '{}/tests/github/{program}' \"$@\"\n",
        bash.find(|bash| bash.is_file()).unwrap().display(),
        env!("CARGO_MANIFEST_DIR")
    );
    let file = folder.join(program);
    std::fs::write(&file, text).unwrap();
    std::fs::set_permissions(file, Permissions::from_mode(0o755)).unwrap();
}
