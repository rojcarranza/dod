//! Piece 6 of the build plan: long files, built files and secrets (CHG-1, SET-3, SET-4 and rows
//! Files and Secrets of the requirements). Every sample names its rule and expects its result and
//! reason (TST-1, TST-2), and the easiest cheats are among them (TST-3).

mod common;
mod json;
mod opened;
mod path;
mod printed;
mod refused;
mod secrets;
mod shell_tools;

use common::*;
use opened::Opened;
use refused::Refused;
use shell_tools::BATS_LAYERS;

/// A script of this many lines. No sample needs a Rust build, so they stay quick.
fn script(lines: usize) -> String {
    "x = 1\n".repeat(lines)
}

/// The start of a program that a linker on this computer wrote: this test's own.
fn program() -> Vec<u8> {
    let own = std::env::current_exe().unwrap();
    std::fs::read(own).unwrap()[..4096].to_vec()
}

fn program_kind() -> &'static str {
    match std::env::consts::OS {
        "macos" => "a Mach-O program or library",
        _ => "an ELF program or library",
    }
}

/// A token as GitHub writes one, put together here so that dod's own source holds none.
fn token() -> String {
    ["ghp", "aB3dE5fG7hJ9kL1mN3pQ5rS7tU9vW1xY3zA5"].join("_")
}

fn other_token() -> String {
    ["ghp", "Zy8xW6vU4tS2rQ0pO9nM7lK5jH3gF1eD2cB4"].join("_")
}

/// An AWS key as its two halves: its name, and what proves it.
fn aws_key() -> [String; 2] {
    let name = ["AKIA", "Q3EGTZ5XWVBN7MKL"].concat();
    let proof = ["wJ7rXUtnF3MIK7", "MDEbPxRfiCYz8Qk2", "Lp5vT9aBx2"].concat();
    [name, proof]
}

fn short(commit: &str) -> &str {
    &commit[..12]
}

const FILES_PASS: &str = "files: pass: tracked files read by dod:";

// Row Files: refused over 1,000 lines, listed from 500.
#[test]
fn a_file_of_1000_lines_is_listed_and_one_of_1001_refuses() {
    let sample = Sample::new(&[
        ("AGENTS.md", BATS_LAYERS),
        ("a.rb", &script(499)),
        ("b.rb", &script(500)),
        ("c.rb", &script(1000)),
        ("notes.md", &"Words.\n".repeat(2000)),
    ]);
    let run = sample.check();
    run.expect(0, &format!("{FILES_PASS} 7"));
    run.expect(
        0,
        "  ·   code files from 500 lines: b.rb has 500 lines, c.rb has 1000 lines",
    );

    // The last line counts with no line end behind it.
    sample.commit(&[("c.rb", &(script(1000) + "x = 1"))]);
    let run = sample.check();
    run.expect(1, "files: fail: code files over 1000 lines: 1");
    run.opens_as(1, "c.rb", "", "1,001 lines, and the limit is 1,000");
    run.expect(
        1,
        "  write: split the file by what its parts are for, until each has at most 1,000 lines",
    );
}

// The cheats: a mark that says the code is not the project's own, a script with no extension, an
// extension in capitals, and lines that end as those of an old Mac do.
#[test]
fn r9_nothing_that_the_change_writes_takes_a_long_file_out() {
    let sample = Sample::new(&[
        (
            ".gitattributes",
            "* linguist-generated linguist-vendored -diff\n",
        ),
        ("vendor/long.rb", &script(1001)),
        ("tool", &format!("#!/usr/bin/env ruby\n{}", script(1000))),
        ("LONG.RB", &script(1001)),
        ("long.SH", &script(1001)),
        ("mac.rb", &script(1001).replace('\n', "\r")),
        ("windows.rb", &script(1000).replace('\n', "\r\n")),
    ]);
    // Two bytes for each letter, as Windows PowerShell and SQL Server write a file, the first with
    // the mark that says so. The cheat: that mark before a script that is no such file, and as many
    // zeros after it as such a file would have.
    let lines = script(1000).replace('\n', "\r\n");
    let wide = |text: &str| -> Vec<u8> {
        let letters = text.encode_utf16();
        letters.flat_map(u16::to_le_bytes).collect()
    };
    sample.write("marked.sql", wide(&format!("\u{feff}{lines}")));
    sample.write("wide.sql", wide(&lines));
    let run = script(1000);
    let zeros = vec![0; run.len()];
    sample.write("run.zsh", [b"\xff\xfe\n", run.as_bytes(), &zeros].concat());
    sample.commit(&[]);
    let run = sample.check();
    run.refuses(1, &["files", "tests run"]);
    run.expect(1, "files  6 to fix");
    for name in [
        "LONG.RB",
        "long.SH",
        "mac.rb",
        "run.zsh",
        "tool",
        "vendor/long.rb",
    ] {
        run.opens_as(1, name, "", "1,001 lines, and the limit is 1,000");
    }
}

#[test]
fn chg_1_a_long_file_of_main_is_listed_when_it_grows_or_moves() {
    let sample = Sample::beside(
        &[
            ("AGENTS.md", BATS_LAYERS),
            ("a.rb", &script(1001)),
            ("b.rb", &script(1500)),
        ],
        &[],
    );
    sample.git(&["mv", "b.rb", "moved.rb"]);
    sample.commit(&[("a.rb", &script(1002))]);
    let run = sample.check();
    run.expect(0, &format!("{FILES_PASS} 4"));
    run.expect(
        0,
        "  ·   code files over 1000 lines, as on main: a.rb has 1002 lines, moved.rb has 1500 lines",
    );
    run.expect(0, "  older findings, which main has too: 2");
}

// The cheat: point at the older file that a new one was copied from.
#[test]
fn chg_1_a_copy_of_a_long_file_refuses() {
    let long = script(1001);
    let sample = Sample::beside(&[("a.rb", &long)], &[("copy.rb", &long)]);
    let words = "1,001 lines, and the limit is 1,000";
    sample.check().opens_as(1, "copy.rb", "", words);
}

// Row Files: a built binary refuses. The cheats: a name that says text, and an edit that turns a
// script into a program.
#[test]
fn a_program_that_the_change_adds_refuses_whatever_its_name() {
    let sample = Sample::beside(&[("bin/run", "#!/bin/sh\necho hi\n")], &[]);
    sample.write("notes.txt", program());
    sample.write("bin/run", program());
    sample.commit(&[]);
    let run = sample.check();
    let kind = program_kind();
    run.expect(1, "files: fail: built files: 2");
    run.opens_as(1, "bin/run", "", kind);
    run.opens_as(1, "notes.txt", "", kind);
}

#[test]
fn each_kind_of_built_file_is_told_from_files_that_people_make() {
    // A module and an archive with nothing in them are valid as they are.
    let windows = [&b"MZ"[..], &[0; 58], &[64, 0, 0, 0], b"PE\0\0d\x86"].concat();
    let built: [(&str, &[u8], &str); 8] = [
        (
            "Main.class",
            b"\xca\xfe\xba\xbe\0\0\0\x41",
            "a Java class or a Mach-O program",
        ),
        ("add.wasm", b"\0asm\x01\0\0\0", "a WebAssembly module"),
        ("app.jar", b"PK\x03\x04\x14\0\x08\x08", "a built .jar file"),
        ("classes.dex", b"dex\n035\0", "an Android program"),
        ("empty.a", b"!<arch>\n", "a library archive or package"),
        ("lib/libz.so.1.3", b"\x01\0\x02", "a built .so file"),
        ("mod.PYC", b"\xcb\x0d\x0d\x0a\0\0\0\0", "a built .pyc file"),
        ("setup.dat", &windows, "a Windows program or library"),
    ];
    let sample = Sample::new(&[
        ("cube.obj", "v 0.0 0.0 0.0\nv 1.0 0.0 0.0\n"),
        ("MZ.txt", "MZ is how a program starts\n"),
        ("dex.txt", "dex\n035 is how one for Android starts\n"),
    ]);
    // `so` is a language too, and the flag of Somalia is a picture.
    sample.write("app.so.mo", b"\xde\x12\x04\x95\0\0\0\0");
    sample.write("flag.so.png", b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR");
    sample.commit(&[]);
    sample.check().expect(0, &format!("{FILES_PASS} 8"));

    for (name, content, _) in built {
        sample.write(name, content);
    }
    sample.commit(&[]);
    let run = sample.check();
    run.expect(1, "files  8 to fix");
    for (name, _, kind) in built {
        run.opens_as(1, name, "", kind);
    }
}

#[test]
fn chg_1_a_program_that_main_has_is_listed() {
    let sample = Sample::beside(&[], &[]);
    sample.git(&["switch", "--quiet", "main"]);
    sample.write("tool", program());
    sample.commit(&[]);
    sample.git(&["switch", "--quiet", "-C", "change"]);
    sample.commit(&[("notes.md", "Words only.\n")]);
    sample.check().expect(
        0,
        &format!("  ·   built files, as on main: tool is {}", program_kind()),
    );
}

// Without main nothing says what the change brings, so neither rule passes.
#[test]
fn r1_without_main_files_and_secrets_are_not_run() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    sample.git(&["branch", "--quiet", "-D", "main"]);
    let run = sample.check();
    for rule in ["files", "secrets"] {
        run.expect(
            1,
            &format!(
                "{rule}: not run: main was not found: there is no branch main or master, here or on origin"
            ),
        );
    }
}
