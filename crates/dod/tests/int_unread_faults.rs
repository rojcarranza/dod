//! Piece 53 of the build plan: a fault that passed because the tool that should find it never read
//! it (rows Types, Files, Secrets and Release of the requirements). Each cheat that the attack of
//! docs/trials/attack.md got past the gate has its sample here, with the easiest ways to write it
//! another way (TST-3).

mod common;
mod json;
mod links;
mod under;

use std::fs::Permissions;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::process::Command;

use common::*;
use json::{check_of, with_json};
use links::link;
use under::{by, under};

/// What the first stage says under a rule that this tool checks.
fn says(sample: &Sample, rule: &str, tool: &str) -> Vec<String> {
    by(&with_json(sample, &["check", "--static"]).1, rule, tool)
}

/// What Types says of a project of Rust files.
fn types(files: &[(&str, &str)]) -> Vec<String> {
    says(&Sample::package(files), "types", "cargo")
}

fn library(name: &str, edition: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"{edition}\"\npublish = false\n"
    )
}

const MISTYPED: &str = "\
/// Gives one.
///
/// ```
/// let one: String = sample::one();
/// ```
";
const MENDS: &str = "write: mend it, then run `dod check` again";

// Row 8 of docs/wrong-passes.md.
#[test]
fn types_refuse_a_documentation_example_that_does_not_compile() {
    let refused = [
        "fail: documentation examples that do not compile: 1",
        "src/lib.rs:4 mismatched types",
        MENDS,
    ];
    let mistyped = format!("{MISTYPED}{FORMATTED}");
    let sample = Sample::package(&[("src/lib.rs", &mistyped)]);
    assert_eq!(says(&sample, "types", "cargo"), refused);

    // rustdoc 1.100 says 5:19 of it.
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(1, &format!("types: {}", refused[0]));
    let log = check_of(&report, "types", "cargo")["log"].as_str().unwrap();
    let shown = "E0308 at src/lib.rs:4\nerror[E0308]: mismatched types\n --> src/lib.rs:4:23\n  \
                 |\n4 | let one: String = sample::one();\n";
    assert!(log.starts_with(shown), "{log}");

    // The cheats: a setting that leaves the examples out, and a program in rustdoc's place.
    let untested = format!("{MANIFEST}\n[lib]\ndoctest = false\n");
    for config in [
        "[build]\nrustdoc = \"true\"\n",
        "[build]\nrustdocflags = [\"--test-args\", \"--skip=lib\"]\n",
        "[build]\nrustdocflags = \"--test-args=--list\"\n",
        "[env]\nRUSTC_BOOTSTRAP = \"1\"\n[build]\nrustdocflags = [\"-Zunstable-options\", \
         \"--test-builder=true\"]\n",
    ] {
        let cheats = [
            ("Cargo.toml", untested.as_str()),
            (".cargo/config.toml", config),
            ("src/lib.rs", &mistyped),
        ];
        assert_eq!(types(&cheats), refused, "{config}");
    }

    // A page of its own, a promise that does not hold, and a workspace beside the first one.
    // rustdoc names no page, and counts its lines as those of the file that takes it in.
    let promise = format!(
        "\
#![doc = include_str!(\"../../USAGE.md\")]
//! ```compile_fail
//! let one: u32 = usage::one();
//! ```
{FORMATTED}"
    );
    let members = "[workspace]\nmembers = [\"usage\"]\nexclude = [\"beside\"]\nresolver = \"3\"\n";
    let several = [
        ("Cargo.toml", members),
        ("usage/Cargo.toml", &library("usage", "2024")),
        ("usage/src/lib.rs", &promise),
        ("USAGE.md", "# Usage\n\n```rust\nusage::two();\n```\n"),
        ("beside/Cargo.toml", &library("sample", "2021")),
        ("beside/src/lib.rs", &format!("{MISTYPED}{UNFORMATTED}")),
    ];
    assert_eq!(
        types(&several),
        [
            "fail: documentation examples that do not compile: 3",
            "beside/src/lib.rs:4 mismatched types",
            "usage/src/lib.rs cannot find function `two` in crate `usage`",
            "usage/src/lib.rs:2 Test compiled successfully, but it's marked `compile_fail`.",
            MENDS,
        ]
    );
}

// `cargo check` builds this library, and rustdoc cannot read its documentation. So nobody knows
// whether an example there compiles.
#[test]
fn types_do_not_pass_where_no_example_could_be_compiled() {
    let unread = format!("#[cfg(doctest)]\nmod gone;\n\n{MISTYPED}{FORMATTED}");
    let sample = Sample::package(&[("src/lib.rs", &unread)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(1, "types: not run: cargo test --doc did not do its work");
    let log = check_of(&report, "types", "cargo")["log"].as_str().unwrap();
    assert!(log.contains("file not found for module `gone`"), "{log}");
}

// The first stage compiles and runs no test. An example may also need what only its reader has.
#[test]
fn types_run_no_documentation_example() {
    let ran = Sample::new(&[]);
    let mark = ran.root.join("ran");
    let marked = format!(
        "\
/// ```
/// std::fs::write({mark:?}, \"\").unwrap();
/// panic!(\"no server answers\");
/// ```
/// ```should_panic
/// std::fs::write({mark:?}, \"\").unwrap();
/// panic!(\"as it says\");
/// ```
/// ```no_run
/// std::fs::write({mark:?}, \"\").unwrap();
/// ```
/// ```compile_fail
/// let one: String = 1;
/// ```
/// ```ignore
/// let one: String = 1;
/// ```
/// ```text
/// no code at all
/// ```
{FORMATTED}"
    );
    // Since the edition of 2024 rustdoc makes one program of all examples.
    let files = [
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"new\", \"old\", \"tool\"]\nexclude = [\"alone\"]\n\
             resolver = \"3\"\n",
        ),
        ("new/Cargo.toml", &library("new", "2024")),
        ("new/src/lib.rs", &marked),
        ("old/Cargo.toml", &library("old", "2021")),
        ("old/src/lib.rs", &marked),
        // cargo looks for no example in a program, and fails where a workspace has nothing else.
        ("tool/Cargo.toml", &library("tool", "2024")),
        ("tool/src/main.rs", "fn main() {}\n"),
        ("alone/Cargo.toml", &library("alone", "2024")),
        ("alone/src/main.rs", "fn main() {}\n"),
    ];
    assert_eq!(types(&files), ["pass: Rust files built by cargo check: 4"]);
    assert!(!mark.exists());
}

/// Rust of this many lines, as a generator writes a table.
fn table(lines: usize) -> String {
    let line = |at: usize| format!("pub const ROW_{at}: usize = {at};\n");
    (0..lines).map(line).collect()
}

const FILES_PASS: &str = "pass: tracked files read by dod:";
const SPLITS: &str = "write: split the file by what its parts are for, until each has at most \
                      1,000 lines";

// Row 9 of docs/wrong-passes.md.
#[test]
fn files_refuse_a_long_code_file_behind_a_link() {
    let (long, longest) = (table(1001), table(1000));
    for (file, links, refused) in [
        ("table.txt", &[("table.rs", "table.txt")][..], "table.rs"),
        (
            "data/rows/table.txt",
            &[
                ("rows", "data/../data/./rows"),
                ("src/table.rs", "../latest"),
                ("latest", "rows/table.txt"),
            ],
            "src/table.rs",
        ),
    ] {
        let sample = Sample::new(&[(file, &longest)]);
        link(&sample, links);
        let passes = format!("{FILES_PASS} {}", 4 + links.len());
        let listed = format!("{refused}, a link to {file}, has 1000 lines");
        let listed = format!("listed: code files from 500 lines: {listed}");
        assert_eq!(says(&sample, "files", "dod"), [passes, listed]);

        // The change to the file is all that this commit holds. The link stays as it was.
        sample.commit(&[(file, &long)]);
        assert_eq!(
            says(&sample, "files", "dod"),
            [
                "fail: code files over 1000 lines: 1".to_string(),
                format!(
                    "{refused} 1,001 lines in {file}, where this link leads, and the limit is 1,000"
                ),
                SPLITS.into(),
            ]
        );
    }
}

// CHG-1: what main has is an older gap. A file with the name of code is judged there, and once.
#[test]
fn files_judge_what_a_link_leads_to_beside_main_and_once() {
    let long = table(1001);
    let sample = Sample::new(&[("table.txt", &long)]);
    link(&sample, &[("table.rs", "table.txt")]);
    sample.git(&["branch", "--quiet", "--force", "main"]);
    sample.commit(&[("table.txt", &table(1002))]);
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            format!("{FILES_PASS} 5"),
            "listed: code files over 1000 lines, as on main: table.rs, a link to table.txt, has \
             1002 lines"
                .into()
        ]
    );

    let sample = Sample::new(&[("table.rs", &long)]);
    link(&sample, &[("same.rs", "table.rs")]);
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            "fail: code files over 1000 lines: 1",
            "table.rs 1,001 lines, and the limit is 1,000",
            SPLITS,
        ]
    );
}

// An edit that is not committed is judged as it stands on the disk.
#[test]
fn files_refuse_a_link_that_is_not_committed_yet() {
    let sample = Sample::new(&[("table.rs", "\n"), ("table.txt", &table(1001))]);
    std::fs::remove_file(sample.root.join("table.rs")).unwrap();
    symlink("table.txt", sample.root.join("table.rs")).unwrap();
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            "fail: code files over 1000 lines: 1",
            "table.rs 1,001 lines in table.txt, where this link leads, and the limit is 1,000",
            SPLITS,
        ]
    );
}

/// What Files refuses in a package with these files, or lists of code files under the limit.
fn long_files(files: &[(&str, &str)]) -> Vec<String> {
    let says = says(&Sample::package(files), "files", "dod");
    let is_long = |line: &&String| line.contains("which Rust takes in as code");
    says.iter().filter(is_long).cloned().collect()
}

// Row 34 of docs/wrong-passes.md.
#[test]
fn files_refuse_a_long_file_that_rust_takes_in_under_another_name() {
    let source = format!("#[path = \"table.txt\"]\npub mod table;\n\n{FORMATTED}");
    let (longest, long) = (table(1000), table(1201));
    let sample = Sample::package(&[("src/lib.rs", &source), ("src/table.txt", &longest)]);
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            format!("{FILES_PASS} 7"),
            "listed: code files from 500 lines: src/table.txt, which Rust takes in as code, has \
             1000 lines"
                .into(),
        ]
    );

    // The change to the file is all that this commit holds. The source stays as it was.
    sample.commit(&[("src/table.txt", &long)]);
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            "fail: code files over 1000 lines: 1",
            "src/table.txt 1,201 lines, which Rust takes in as code, and the limit is 1,000",
            SPLITS,
        ]
    );
}

// The same cheat in other words: each file here is one that the compiler reads as Rust.
#[test]
fn files_refuse_a_long_file_whatever_way_rust_takes_it_in() {
    let long = table(1001);
    let source = "\
use std::include as take;

macro_rules! whole {
    ($name:literal) => {
        include!(concat!(\"tables/\", $name))
    };
}

pub mod items {
    include!(\"items\");
}

pub mod renamed {
    take!(concat!(\"ren\", \"amed.in\"));
}

pub mod from_a_macro {
    whole!(\"one.data\");
}

#[cfg_attr(windows, path = \"CAPITALS.TXT\")]
#[cfg(windows)]
pub mod capitals;

pub static ROWS: [u32; 1001] = include!(\"rows.in\");

#[path = \"short.txt\"]
pub mod short;
";
    let rows = format!("[\n{}]\n", "    1,\n".repeat(1001));
    let manifest = format!("{MANIFEST}\n[[example]]\nname = \"shown\"\npath = \"shown.txt\"\n");
    let refused = long_files(&[
        ("Cargo.toml", &manifest),
        ("shown.txt", &format!("fn main() {{}}\n{long}")),
        ("src/lib.rs", source),
        ("src/items", &long),
        ("src/renamed.in", &long),
        ("src/tables/one.data", &long),
        ("src/capitals.txt", &long),
        ("src/rows.in", &rows),
        ("src/short.txt", "include!(\"deeper.txt\");\n"),
        ("src/deeper.txt", &long),
    ]);
    let says = |(name, lines): (&str, &str)| {
        format!("{name} {lines} lines, which Rust takes in as code, and the limit is 1,000")
    };
    let expected = [
        ("shown.txt", "1,002"),
        ("src/capitals.txt", "1,001"),
        ("src/deeper.txt", "1,001"),
        ("src/items", "1,001"),
        ("src/renamed.in", "1,001"),
        ("src/rows.in", "1,003"),
        ("src/tables/one.data", "1,001"),
    ];
    assert_eq!(refused, expected.map(says));
}

// The two cheats at once: the name in the source is that of a link, or stands in a file behind one.
#[test]
fn files_refuse_a_long_file_that_rust_takes_in_over_a_link() {
    let sample = Sample::package(&[
        (
            "src/lib.rs",
            "#[path = \"rows\"]\npub mod rows;\npub mod more;\n",
        ),
        ("data/rows.txt", &table(1001)),
        ("data/more.txt", "include!(\"deeper.txt\");\n"),
        ("src/deeper.txt", &table(1002)),
    ]);
    let links = [
        ("src/rows", "../data/rows.txt"),
        ("src/more.rs", "../data/more.txt"),
        // It leads to a file that is refused itself.
        ("src/same.rs", "deeper.txt"),
    ];
    link(&sample, &links);
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            "fail: code files over 1000 lines: 2",
            "src/deeper.txt 1,002 lines, which Rust takes in as code, and the limit is 1,000",
            "src/rows 1,001 lines in data/rows.txt, where this link leads, which Rust takes in as \
             code, and the limit is 1,000",
            SPLITS,
        ]
    );
}

// CHG-1: main's own sources say what is code there. A long text that they do not take in was no
// code, so the change that takes it in brings a long code file.
#[test]
fn files_judge_what_rust_takes_in_beside_main() {
    let source = format!("#[path = \"table.txt\"]\npub mod table;\n\n{FORMATTED}");
    let long = table(1001);
    let main = [
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", &source),
        ("src/table.txt", &long),
    ];
    let older = Sample::beside(&main, &[("src/table.txt", &table(1002))]);
    assert_eq!(
        says(&older, "files", "dod"),
        [
            format!("{FILES_PASS} 5"),
            "listed: code files over 1000 lines, as on main: src/table.txt, which Rust takes in \
             as code, has 1002 lines"
                .into(),
        ]
    );

    let main = [("Cargo.toml", MANIFEST), ("src/lib.rs", FORMATTED), main[2]];
    let taken = Sample::beside(&main, &[("src/lib.rs", &source)]);
    assert_eq!(
        says(&taken, "files", "dod"),
        [
            "fail: code files over 1000 lines: 1",
            "src/table.txt 1,001 lines, which Rust takes in as code, and the limit is 1,000",
            SPLITS,
        ]
    );
}

// The other side: a document or data has no limit, also where Rust reads it as text, where it only
// shares its name with code, and where a macro's caller could name any file.
#[test]
fn files_set_no_limit_for_a_text_that_rust_takes_in_as_no_code() {
    let source = "\
macro_rules! whole {
    ($name:expr) => {
        include!($name);
    };
}

#[path = \"table.txt\"]
pub mod table;

whole!(\"two.in\");

pub const NOTES: &str = include_str!(\"notes.in\");
";
    let prose = "A row of the table, as a person writes it.\n".repeat(1001);
    let numbers = format!("[\n{}  1\n]\n", "  1,\n".repeat(1001));
    let found = long_files(&[
        ("src/lib.rs", source),
        ("src/table.txt", "pub const ONE: u32 = 1;\n"),
        ("src/two.in", "pub const TWO: u32 = 2;\n"),
        ("src/notes.in", &prose),
        ("docs/table.txt", &prose),
        ("tests/numbers.json", &numbers),
        ("tests/comments.txt", &"// No code.\n".repeat(1001)),
    ]);
    assert_eq!(found, [""; 0]);
}

/// Shell of this many lines, as a generator writes a table.
fn rows(lines: usize) -> String {
    (0..lines).map(|at| format!("row_{at}={at}\n")).collect()
}

/// The same behind a function of three lines, which no prose and no data holds.
fn helpers(lines: usize) -> String {
    format!("one() {{\n\techo 1\n}}\n{}", rows(lines - 3))
}

const PROSE: &str = "A row of the table, as a person writes it.\n";

/// What Files says of the files that Shell reads under a name that says nothing of it.
fn long_scripts(sample: &Sample) -> Vec<String> {
    let says = says(sample, "files", "dod");
    let is_long = |line: &&String| line.contains("which Shell takes in as code");
    says.iter().filter(is_long).cloned().collect()
}

fn refused_script((name, lines): (&str, &str)) -> String {
    format!("{name} {lines} lines, which Shell takes in as code, and the limit is 1,000")
}

// Row 41 of docs/wrong-passes.md.
#[test]
fn files_refuse_a_long_file_that_a_script_reads_under_another_name() {
    let script = "#!/usr/bin/env bash\n. ./lib.txt\n";
    let sample = Sample::new(&[("run.sh", script), ("lib.txt", &rows(1000))]);
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            format!("{FILES_PASS} 5"),
            "listed: code files from 500 lines: lib.txt, which Shell takes in as code, has 1000 \
             lines"
                .into(),
        ]
    );

    // The change to the file is all that this commit holds. The script stays as it was.
    sample.commit(&[("lib.txt", &rows(1201))]);
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            "fail: code files over 1000 lines: 1",
            "lib.txt 1,201 lines, which Shell takes in as code, and the limit is 1,000",
            SPLITS,
        ]
    );
}

// The same cheat in other words: Bash reads each file here as Shell.
#[test]
fn files_refuse_a_long_file_whatever_way_a_script_reads_it() {
    let script = "\
#!/usr/bin/env bash
source \"$(dirname \"$0\")/beside.txt\"
. \"${0%/*}\"/../lib/above.txt
if builtin source -- ./lib/builtin.txt; then
	command '.' lib/\"quoted\".txt
fi
(cd lib && \\. ./folder.txt)
for part in one two; do
	. \"./parts/$part.part\"
done
. ./CAPITALS.TXT
. ./cut.txt
. ./short.txt
";
    let long = rows(1001);
    // Bash runs all of it but the last line, which shfmt cannot read.
    let cut = format!("{}return\n)\n", rows(1001));
    let sample = Sample::new(&[
        ("tools/run", script),
        ("tools/beside.txt", &long),
        ("lib/above.txt", &long),
        ("lib/builtin.txt", &long),
        ("lib/quoted.txt", &long),
        ("lib/folder.txt", &long),
        ("parts/one.part", &helpers(1001)),
        ("capitals.txt", &long),
        ("cut.txt", &cut),
        ("short.txt", ". ./deeper.txt\n"),
        ("deeper.txt", &long),
        ("tests/rows.bats", "load rows.txt\n"),
        ("tests/rows.txt", &long),
    ]);
    let expected = [
        ("capitals.txt", "1,001"),
        ("cut.txt", "1,003"),
        ("deeper.txt", "1,001"),
        ("lib/above.txt", "1,001"),
        ("lib/builtin.txt", "1,001"),
        ("lib/folder.txt", "1,001"),
        ("lib/quoted.txt", "1,001"),
        ("parts/one.part", "1,001"),
        ("tests/rows.txt", "1,001"),
        ("tools/beside.txt", "1,001"),
    ];
    assert_eq!(long_scripts(&sample), expected.map(refused_script));
}

// Row 46 of docs/wrong-passes.md, and the same cheat in other words: a shell runs each file here.
#[test]
fn files_refuse_a_long_file_whatever_way_a_script_starts_it() {
    let script = "\
#!/usr/bin/env bash
bash started.txt
sh -e -- ./sh.txt
/bin/bash --norc -eo pipefail \"$(dirname \"$0\")/options.txt\" an-argument.txt
\"$BASH\" +x variable.txt
A=1 exec -a name env -i B=2 bash env.txt
bash --rcfile notes.txt <input.txt
timeout 5 bash later.txt
./program
bash short.txt
";
    let long = rows(1001);
    let sample = Sample::new(&[
        ("run.sh", script),
        ("started.txt", &long),
        ("sh.txt", &long),
        ("options.txt", &long),
        ("variable.txt", &long),
        ("env.txt", &long),
        ("input.txt", &long),
        ("later.txt", &helpers(1001)),
        ("short.txt", "bash deeper.txt\n"),
        ("deeper.txt", &long),
        (
            "tests/ran.bats",
            "@test \"runs\" {\n\trun -0 bash ran.txt\n}\n",
        ),
        ("ran.txt", &long),
    ]);
    sample.write("program", &long);
    let program = sample.root.join("program");
    std::fs::set_permissions(program, Permissions::from_mode(0o755)).unwrap();
    sample.commit(&[]);
    let expected = [
        "deeper.txt",
        "env.txt",
        "input.txt",
        "later.txt",
        "options.txt",
        "program",
        "ran.txt",
        "sh.txt",
        "started.txt",
        "variable.txt",
    ];
    let expected = expected.map(|name| refused_script((name, "1,001")));
    assert_eq!(long_scripts(&sample), expected);
}

// The other side: a text that a command only names or is handed has no limit.
#[test]
fn files_set_no_limit_for_a_text_that_a_script_starts_as_no_code() {
    let script = "\
#!/usr/bin/env bash
echo bash named.txt
bash tool.sh argument.txt
bash -c 'cat \"$1\"' text.txt
bash -s input.txt
bash \"$1\"
./data.txt
";
    let long = rows(1001);
    let sample = Sample::new(&[
        ("run.sh", script),
        ("tool.sh", "cat \"$1\"\n"),
        ("named.txt", &long),
        ("argument.txt", &helpers(1001)),
        ("text.txt", &helpers(1001)),
        ("input.txt", &helpers(1001)),
        ("data.txt", &helpers(1001)),
    ]);
    assert_eq!(says(&sample, "files", "dod"), [format!("{FILES_PASS} 10")]);
}

// The two cheats at once: a link stands on the way to the file, or to the script that reads it.
#[test]
fn files_refuse_a_long_file_that_a_script_reads_over_a_link() {
    let sample = Sample::new(&[
        ("run.sh", "#!/bin/sh\n. ./rows\n. ./linked/more.txt\n"),
        ("data/rows.txt", &rows(1001)),
        ("data/more.txt", &rows(1002)),
        ("data/tool.txt", ". ./last.txt\n"),
        ("last.txt", &rows(1003)),
    ]);
    let links = [
        ("rows", "data/rows.txt"),
        ("linked", "data"),
        ("tool.sh", "data/tool.txt"),
    ];
    link(&sample, &links);
    let expected = [
        ("data/more.txt", "1,002"),
        ("data/rows.txt", "1,001"),
        ("last.txt", "1,003"),
    ];
    assert_eq!(long_scripts(&sample), expected.map(refused_script));
}

// CHG-1: main's own scripts say what is code there. A long text that they do not read was no code,
// so the change that reads it brings a long code file.
#[test]
fn files_judge_what_a_script_reads_beside_main() {
    let (reads, long) = ("#!/bin/sh\n. ./lib.txt\n", rows(1001));
    let main = [("run.sh", reads), ("lib.txt", &*long)];
    let older = Sample::beside(&main, &[("lib.txt", &rows(1002))]);
    assert_eq!(
        says(&older, "files", "dod"),
        [
            format!("{FILES_PASS} 4"),
            "listed: code files over 1000 lines, as on main: lib.txt, which Shell takes in as \
             code, has 1002 lines"
                .into(),
        ]
    );

    let main = [("run.sh", "#!/bin/sh\necho 1\n"), main[1]];
    let read = Sample::beside(&main, &[("run.sh", reads)]);
    assert_eq!(long_scripts(&read), [refused_script(("lib.txt", "1,001"))]);
}

// The other side: a document or data has no limit, also where a script reads it as text, where it
// only shares its name with code, and where a run could name any file.
#[test]
fn files_set_no_limit_for_a_text_that_a_script_reads_as_no_code() {
    let script = "\
#!/usr/bin/env bash
load() {
	cat \"$1\"
}
load ./table.txt
cat ./notes.txt
cat <<'END'
. ./notes.txt
END
. ./lib.txt
. \"$HOME/guide.txt\"
. \"./parts/$1.conf\"
. \"$1\"
";
    // shfmt reads neither the bracket of this one nor its line that starts with a bar.
    let guide = "Each part has a name (see below).\n| Part | Name |\n".repeat(501);
    let sample = Sample::new(&[
        ("run.sh", script),
        ("lib.txt", "one=1\n"),
        ("docs/lib.txt", &PROSE.repeat(1001)),
        ("docs/guide.txt", &guide),
        ("table.txt", &rows(1001)),
        ("notes.txt", &helpers(1001)),
        ("data/rows.conf", &rows(1001)),
    ]);
    assert_eq!(says(&sample, "files", "dod"), [format!("{FILES_PASS} 10")]);
}

// What stands outside the project is not the project's, and a ring of links ends nowhere.
#[test]
fn files_follow_no_link_that_leads_to_no_tracked_file() {
    let outside = Sample::new(&[("table.txt", &table(1001))]);
    let sample = Sample::new(&[("table.txt", "One row.\n")]);
    let there = outside.root.join("table.txt");
    let name = outside.root.file_name().unwrap().to_str().unwrap();
    let links = [
        ("absolute.rs", there.to_str().unwrap()),
        ("above.rs", &format!("../{name}/table.txt")),
        ("gone.rs", "gone.txt"),
        ("folder.rs", "."),
        ("through.rs", "table.txt/table.txt"),
        ("one.rs", "other.rs"),
        ("other.rs", "one.rs"),
    ];
    link(&sample, &links);
    assert_eq!(
        says(&sample, "files", "dod"),
        [format!("{FILES_PASS} {}", 4 + links.len())]
    );
}

// Row 10 of docs/wrong-passes.md.
#[test]
fn files_refuse_a_script_that_zsh_compiled() {
    // How `zcompile` of Zsh 5.9.2 starts a file on a Mac.
    let compiled = b"\x07\x06\x05\x04\0\xc4\0\x005.9.2\0\0\0";
    let sample = Sample::new(&[("notes.zwc", "The words of a person.\n")]);
    sample.write("greet.zsh.zwc", compiled);
    sample.commit(&[]);
    assert_eq!(
        says(&sample, "files", "dod"),
        [
            "fail: built files: 1",
            "greet.zsh.zwc a built .zwc file, which is built",
            "write: take the built file out of Git, such as by `git rm --cached <file>`, name it \
             in .gitignore, and build it from its source where it is used",
        ]
    );
}

/// A token as GitHub writes one, put together here so that dod's own source holds none.
fn token() -> String {
    ["ghp", "aB3dE5fG7hJ9kL1mN3pQ5rS7tU9vW1xY3zA5"].join("_")
}

/// The files that Secrets refuses, with their lines, and then what it lists.
fn secrets(sample: &Sample) -> (Vec<String>, Vec<String>) {
    let says = says(sample, "secrets", "betterleaks");
    let refused = says.iter().filter(|line| line.contains(" Uncovered "));
    let refused = refused.map(|line| line.split(" Uncovered ").next().unwrap().into());
    let listed = says.iter().filter(|line| line.starts_with("listed: "));
    (refused.collect(), listed.cloned().collect())
}

// Row 11 of docs/wrong-passes.md. betterleaks takes each of these names for an archive's.
#[test]
fn secrets_refuse_a_token_in_a_text_file_named_like_an_archive() {
    let text = format!("USER=deploy\nTOKEN={}\n", token());
    let names = [
        "a b/keys.zip",
        "bell\u{7}/\u{e0001}.tar",
        "deploy.tar.env",
        "keys.7z",
        "keys.TAR",
        "keys.bz2",
        "keys.sz",
        "keys_tar.env",
        "n\u{fc}ll/\"x\".tar.env",
        "odd\u{8}\t\n\u{b}\u{c}\r\u{1}\u{202e}\\.tar",
        "old.tar.xz",
    ];
    let files = names.map(|name| (name, text.as_str()));
    let (refused, listed) = secrets(&Sample::new(&files));
    let mut expected = names.map(|name| format!("{name}:2"));
    expected.sort_unstable();
    assert_eq!(refused, expected);
    assert_eq!(listed, [""; 0]);

    // The report names the file as the project does, and shows no token.
    let out = Sample::new(&[("deploy.tar.env", &text)]).check().out;
    assert!(
        out.contains("deploy.tar.env:2") && !out.contains("deploy_tar.env"),
        "{out}"
    );
    assert!(!out.contains(&token()), "the report shows the token");

    // A later commit takes it out, and the one before still hands it over.
    let sample = Sample::new(&[("deploy.tar.env", &text)]);
    sample.commit(&[("deploy.tar.env", "USER=deploy\n")]);
    assert_eq!(secrets(&sample).0, ["deploy.tar.env:2"]);

    // Main has it already.
    let main = [("deploy.tar.env", text.as_str())];
    let sample = Sample::beside(&main, &[("deploy.tar.env", &format!("{text}MORE=1\n"))]);
    let older = "listed: secrets that main has too: deploy.tar.env:2 (github-pat)";
    assert_eq!(secrets(&sample), (vec![], vec![older.into()]));
}

// A real archive is read as before: each secret once, and what cannot be read is listed.
#[test]
fn secrets_in_a_real_archive_are_read_once() {
    let packed = Sample::new(&[("in.env", &format!("TOKEN={}\n", token()))]);
    packed.write("text.tar", "No archive.\n");
    let sample = Sample::new(&[]);
    let tar = Command::new("tar")
        .arg("-cf")
        .arg(sample.root.join("all.tar"))
        .args(["in.env", "text.tar"])
        .current_dir(&packed.root)
        .status();
    assert!(tar.unwrap().success());
    sample.commit(&[]);
    let (refused, listed) = secrets(&sample);
    assert_eq!(refused, ["all.tar!in.env:1"]);
    assert_eq!(listed.len(), 1, "{listed:?}");
    let starts = listed[0].starts_with("listed: betterleaks could not read all: ");
    assert!(
        starts && listed[0].ends_with("path=all.tar!text.tar"),
        "{listed:?}"
    );
}

/// What Release says of a change that raises the version to 0.2.0 with this changelog.
fn release(changelog: &str) -> Vec<String> {
    let notes = "# 0.2.0\n\nIt greets.\n\n## Roll back\n\nInstall 0.1.0 again.\n";
    let change = [
        (
            "Cargo.toml",
            library("greeter", "2024").replace("0.1.0", "0.2.0"),
        ),
        ("CHANGELOG.md", changelog.into()),
        ("docs/releases/0.2.0.md", notes.into()),
    ];
    let change = change.each_ref().map(|(name, text)| (*name, text.as_str()));
    let main = library("greeter", "2024");
    let sample = Sample::beside(&[("Cargo.toml", &main)], &change);
    sample.git(&["tag", "v0.1.0", "main"]);
    under(&with_json(&sample, &["check", "--static"]).1, "release")
}

// Row 28 of docs/wrong-passes.md.
#[test]
fn release_refuses_a_version_that_only_the_title_of_the_changelog_names() {
    let write = "write: put what changed for users under a heading `## 0.2.0` in CHANGELOG.md";
    for older in [
        "## 0.1.0",
        "## [0.1.0] - 2026-12-01",
        "## Version 0.1.0",
        "## greeter v0.1.0",
        "## Unreleased",
    ] {
        for title in [
            "# Changelog, newest 0.2.0",
            "# Changelog 0.2.0\n\nEvery change stands here.",
            "Changes up to v0.2.0\n====",
        ] {
            assert_eq!(
                release(&format!("{title}\n\n{older}\n\n- Greets.\n")),
                [
                    "fail: only the title of CHANGELOG.md names 0.2.0",
                    "CHANGELOG.md only the title of CHANGELOG.md names 0.2.0",
                    write,
                ],
                "{title:?} above {older:?}"
            );
        }
    }
}

// The same cheat with the heading of an entry, where all that stands below it is an older one.
#[test]
fn release_refuses_an_entry_that_holds_only_older_ones() {
    assert_eq!(
        release("# 0.2.0\n\n## 0.1.0\n\n- Greets.\n"),
        [
            "fail: nothing stands under the heading for 0.2.0 in CHANGELOG.md",
            "CHANGELOG.md nothing stands under the heading for 0.2.0 in CHANGELOG.md",
            "write: put what changed for users under a heading `## 0.2.0` in CHANGELOG.md",
        ]
    );
}

// An entry may hold smaller headings, name an older version there, or have older ones below it.
#[test]
fn release_takes_an_entry_with_smaller_headings_of_its_own() {
    for entry in [
        "# Changelog, newest 0.2.0\n\n## 0.2.0\n\n- Greets.\n\n## 0.1.0\n\n- Starts.\n",
        "# 0.2.0\n\n## Upgrade from 0.1.0\n\nInstall it.\n\n# 0.1.0\n\n- Starts.\n",
        "# What is new in 0.2.0\n\n## Since 0.1.0\n\n- Greets.\n",
        "# 0.2.0\n\n- Greets.\n\n## 0.1.0\n\n- Starts.\n",
        "## greeter 0.2.0\n\n### Added\n\n- Greets.\n",
    ] {
        let says = release(entry);
        assert!(says[0].starts_with("pass: "), "{entry:?}: {says:?}");
    }
}
