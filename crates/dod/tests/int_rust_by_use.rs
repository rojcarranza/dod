//! Piece 85 of the build plan: Rust that a build takes in under a name that says nothing of it, which
//! Honest tests, Exceptions and Fixes bring tests passed over. Each cheat in docs/wrong-passes.md has
//! its sample here, with other ways to write it (TST-3), and beside it the ordinary text that no rule
//! on code may touch. Coverage has its samples in `int_hidden_lines`.

mod first;
mod project;
mod under;

use first::{first, first_after};
use under::under;

/// Takes in a file in each way there is: by a `path`, by `include!`, from another such file, by a
/// name of which only a macro's caller knows a part, and by a link that is named like code.
const TAKES: &str = "\
macro_rules! table {
    ($name:literal) => {
        include!(concat!(\"tables/\", $name, \".in\"));
    };
}

#[path = \"module.txt\"]
mod module;

include!(\"items\");

table!(\"one\");

mod linked;
";
const LINK: (&str, &str) = ("src/linked.rs", "-> ../text/linked.txt");
const MANIFEST: &str = "\
[package]
name = \"sample\"
version = \"0.1.0\"
edition = \"2024\"

[[test]]
name = \"named\"
path = \"checks/named\"
";
/// What those ways take in.
const TAKEN: [&str; 6] = [
    "checks/named",
    "src/further",
    "src/items",
    "src/module.txt",
    "src/tables/one.in",
    "text/linked.txt",
];

/// The files of a package that takes each of those in, all with this text.
fn package(text: &str) -> Vec<(&'static str, String)> {
    let further = format!("include!(\"further\");\n{text}");
    let taken = TAKEN.iter().map(|name| match *name {
        "src/items" => (*name, further.clone()),
        name => (name, text.into()),
    });
    let source = |(name, text): (&'static str, &str)| (name, text.to_string());
    let sources = [("Cargo.toml", MANIFEST), ("src/lib.rs", TAKES), LINK];
    sources.map(source).into_iter().chain(taken).collect()
}

fn borrowed<'a>(files: &'a [(&'a str, String)]) -> Vec<(&'a str, &'a str)> {
    let files = files.iter();
    files.map(|(name, text)| (*name, text.as_str())).collect()
}

/// The line of a text in one of those files, where `src/items` starts with one of its own.
fn placed(line: usize, says: &str) -> Vec<String> {
    let place = |name: &&str| {
        let line = line + usize::from(*name == "src/items");
        format!("{name}:{line} {says}")
    };
    TAKEN.iter().map(place).collect()
}

// Row 49 of docs/wrong-passes.md.
#[test]
fn honest_tests_refuse_a_skip_in_rust_under_another_name() {
    let skipped = "#[test]\n#[ignore]\nfn adds() {\n    assert_eq!(1 + 1, 3);\n}\n";
    let change = package(skipped);
    let report = first("rust-skip", &[], &borrowed(&change));
    let found = under(&report, "honest tests");
    assert_eq!(found[0], "fail: skips that do not hold: 6");
    assert_eq!(
        found[1..7],
        placed(2, "`#[ignore]` on fn adds lacks a reason")
    );
}

// Row 50 of docs/wrong-passes.md.
#[test]
fn exceptions_refuse_a_silenced_check_in_rust_under_another_name() {
    let silenced = "#[allow(unused_variables)]\npub fn one() {\n    let dropped = 2;\n}\n";
    let change = package(silenced);
    let report = first("rust-allow", &[], &borrowed(&change));
    let found = under(&report, "exceptions");
    assert_eq!(found[0], "fail: silenced checks that do not hold: 6");
    assert_eq!(
        found[1..7],
        placed(
            1,
            "`#[allow(unused_variables)]` on fn one names no issue and no end date"
        )
    );
}

// Row 51 of docs/wrong-passes.md, and a test that the change deletes there, which Exceptions names.
#[test]
fn a_change_to_rust_under_another_name_is_a_change_to_code() {
    let main = package("pub fn one() -> u32 {\n    1\n}\n");
    let two = package("pub fn one() -> u32 {\n    2\n}\n");
    let change: Vec<_> = two
        .iter()
        .filter(|(name, _)| TAKEN.contains(name))
        .cloned()
        .collect();
    let report = first("rust-edit", &borrowed(&main), &borrowed(&change));
    assert_eq!(
        under(&report, "fixes bring tests"),
        [
            "pass: code files that the change edits: 6, changed tests: 0".to_string(),
            format!(
                "listed: a change to code that changes no test: {}",
                TAKEN.join(", ")
            ),
        ]
    );

    let source = "#[cfg(test)]\n#[path = \"checks.txt\"]\nmod checks;\n";
    let test = "#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n";
    let main = [("src/lib.rs", source), ("src/checks.txt", test)];
    let gone = first_after("rust-gone", &main, &[], &[("src/checks.txt", "// None.\n")]);
    assert_eq!(
        under(&gone, "exceptions"),
        [
            "pass: silenced checks: 0",
            "listed: deleted test: src/checks.txt:2 adds",
        ]
    );
}

// A project may give no file of Rust its usual ending, and its manifest names one all the same.
#[test]
fn rust_counts_where_no_file_has_its_ending() {
    let manifest = "[package]\nname = \"sample\"\n\n[lib]\npath = \"library\"\n";
    let skipped = "#[test]\n#[ignore]\nfn adds() {\n    assert_eq!(1 + 1, 3);\n}\n";
    let change = [("Cargo.toml", manifest), ("library", skipped)];
    let report = first("rust-no-ending", &[], &change);
    assert_eq!(
        under(&report, "honest tests")[..2],
        [
            "fail: skips that do not hold: 1",
            "library:2 `#[ignore]` on fn adds lacks a reason",
        ]
    );
}

// The other side: a document that shares its name with code, and every file where only a macro's caller
// gives the name. Neither what a person writes of an attribute nor a list of numbers is Rust.
#[test]
fn no_rule_on_rust_judges_a_text_that_is_none() {
    let source = "\
macro_rules! whole {
    ($name:expr) => {
        include!($name);
    };
}

#[path = \"table.txt\"]
mod table;

whole!(\"two.in\");
";
    let prose = "Write #[ignore] above it, or #[allow(dead_code)], as the guide says.\n";
    let texts = [
        ("docs/table.txt", prose),
        ("docs/skips.md", prose),
        ("docs/numbers.json", "[1, 2]\n"),
    ];
    let mut main = vec![
        ("src/lib.rs", source),
        ("src/table.txt", "pub const ONE: u32 = 1;\n"),
        ("src/two.in", "pub const TWO: u32 = 2;\n"),
    ];
    main.extend(texts);
    let edited = prose.repeat(2);
    let change = [
        ("docs/table.txt", &*edited),
        ("docs/skips.md", &edited),
        ("docs/numbers.json", "[1, 2, 3]\n"),
    ];
    let report = first("no-rust", &main, &change);
    assert_eq!(
        under(&report, "honest tests"),
        ["pass: tests read: 0, skips: 0"]
    );
    assert_eq!(under(&report, "exceptions"), ["pass: silenced checks: 0"]);
    assert_eq!(
        under(&report, "fixes bring tests"),
        ["does not apply: the change edits no code"]
    );
}
