//! Piece 47 of the build plan: `scripts/find-at-once.sh`, which the gate runs dod through on macOS.

use std::process::Command;

// When the script loses its use the gate still passes, and is only slow.
#[test]
fn the_programs_started_most_stand_in_the_first_folder_searched() {
    let path = std::env::var("PATH").unwrap();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/find-at-once.sh");
    let shown = "command -v bash cc git && printf '%s\\n' \"$PATH\" \"$1\"";
    let out = Command::new(script)
        .args(["bash", "-c", shown, "name", "one argument"])
        .env("PATH", &path)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let printed = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<_> = printed.lines().collect();
    let [bash, cc, git, searched, argument] = lines[..] else {
        panic!("{printed}");
    };
    let (first, rest) = searched.split_once(':').unwrap();
    for (found, name) in [(bash, "bash"), (cc, "cc"), (git, "git")] {
        assert_eq!(found, format!("{first}/{name}"));
    }
    assert_eq!((rest, argument), (&*path, "one argument"));
}
