//! A search path with no program on it, for a second run of the unit tests. A test that passes with
//! this computer's own and fails without starts a program.

use std::ffi::OsString;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use crate::toolchain::find;

/// How long that run may take, where the first took `milliseconds`. A test that waits for a program
/// which never comes would hold the gate for ever.
pub fn limit(milliseconds: u64) -> Duration {
    Duration::from_secs(10) + twice(milliseconds)
}

/// The time for work that took `milliseconds` a moment ago, on a computer that may be busier now.
pub fn twice(milliseconds: u64) -> Duration {
    2 * Duration::from_millis(milliseconds)
}

/// Starts a test of Rust with an empty folder for a search path. cargo-nextest needs the real one
/// for itself, and only this stands between it and each test. macOS takes the library path out of
/// what a system shell is given, so nextest hands it over under another name.
const RUNNER: &str = "\
#!/bin/sh
DYLD_FALLBACK_LIBRARY_PATH=$NEXTEST_DYLD_FALLBACK_LIBRARY_PATH
PATH=@empty@
export DYLD_FALLBACK_LIBRARY_PATH PATH
exec \"$@\"
";

/// What bats itself starts, and what a script of any size does. They would fail each test if they
/// were gone.
const COMMON: &[&str] = &[
    "awk",
    "basename",
    "bash",
    "cat",
    "chmod",
    "cmp",
    "comm",
    "cp",
    "cut",
    "date",
    "diff",
    "dirname",
    "env",
    "expr",
    "find",
    "flock",
    "greadlink",
    "grep",
    "head",
    "hostname",
    "ln",
    "ls",
    "mkdir",
    "mkfifo",
    "mktemp",
    "mv",
    "nl",
    "nproc",
    "od",
    "parallel",
    "paste",
    "ps",
    "readlink",
    "realpath",
    "rm",
    "rmdir",
    "rush",
    "sed",
    "seq",
    "sh",
    "shlock",
    "sleep",
    "sort",
    "stat",
    "sysctl",
    "tail",
    "tee",
    "touch",
    "tput",
    "tr",
    "uname",
    "uniq",
    "wc",
    "xargs",
];

/// Writes the program that starts each test of Rust, in a folder of its own.
pub fn runner(folder: &Path) -> Result<PathBuf, String> {
    let (empty, runner) = (folder.join("empty"), folder.join("runner"));
    let quoted = format!("'{}'", empty.to_string_lossy().replace('\'', r"'\''"));
    std::fs::create_dir_all(&empty)
        .and_then(|()| std::fs::write(&runner, RUNNER.replace("@empty@", &quoted)))
        .and_then(|()| std::fs::set_permissions(&runner, PermissionsExt::from_mode(0o700)))
        .map_err(|why| format!("no temporary folder: {why}"))?;
    Ok(runner)
}

/// Empties the folder of such a run and gives a search path in it that holds the common programs of
/// this computer, and no other. Each command of the unit layer has a run, and all share the folder.
pub fn common(project: &Path, folder: &Path) -> Result<OsString, String> {
    let failed = |why: std::io::Error| format!("no temporary folder: {why}");
    let path = folder.join("path");
    std::fs::remove_dir_all(folder).ok();
    std::fs::create_dir_all(&path).map_err(failed)?;
    for name in COMMON {
        if let Ok(program) = find(project, name) {
            symlink(program, path.join(name)).map_err(failed)?;
        }
    }
    Ok(path.into())
}

/// Runs a program with all it starts, and ends them at the limit. Neither runner's own limit serves:
/// a project's `slow-timeout` wins over the one that dod gives cargo-nextest, and in bats 1.14.0
/// each test that fails holds the run until the limit.
pub fn within(limit: Duration, command: &mut Command) -> Result<Output, String> {
    command
        .process_group(0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match ended(limit, command) {
        Ok(Some(out)) => Ok(out),
        Ok(None) => Err("it did not end, so dod stopped it".into()),
        Err(why) => Err(format!("it did not start: {why}")),
    }
}

/// Runs a program that leads a process group of its own, or gives `None` where the limit ended it.
pub fn ended(limit: Duration, command: &mut Command) -> std::io::Result<Option<Output>> {
    // It reads a pipe that closes with dod too, since Ctrl+C does not reach a group of its own.
    // cargo-nextest gives each test a group of its own as well, and only ends them when it is asked
    // to end and has the time.
    const END: &str = "\
        read _
        kill -s TERM -- \"-$0\"
        left=15
        while [ $left -gt 0 ] && kill -s 0 -- \"-$0\" 2>/dev/null; do
            sleep 1
            left=$((left - 1))
        done
        kill -s KILL -- \"-$0\" 2>/dev/null";
    let mut child = command.spawn()?;
    let watch = Command::new("/bin/sh")
        .args(["-c", END])
        .arg(child.id().to_string())
        .stdin(Stdio::piped())
        .process_group(0)
        .spawn();
    let mut watch = match watch {
        Ok(watch) => watch,
        Err(why) => {
            child.kill().ok();
            return Err(why);
        }
    };
    let (running, ended) = mpsc::channel::<()>();
    let clock = std::thread::spawn(move || {
        let is_late = ended.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout);
        if !is_late {
            watch.kill().ok();
        }
        // It closes the pipe first.
        watch.wait().ok();
        is_late
    });
    let out = child.wait_with_output();
    drop(running);
    match clock.join() {
        Ok(false) => out.map(Some),
        _ => Ok(None),
    }
}
