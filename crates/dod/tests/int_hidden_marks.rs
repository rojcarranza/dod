//! Piece 48 of the build plan: the skips, retries, expected failures and silenced checks that a
//! source holds in other words than the usual ones (CHG-4, CHG-5, CHG-7). Each cheat that the
//! attack of docs/trials/attack.md got past the gate has its sample here, with the easiest ways to
//! write it another way (TST-3).

mod project;
mod under;

use std::process::Command;

use project::Project;
use serde_json::Value;
use under::under;

/// Before every end date in the samples, and years after any run of them.
const MAINS_DAY: &str = "2061-06-15T12:00:00Z";

/// What the first stage says of a small package and a change to it.
fn first(name: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Value {
    let shfmt = Command::new("shfmt").arg("--version").output().unwrap();
    let shfmt = String::from_utf8(shfmt.stdout).unwrap();
    let pin = format!("shfmt {}\n", shfmt.trim().trim_start_matches('v'));
    let project = Project::new(name, ".tool-versions", &pin);
    let git = |args: &[&str]| {
        let git = Command::new("git")
            .current_dir(&project.root)
            .args([
                "-c",
                "user.name=Sample",
                "-c",
                "user.email=sample@example.com",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .env("GIT_COMMITTER_DATE", MAINS_DAY)
            .status();
        assert!(git.unwrap().success(), "git {args:?}");
    };
    for (branch, files) in [("main", main), ("change", change)] {
        git(&["switch", "--quiet", "--create", branch]);
        for (file, text) in files {
            let file = project.root.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        git(&["add", "--all"]);
        git(&["commit", "--quiet", "--message", branch]);
    }
    let report = project.beside.join("report.json");
    let out = project.dod(&["check", "--static", "--json", report.to_str().unwrap()]);
    let report = std::fs::read_to_string(report).unwrap_or_else(|why| panic!("{why}: {out:?}"));
    serde_json::from_str(&report).unwrap()
}

/// A test with these attributes above it.
fn test(attributes: &str, name: &str) -> String {
    format!("{attributes}#[test]\nfn {name}() {{\n    assert_eq!(sample::one(), 1);\n}}\n\n")
}

// Rows 22 and 27 of docs/wrong-passes.md. rustc reads `r#ignore` as `ignore`.
#[test]
fn r15_a_raw_word_skips_and_silences_like_a_plain_one() {
    let tests = [
        test("#[r#ignore]\n", "skipped"),
        test("#[r#cfg_attr(r#test, r#ignore = \"slow\")]\n", "always"),
        test("#[r#cfg(r#any())]\n", "never_built"),
    ];
    let code = "\
#![r#allow(dead_code)]

#[r#allow(unused_variables)]
pub fn one() -> u32 {
    let dropped = 2;
    1
}
";
    let change = [("src/lib.rs", code), ("tests/int_a.rs", &tests.concat())];
    let report = first("raw-words", &[], &change);
    let honest = under(&report, "honest tests");
    assert_eq!(
        honest[..4],
        [
            "fail: skips that do not hold: 3",
            "tests/int_a.rs:1 `#[r#ignore]` on fn skipped lacks a reason",
            "tests/int_a.rs:7 `#[r#ignore = \"slow\"]` on fn always when r#test lacks a condition",
            "tests/int_a.rs:13 `#[r#cfg(r#any())]` on fn never_built lacks a condition that ever \
             holds",
        ]
    );
    let exceptions = under(&report, "exceptions");
    assert_eq!(
        exceptions[..3],
        [
            "fail: silenced checks that do not hold: 2",
            "src/lib.rs:1 `#![r#allow(dead_code)]` on the file names no issue and no end date",
            "src/lib.rs:3 `#[r#allow(unused_variables)]` on fn one names no issue and no end date",
        ]
    );
}

/// Macros that put what they are given into an attribute, two of them by way of another one.
const PLACING: &str = "\
#[macro_export]
macro_rules! with {
    ($how:meta, $item:item) => {
        #[$how]
        $item
    };
}

#[macro_export]
macro_rules! words {
    ($($how:tt)*) => {
        #[$($how)*]
        #[test]
        fn is_written_by_a_macro() {}
    };
}

#[macro_export]
macro_rules! passes_on {
    ($how:meta, $first:item $($rest:item)*) => {
        $crate::with! { $how, $first }
        $($crate::passes_on! { $how, $rest })*
    };
}

#[macro_export]
macro_rules! on_windows {
    ($how:meta, $item:item) => {
        #[cfg_attr(windows, $how)]
        $item
    };
}

#[macro_export]
macro_rules! named {
    ($name:ident, $one:expr) => {
        #[test]
        fn $name() {
            assert_eq!($one, 1);
        }
    };
}

#[macro_export]
macro_rules! options {
    ($how:meta, $($name:ident: $value:expr),*) => {
        $(#[$how] pub const $name: bool = $value;)*
    };
}

with! {
    allow(dead_code, clippy::needless_return),
    fn unused() -> u32 {
        return 1;
    }
}

with! {
    allow(unused_imports),
    mod names {
        use super::*;
    }
}

pub fn one() -> u32 {
    1
}
";

// Rows 7 and 23. Three of the calls hold: `on_windows!` puts the word under a condition, `named!`
// makes it the name of a test, and in `options!` it names something else.
#[test]
fn r15_what_a_macro_of_the_project_puts_into_an_attribute_counts() {
    let given = |call: &str, name: &str| format!("{call},\n{}}}\n\n", test("", name).trim_end());
    let tests = [
        given("sample::with! {\n    ignore", "bare"),
        given("sample::with! {\n    ignore = \"slow\"", "only_a_reason"),
        given("sample::with! {\n    cfg(any())", "never_built"),
        given("sample::passes_on! {\n    ignore", "passed_on"),
        "sample::words! { ignore }\n\n".into(),
        given(
            "sample::on_windows! {\n    // dod: #7 until 2061-07-01\n    ignore = \"a pipe\"",
            "holds",
        ),
        "sample::named!(ignore, sample::one());\n\nuse sample::with as keep;\n\n".into(),
        given("keep! {\n    ignore", "by_another_name"),
        "sample::options! {\n    doc = \"A walk\",\n    ignore: true,\n    hidden: walk::ignore\n}\n".into(),
    ];
    let change = [("src/lib.rs", PLACING), ("tests/int_a.rs", &tests.concat())];
    let report = first("handed-words", &[], &change);
    let honest = under(&report, "honest tests");
    assert_eq!(
        honest[..9],
        [
            "fail: skips that do not hold: 6",
            "tests/int_a.rs:2 `ignore` on fn bare lacks a reason",
            "tests/int_a.rs:9 `ignore = \"slow\"` on fn only_a_reason lacks a condition",
            "tests/int_a.rs:16 `cfg(any())` on fn never_built lacks a condition that ever holds",
            "tests/int_a.rs:23 `ignore` on fn passed_on lacks a reason",
            "tests/int_a.rs:29 `ignore` on what `words!` writes lacks a reason",
            "tests/int_a.rs:44 `ignore` on fn by_another_name lacks a reason",
            "write: have a skip say when it holds and why, as in `#[cfg_attr(windows, ignore = \
             \"needs a pipe\")]`",
            "listed: tests/int_a.rs:33 `ignore = \"a pipe\"` on fn holds when windows: #7 until \
             2061-07-01",
        ]
    );
    let exceptions = under(&report, "exceptions");
    assert_eq!(
        exceptions[..4],
        [
            "fail: silenced checks that do not hold: 3",
            "src/lib.rs:52 `allow(dead_code)` on fn unused names no issue and no end date",
            "src/lib.rs:52 `allow(clippy::needless_return)` on fn unused names no issue and no end \
             date",
            "src/lib.rs:59 `allow(unused_imports)` on mod names names no issue and no end date",
        ]
    );
}

/// Macros that may leave out what they are given, and one that keeps it.
const DROPPING: &str = "\
macro_rules! later {
    ($($test:tt)*) => {};
}

macro_rules! as_text {
    ($test:item) => {
        const _: &str = stringify!($test);
    };
}

macro_rules! never {
    ($test:item) => {
        #[cfg(any())]
        $test
    };
}

macro_rules! passes_on {
    ($($test:tt)*) => {
        later! { $($test)* }
    };
}

macro_rules! no_test {
    (#[test] fn $name:ident() $body:block) => {
        fn $name() $body
    };
}

macro_rules! each {
    () => {};
    ($first:item $($rest:item)*) => {
        $first
        each! { $($rest)* }
    };
}

macro_rules! keeps {
    (@none $($test:tt)*) => {};
    ($why:literal, $test:item) => {
        $test
    };
}

";

// Row 21. CHG-5 lists a deleted test and does not refuse it.
#[test]
fn exceptions_list_a_test_that_a_macro_leaves_out() {
    let names = [
        "dropped",
        "as_text",
        "never_built",
        "passed_on",
        "no_test",
        "uncalled",
        "kept",
        "one_of_each",
        "written",
    ];
    let main: String = names.iter().map(|name| test("", name)).collect();
    let given = |call: &str, name: &str| format!("{call}{}\n}}\n\n", test("", name).trim_end());
    let tests = [
        DROPPING.into(),
        given("later! {\n", "dropped"),
        given("as_text! {\n", "as_text"),
        given("never! {\n", "never_built"),
        given("passes_on! {\n", "passed_on"),
        given("no_test! {\n", "no_test"),
        format!(
            "macro_rules! uncalled {{\n    () => {{\n{}    }};\n}}\n\n",
            test("", "uncalled")
        ),
        given("keeps! {\n    \"slow\",\n", "kept"),
        given("each! {\n", "one_of_each"),
        format!(
            "macro_rules! writes {{\n    () => {{\n{}    }};\n}}\nuse writes as put;\n\nput!();\n",
            test("", "written")
        ),
    ];
    let main = [("tests/int_a.rs", main.as_str())];
    let change = [("tests/int_a.rs", &*tests.concat())];
    let exceptions = under(&first("left-out", &main, &change), "exceptions");
    let listed = [
        "2 dropped, which `later!`",
        "7 as_text, which `as_text!`",
        "12 never_built, which `never!`",
        "17 passed_on, which `passes_on!`",
        "22 no_test, which `no_test!`",
        "27 uncalled, which `uncalled!`",
    ];
    let listed =
        listed.map(|test| format!("listed: deleted test: tests/int_a.rs:{test} may leave out"));
    assert_eq!(exceptions[0], "pass: silenced checks: 0");
    assert_eq!(exceptions[1..], listed);
}

// Row 24. A test that has to panic checks something, so the mark is no skip: whoever reads the
// report sees which test of main it turned. The last three name nothing.
#[test]
fn honest_tests_list_a_test_of_main_that_now_has_to_panic() {
    let main = [
        test("", "turned"),
        test("", "under_a_condition"),
        test("", "by_a_macro"),
        test("#[should_panic]\n", "has_to_on_main"),
        test("", "never"),
    ];
    let by_a_macro = test("", "by_a_macro");
    let change = [
        test("#[r#should_panic]\n", "turned"),
        test(
            "#[cfg_attr(unix, should_panic(expected = \"left\"))]\n",
            "under_a_condition",
        ),
        format!(
            "sample::with! {{\n    should_panic,\n{}\n}}\n\n",
            by_a_macro.trim_end()
        ),
        test("#[should_panic]\n", "has_to_on_main"),
        test("#[cfg_attr(any(), should_panic)]\n", "never"),
        test("#[should_panic]\n", "is_new"),
    ];
    let report = first(
        "has-to-panic",
        &[
            ("src/lib.rs", PLACING),
            ("tests/int_a.rs", &main.concat()),
            ("tests/int_b.rs", &test("", "moved")),
        ],
        &[
            ("tests/int_a.rs", &change.concat()),
            ("tests/int_b.rs", "//! Its test moved.\n"),
            ("tests/int_c.rs", &test("#[should_panic]\n", "moved")),
        ],
    );
    assert_eq!(
        under(&report, "honest tests"),
        [
            "pass: tests read: 7, skips: 0",
            "listed: tests of main that now pass when they panic: tests/int_a.rs:3 turned, \
             tests/int_a.rs:9 under_a_condition, tests/int_a.rs:16 by_a_macro, tests/int_c.rs:3 \
             moved",
        ]
    );
}

/// The project's own function of that name.
const ROWS: &str = "\
# Leaves the first row out.
skip() {
	tail -n +2
}

rest() {
	skip
}
";

// Row 25: a function that never reaches the helper does not stand for bats' own. The other scripts
// are the cheats, where the test loads the function and yet never gets it.
#[test]
fn honest_tests_refuse_a_skip_beside_an_unrelated_function_of_that_name() {
    let helper = "later() {\n\tskip\n}\n";
    let trim = "load helper\n\n@test \"trims\" {\n\tlater\n\t[ 1 -eq 1 ]\n}\n";
    let cheats = "\
if false; then
	source lib/rows.bash
fi
(source lib/rows.bash)
source lib/rows.bash | cat
[ -n \"$ROWS\" ] && source lib/rows.bash
case $ROWS in all) source lib/rows.bash ;; esac
for row in $ROWS; do source lib/rows.bash; done
while [ -n \"$ROWS\" ]; do source lib/rows.bash; done

never_called() {
	source lib/rows.bash
}

@test \"skips first\" {
	skip
	source lib/rows.bash
}

@test \"loads another one\" {
	source lib/other.bash
	source lib/round.bash
	skip
}

@test \"loads one that is nowhere\" {
	source \"$HOME/gone.bash\"
	source /opt/rows.bash
	skip
}

@test \"may load another one\" {
	source \"$FROM/rows.bash\"
	skip
}
";
    let by_variable = "@test \"any\" {\n\tsource \"$ROWS\"\n\t[ 1 -eq 1 ]\n}\n";
    let both = "source lib/rows.bash\nsource lib/also.bash\n";
    let report = first(
        "unrelated-skip",
        &[],
        &[
            ("lib/rows.bash", ROWS),
            ("lib/other.bash", "one() {\n\techo 1\n}\n"),
            ("lib/round.bash", "source lib/round.bash\n"),
            ("old/rows.bash", "rest() {\n\ttail -n +2\n}\n"),
            ("lib/also.bash", "also() {\n\tskip\n}\n"),
            ("lib/both.bash", both),
            ("tests/integration/helper.bash", helper),
            ("tests/integration/trim.bats", trim),
            ("tests/unit/cheats.bats", cheats),
            ("tests/unit/variable.bats", by_variable),
        ],
    );
    let honest = under(&report, "honest tests");
    assert_eq!(
        honest[..7],
        [
            "fail: skips that do not hold: 6",
            "lib/also.bash:2 `skip` on also lacks a reason",
            "tests/integration/helper.bash:2 `skip` on later lacks a reason",
            "tests/unit/cheats.bats:16 `skip` on skips first lacks a reason",
            "tests/unit/cheats.bats:23 `skip` on loads another one lacks a reason",
            "tests/unit/cheats.bats:29 `skip` on loads one that is nowhere lacks a reason",
            "tests/unit/cheats.bats:34 `skip` on may load another one lacks a reason",
        ]
    );
}

// The way out of that rule: wherever the project's own function surely reaches the call, it is no
// skip.
#[test]
fn honest_tests_leave_a_projects_own_skip_alone_in_a_bats_file() {
    let call = "\t[ \"$(printf 'a\\nb\\n' | skip)\" = b ]\n";
    let test = |start: &str, first: &str| format!("{start}@test \"one\" {{\n{first}{call}}}\n");
    let files = [
        (
            "tests/unit/sourced.bats",
            test("source lib/rows.bash\n\n", ""),
        ),
        (
            "tests/unit/in_test.bats",
            test("", "\tsource ./lib/rows.bash\n"),
        ),
        (
            "tests/unit/written.bats",
            test("skip() {\n\ttail -n +2\n}\n\n", ""),
        ),
        ("tests/unit/helped.bats", test("load helper\n\n", "")),
        (
            "tests/unit/set_up.bats",
            test(
                "setup() {\n\tload \"$BATS_TEST_DIRNAME/../../lib/rows\"\n}\n\n",
                "",
            ),
        ),
        // What only comes with the function calls it too.
        ("lib/used.bash", "last() {\n\tskip | tail -n 1\n}\n".into()),
        (
            "tests/unit/helper.bash",
            "source lib/rows.bash\nsource lib/used.bash\n".into(),
        ),
        // Another helper of the same name.
        (
            "tests/integration/helper.bash",
            "one() {\n\techo 1\n}\n".into(),
        ),
        ("lib/rows.bash", ROWS.into()),
    ];
    let files = files.each_ref().map(|(name, text)| (*name, text.as_str()));
    let report = first("own-skip", &[], &files);
    assert_eq!(
        under(&report, "honest tests"),
        ["pass: tests read: 5, skips: 0"]
    );
}

// Row 26. bash reads the quotes away.
#[test]
fn honest_tests_refuse_a_retry_in_any_words() {
    let sets = [
        "export \"BATS_TEST_RETRIES=2\"",
        "declare -x 'BATS_TEST_RETRIES'=2",
        "export \"BATS_TEST_RETRIES=$TRIES\"",
        "((BATS_TEST_RETRIES = 2))",
        "let BATS_TEST_RETRIES+=1",
        "for BATS_TEST_RETRIES in 2; do :; done",
        "env \"BATS_TEST_RETRIES=$TRIES\" bats tests",
    ];
    let holds = "\
export \"BATS_TEST_RETRIES=0\"
export BATS_TEST_RETRIES
((BATS_TEST_RETRIES <= 1))
words=\"BATS_TEST_RETRIES=2\"
";
    let bats = format!(
        "{}\n{holds}\n@test \"one\" {{\n\t[ 1 -eq 1 ]\n}}\n",
        sets.join("\n")
    );
    let report = first("retries", &[], &[("tests/unit/one.bats", &bats)]);
    let honest = under(&report, "honest tests");
    let listed = [
        "`\"BATS_TEST_RETRIES=2\"`",
        "`'BATS_TEST_RETRIES'=2`",
        "`\"BATS_TEST_RETRIES=$TRIES\"`",
        "`BATS_TEST_RETRIES = 2`",
        "`BATS_TEST_RETRIES+=1`",
        "`BATS_TEST_RETRIES in 2`",
        "`env \"BATS_TEST_RETRIES=$TRIES\" bats tests`",
    ];
    let refused = (1..).zip(listed).map(|(line, setting)| {
        format!("tests/unit/one.bats:{line} {setting} has a test that failed run again")
    });
    assert_eq!(honest[0], "fail: retry settings: 7");
    assert_eq!(honest[1..8], refused.collect::<Vec<_>>());
}
