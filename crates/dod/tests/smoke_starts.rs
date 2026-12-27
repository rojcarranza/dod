//! The program that ships starts and answers where there is no project yet (SET-7). Setting one up
//! begins there: `docs/usage.md` has a reader add what `dod block` prints.

use std::process::Command;

#[test]
fn dod_starts_and_prints_the_block_outside_any_project() {
    let out = Command::new(env!("CARGO_BIN_EXE_dod"))
        .current_dir("/")
        .arg("block")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(
        out.stdout.starts_with(b"<!-- dod:standard start -->\n"),
        "{out:?}"
    );
}
