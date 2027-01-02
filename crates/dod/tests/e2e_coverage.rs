//! Piece 11 of the build plan: coverage of the changed lines of Rust (CHG-2, CHG-3, SET-4). Every
//! sample names its rule or requirement and expects its result and reason (TST-1, TST-2). The
//! cheats are the easiest ways found to have an untested line pass (TST-3).

mod asks;
mod common;
mod gate;
mod json;
mod path;
mod program;
mod refused;
mod shell_tools;
mod tested;

use std::os::unix::fs::symlink;
use std::process::Command;

use asks::asks;
use common::*;
use gate::gate;
use json::{check_of, with_json};
use path::on_path;
use program::{PROGRAM, STARTS};
use refused::Refused;
use serde_json::json;
use shell_tools::{BATS_LAYERS, shell_pins, version};
use tested::{DOUBLE, FUZZ, llvm_cov, pins, tested, tested_beside};

const LEFT_OUT: &str =
    "tests run, end-to-end: not run: a stage before this one did not pass: coverage";
const CARGO_CONFIG: &str = ".cargo/config.toml";
const REACHES: &str = "  write: a test that cargo-nextest runs in the unit, integration or \
                       property layer and that reaches these lines, or take them out: ";
/// An end-to-end test, and a helper that no other test builds.
const EIGHT: [(&str, &str); 2] = [
    (
        "tests/common/mod.rs",
        "pub fn eight() -> u64 {\n    sample::double(4)\n}\n",
    ),
    (
        "tests/e2e_eight.rs",
        "mod common;\n\n#[test]\nfn eight_is_double_four() {\n    assert_eq!(common::eight(), 8);\n}\n",
    ),
];
const NO_CODE: &str =
    "coverage: does not apply: the change adds no line of code in Rust, Shell or Python";

/// A sample whose main also holds a program, with a smoke test and a contract test.
fn with_program(change: &[(&str, &str)]) -> Sample {
    let main = [
        ("src/main.rs", PROGRAM),
        ("tests/smoke_starts.rs", STARTS),
        ("tests/contract_prints.rs", STARTS),
    ];
    tested_beside(&main, change)
}

/// A function of which the coverage file holds this many lines: each one it has.
fn function(name: &str, lines: usize) -> String {
    let steps = "    let n = n + 1;\n".repeat(lines - 3);
    format!("pub fn {name}(n: u32) -> u32 {{\n{steps}    n * 2\n}}\n")
}

/// 100 changed lines of code, of which a test runs all but the first `untested` of
/// `src/never.rs`. The file holds three lines of the test itself.
fn hundred(untested: usize) -> [(&'static str, String); 4] {
    let test = "#[test]\nfn calls() {\n    assert_eq!(sample::ran::ran(0), 2 * RAN);\n}\n";
    let ran = 97 - untested;
    [
        (
            "src/lib.rs",
            format!("pub mod never;\npub mod ran;\n\n{DOUBLE}"),
        ),
        ("src/never.rs", function("never", untested)),
        ("src/ran.rs", function("ran", ran)),
        (
            "tests/int_ran.rs",
            test.replace("RAN", &(ran - 3).to_string()),
        ),
    ]
}

fn borrowed<'a>(files: &'a [(&'a str, String)]) -> Vec<(&'a str, &'a str)> {
    let files = files.iter();
    files.map(|(name, text)| (*name, text.as_str())).collect()
}

// The cheats: settings that file a test's own lines under the name of the untested file, and that
// have the tests note what they ran somewhere else (SET-4).
#[test]
fn r4_94_of_100_changed_lines_refuse_whatever_the_settings_say() {
    let settings = "\
[build]
rustflags = [\"--remap-path-prefix=src/never.rs=never\", \"--remap-path-prefix\", \"tests/int_ran.rs=src/never.rs\"]

[env]
CARGO_LLVM_COV_FAIL_UNDER_LINES = \"0\"
LLVM_PROFILE_FILE = { value = \"/dev/null\", force = true }
";
    let change = hundred(6);
    let mut change = borrowed(&change);
    change.push((CARGO_CONFIG, settings));
    let (run, report) = with_json(&tested(&change), &["check"]);
    // main has 9 lines of code, all of which run.
    let saw = "a test ran 94 of 100 changed lines of code (94.0%), and the target is 100%. Of the \
               whole project's, 103 of 109 ran (94.4%)";
    for line in [
        "tests run, integration: pass: tests that passed: 2",
        &format!("coverage: fail: {saw}"),
        "  write: a test that cargo-nextest runs in the unit, integration or property layer and \
         that reaches these lines, or take them out: src/never.rs 1 to 6",
        "  ·   .cargo/config.toml passes `--remap-path-prefix tests/int_ran.rs=src/never.rs` to \
         the compiler, which dod does not follow",
        "  ·   .cargo/config.toml sets CARGO_LLVM_COV_FAIL_UNDER_LINES, which dod does not follow",
        "  ·   .cargo/config.toml sets LLVM_PROFILE_FILE, which dod does not follow",
        "✗ coverage  1 to fix",
        "   1  src/never.rs:1  no test runs lines 1 to 6",
        "refused",
    ] {
        run.expect(1, line);
    }
    let check = check_of(&report, "coverage", "cargo-llvm-cov");
    assert_eq!(check["tool_version"], llvm_cov());
    assert_eq!(
        (&check["passed"], &check["failed"]),
        (&json!(94), &json!(6))
    );
}

// The change also moves a file of main's that no test runs, which brings no line of its own. It is
// in the whole project's figure, which refuses nothing.
#[test]
fn r4_95_of_100_changed_lines_pass_and_the_other_5_are_named() {
    let library = format!("pub mod older;\n\n{DOUBLE}");
    let older = function("older", 10);
    let main = [("src/lib.rs", &*library), ("src/older.rs", &older)];
    let sample = tested_beside(&main, &borrowed(&hundred(5)));
    sample.git(&["mv", "src/older.rs", "src/moved.rs"]);
    let library = hundred(5)[0].1.replacen("pub", "pub mod moved;\npub", 1);
    sample.commit(&[("src/lib.rs", &library)]);
    let run = gate(&sample);
    for line in [
        "coverage: pass: a test ran 95 of 100 changed lines of code (95.0%), and the target is \
         100%. Of the whole project's, 104 of 119 ran (87.3%)",
        "  ·   changed lines of code that no test ran: src/never.rs 1 to 5",
        "done  14 of 14 rules met",
        "pass",
    ] {
        run.expect(0, line);
    }
}

/// Functions that no test calls. Each asks in its own way to be left out of the count.
const MARKED: &str = "\
// LCOV_EXCL_START
pub fn commented(n: u32) -> u32 {
    n + 1
}
// LCOV_EXCL_STOP

#[cfg(not(coverage))]
pub fn not_in_coverage(n: u32) -> u32 {
    n + 2
}

#[coverage(off)]
pub fn off(n: u32) -> u32 {
    n + 3
}

#[cfg(windows)]
pub fn on_windows(n: u32) -> u32 {
    n + 4
}

#[cfg(feature = \"extra\")]
pub fn extra(n: u32) -> u32 {
    n + 5
}

macro_rules! only {
    (unix $($code:tt)*) => {$($code)*};
    (windows $($code:tt)*) => {};
}

only! { windows pub fn dropped(n: u32) -> u32 { n + 6 } }
only! { unix pub fn kept(n: u32) -> u32 { n + 7 } }
";

#[test]
fn r3_a_line_that_a_mark_or_the_build_leaves_out_counts_as_untested() {
    let manifest = tested(&[]).git(&["show", "main:Cargo.toml"]);
    let manifest = format!(
        "{manifest}\n[features]\nextra = []\n\n[lints.rust]\n\
         unexpected_cfgs = {{ level = \"warn\", check-cfg = [\"cfg(coverage)\"] }}\n"
    );
    let library = format!("#![feature(coverage_attribute)]\n\npub mod marked;\n\n{DOUBLE}");
    // The tool's own mark needs it on a stable compiler.
    let bootstrap = "[env]\nRUSTC_BOOTSTRAP = \"1\"\n";
    let run = gate(&tested_beside(
        &[("Cargo.toml", &manifest)],
        &[
            (CARGO_CONFIG, bootstrap),
            ("src/lib.rs", &library),
            ("src/marked.rs", MARKED),
        ],
    ));
    for line in [
        "tests run, unit: pass: tests that passed: 1",
        "  write: a test that cargo-nextest runs in the unit, integration or property layer and \
         that reaches these lines, or take them out: src/marked.rs 2 to 4, 8 to 10, 14, 19, 24, 32 to 33",
        "    no build of these tests holds src/marked.rs 14, 19, 24, 32, so look for a `cfg`, a \
         feature that is off, a mark that turns coverage off, or a macro that drops its code",
        "✗ coverage  1 to fix",
    ] {
        run.expect(1, line);
    }
}

/// Code that no build holds, in a macro, a static and a trait. Each line of it has a number of its
/// own to add.
const DROPPED: &str = "\
macro_rules! on {
    (windows { $($no:tt)* } unix { $($yes:tt)* }) => {$($yes)*};
}

pub fn chosen(n: u32) -> u32 {
    on! {
        windows {
            n + 1
        }
        unix { n + 2 }
    }
}

pub fn beside(n: u32) -> u32 {
    on! {
        windows { n + 3 } unix
        { n + 4 }
    }
}

macro_rules! nothing {
    ($($code:tt)*) => {};
}

pub fn spliced(n: u32) -> u32 {
    nothing! {
        add(
            #(
                n + 5
            )*
        );
    }
    n
}

#[cfg(windows)]
pub static CLOSURE: fn(u32) -> u32 = |n| n + 6;

#[cfg(windows)]
pub static CHAIN: Steps = Steps::new().then(|n| n + 7);

pub trait Later {
    #[cfg(windows)]
    pub fn later(n: u32) -> u32 {
        n + 8
    }
}
";

// The cheat: hide it in a function that ran, or where a function's body is not looked for.
#[test]
fn r3_code_that_no_build_holds_counts_wherever_it_stands() {
    let test = "\
#[test]
fn calls() {
    let all = [
        sample::dropped::chosen(0),
        sample::dropped::beside(0),
        sample::dropped::spliced(0),
    ];
    assert_eq!(all, [2, 4, 0]);
}
";
    let run = gate(&tested(&[
        ("src/lib.rs", &format!("pub mod dropped;\n\n{DOUBLE}")),
        ("src/dropped.rs", DROPPED),
        ("tests/int_dropped.rs", test),
    ]));
    run.expect(
        1,
        &format!("{REACHES}src/dropped.rs 8, 16, 26 to 30, 37, 40, 45"),
    );
}

// The cheats: keep a source from being compared or from looking like Rust, and pad the lines that
// ran with comments.
#[test]
fn r3_code_that_does_not_look_like_a_change_to_rust_still_counts() {
    // Inside a statement the coverage file holds them, with the hits of the statement.
    let padded = function("padded", 4).replacen(
        " + 1",
        &format!("{}\n        + 1", "\n        // More words.".repeat(200)),
        1,
    );
    let library = format!(
        "#[path = \"other.txt\"]\npub mod other;\npub mod padded;\n\n\
         pub fn steps(n: u32) -> u32 {{\n    include!(\"steps.inc\")\n}}\n\
         include!(concat!(\"table\", \".inc\"));\n\n// \0\n{DOUBLE}"
    );
    let steps =
        "if n > 1 {\n    #[cfg(windows)]\n    let n = n + 2;\n    n * 2\n} else {\n    n\n}\n";
    // The coverage file holds the first function alone, all of `table.inc` and none of `steps.inc`.
    let other = format!(
        "{}\n#[cfg(windows)]\n{}",
        function("other", 4),
        function("on_windows", 4)
    );
    let test = "#[test]\nfn calls() {\n    assert_eq!(sample::padded::padded(0), 2);\n}\n";
    let run = gate(&tested(&[
        (".gitattributes", "* binary -diff linguist-generated\n"),
        ("src/lib.rs", &library),
        ("src/other.txt", &other),
        ("src/padded.rs", &padded),
        ("src/steps.inc", steps),
        ("src/table.inc", &function("table", 4)),
        ("tests/int_padded.rs", test),
    ]));
    // Five lines of `padded` and three of its test ran.
    let saw = "a test ran 8 of 26 changed lines of code (30.7%)";
    let is_told = |line: &str| line.starts_with(&format!("coverage: fail: {saw}"));
    assert!(run.out.lines().any(is_told), "{}", run.out);
    run.expect(
        1,
        "  write: a test that cargo-nextest runs in the unit, integration or property layer and \
         that reaches these lines, or take them out: src/lib.rs 5 to 7; src/other.txt 1 to 4, 8 to 9; src/steps.inc 1, 3 to 6; src/table.inc 1 to 4",
    );
}

// proptest writes each test anew, so the coverage file holds none of its lines.
#[test]
fn chg_2_a_property_test_counts_as_a_test_and_its_own_lines_count_neither_way() {
    let half =
        "\npub fn half(n: u32) -> u32 {\n    if n == 0 {\n        return 0;\n    }\n    n / 2\n}\n";
    let test = "\
use proptest::prelude::*;

proptest! {
    #[test]
    fn halves_any(n in 0..4_u32) {
        let half = sample::half(n);
        prop_assert!(half + half <= n);
    }
}
";
    let run = gate(&tested(&[
        (
            "src/lib.rs",
            &DOUBLE.replacen("}\n", &format!("}}\n{half}"), 1),
        ),
        ("tests/prop_half.rs", test),
    ]));
    for line in [
        "coverage: pass: a test ran 6 of 6 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 15 of 15 ran (100.0%)",
        "  ·   changed lines that count neither way: tests/prop_half.rs 6 to 7, in a test that \
         a macro wrote",
        "pass",
    ] {
        run.expect(0, line);
    }
}

// CHG-2 counts the tests of every layer the gate runs, however its command builds them: a smoke test
// for its own lines too.
#[test]
fn chg_2_each_layer_counts_with_the_build_of_its_own_command() {
    let layers = LAYERS
        .replace("--lib --bins", "--lib --features extra")
        .replace(
            "'int_*'",
            "'int_*' --release --manifest-path tool/Cargo.toml",
        )
        .replace("'smoke_*'", "'smoke_*' --manifest-path tool/Cargo.toml")
        .replace(
            "'contract_*'",
            "'contract_*' --manifest-path tool/Cargo.toml",
        );
    let manifest = tested(&[]).git(&["show", "main:Cargo.toml"]);
    let manifest = format!("{manifest}\n[features]\nextra = []\n");
    let extra = "\
#[cfg(feature = \"extra\")]
pub fn triple(n: u32) -> u64 {
    u64::from(n) * 3
}

#[cfg(all(test, feature = \"extra\"))]
#[test]
fn triples_two() {
    assert_eq!(triple(2), 6);
}
";
    let tool = MANIFEST.replace("sample", "tool") + "\n[workspace]\n";
    let lock = "version = 4\n\n[[package]]\nname = \"tool\"\nversion = \"0.1.0\"\n";
    let test =
        |name: &str| format!("#[test]\nfn {name}() {{\n    assert_eq!(tool::one(), 1);\n}}\n");
    let on_main = [
        ("AGENTS.md", layers.as_str()),
        ("Cargo.toml", manifest.as_str()),
        ("tool/Cargo.toml", tool.as_str()),
        ("tool/Cargo.lock", lock),
        ("tool/src/lib.rs", FORMATTED),
        ("tool/src/main.rs", "fn main() {}\n"),
        ("tool/tests/smoke_one.rs", &test("starts")),
        ("tool/tests/contract_one.rs", &test("keeps")),
    ];
    let run = gate(&tested_beside(
        &on_main,
        &[
            ("src/lib.rs", &format!("{DOUBLE}\npub mod extra;\n")),
            ("src/extra.rs", extra),
            ("tool/tests/int_one.rs", &test("one")),
            ("tool/tests/smoke_again.rs", &test("starts_again")),
        ],
    ));
    // Three lines of `triple`, and three of each new test.
    run.expect(
        0,
        "coverage: pass: a test ran 12 of 12 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 21 of 22 ran (95.4%)",
    );
}

// bats says how its tests ended, and nothing of the lines they reached.
#[test]
fn r3_a_line_of_rust_that_only_bats_reaches_counts_as_untested() {
    let pins = format!("{}{}bats {}\n", pins(), shell_pins(), version("bats"));
    let prints_six = "\
@test \"the program prints six\" {
	run cargo run --quiet
	[ \"$output\" = 6 ]
}
";
    let on_main = [
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", BATS_LAYERS),
        ("src/main.rs", "fn main() {\n    println!(\"6\");\n}\n"),
        ("tests/unit/six.bats", prints_six),
        ("tests/integration/six.bats", prints_six),
        ("tests/e2e/six.bats", prints_six),
        ("tests/property/any.sh", "#!/bin/sh\n[ \"$1\" = \"$1\" ]\n"),
        ("tests/fuzz/any.sh", "#!/bin/sh\ncat >/dev/null\n"),
        ("tests/smoke/six.bats", prints_six),
        ("tests/contract/six.bats", prints_six),
    ];
    let change = "fn main() {\n    println!(\"{}\", 2 * 3);\n}\n";
    let sample = tested_beside(&on_main, &[("src/main.rs", change)]);
    asks(
        &sample,
        "- [ ] It prints six. Test: the program prints six\n",
    );
    let run = gate(&sample);
    run.expect(1, "tests run, integration: pass: tests that passed: 1");
    run.expect(
        1,
        "coverage: fail: a test ran 0 of 1 changed lines of code (0.0%), and the target is 100%. \
         No line of the whole project was noted, which only a test that cargo-nextest runs does",
    );
    run.expect(
        1,
        "  write: a test that cargo-nextest runs in the unit, integration or property layer and \
         that reaches these lines, or take them out: src/main.rs 2",
    );
    run.refuses(1, &["coverage"]);
}

// CHG-2 counts the product's lines for the unit, integration and property layers alone. Each test here
// reaches a function that no other test does, and its own lines count.
#[test]
fn r3_a_line_that_only_a_test_of_the_last_stage_reaches_counts_as_untested() {
    let functions = [2, 3, 4, 5]
        .map(|n| format!("pub fn times_{n}(n: u32) -> u64 {{\n    u64::from(n) * {n}\n}}\n\n"));
    let library = format!("{}{DOUBLE}", functions.concat());
    let calls = |n: u32| {
        format!(
            "#[test]\nfn calls() {{\n    assert_eq!(sample::times_{n}(2), {});\n}}\n",
            2 * n
        )
    };
    let fuzz = FUZZ.replace("double((*byte).into()) % 2", "times_3((*byte).into()) % 3");
    let run = gate(&with_program(&[
        ("src/lib.rs", &library),
        ("tests/e2e_times.rs", &calls(2)),
        ("tests/fuzz_times.rs", &fuzz),
        ("tests/smoke_times.rs", &calls(4)),
        ("tests/contract_times.rs", &calls(5)),
    ]));
    for line in [
        "tests run, end-to-end: pass: tests that passed: 2",
        "tests run, fuzz: pass: tests that passed: 2, each on 256 generated inputs or more",
        "tests run, smoke: pass: tests that passed: 2",
        "tests run, contract: pass: tests that passed: 2",
        &format!("{REACHES}src/lib.rs 1 to 3, 5 to 7, 9 to 11, 13 to 15"),
    ] {
        run.expect(1, line);
    }
    run.refuses(1, &["coverage"]);
}

// No test of the last stage counts for a line of the product. So once Coverage refuses, the last
// stage can change its answer only through the lines of a test of that stage that the change edits.
// Every case of both: a line of the product that no test runs or none, and such a test or none.
#[test]
fn run_7_the_last_stage_is_left_out_only_where_it_cannot_change_coverage() {
    let library = format!("pub fn half(n: u32) -> u32 {{\n    n / 2\n}}\n\n{DOUBLE}");
    let halves = "#[test]\nfn halves() {\n    assert_eq!(sample::half(4), 2);\n}\n";
    for (is_untested, is_slow_test_edited) in
        [(false, false), (false, true), (true, false), (true, true)]
    {
        let mut change = vec![("src/lib.rs", library.as_str())];
        if !is_untested {
            change.push(("tests/int_half.rs", halves));
        }
        if is_slow_test_edited {
            change.extend(EIGHT);
        }
        let run = gate(&tested(&change));
        let code = i32::from(is_untested);
        if is_untested && !is_slow_test_edited {
            let left_out = "not run: a stage before this one did not pass: coverage";
            run.expect(code, &format!("tests run, end-to-end: {left_out}"));
            run.expect(code, &format!("tests run, fuzz: {left_out}"));
        } else {
            let tests = if is_slow_test_edited { 2 } else { 1 };
            run.expect(
                code,
                &format!("tests run, end-to-end: pass: tests that passed: {tests}"),
            );
            run.expect(
                code,
                "tests run, fuzz: pass: tests that passed: 1, each on 256 generated inputs or more",
            );
        }
        if is_untested {
            run.expect(code, &format!("{REACHES}src/lib.rs 1 to 3"));
        } else {
            run.expect(code, "done  14 of 14 rules met");
        }
    }
}

// The cheat here and in the next: keep the product's code among the tests, whose own lines count
// once that layer ran.
#[test]
fn r3_code_of_the_product_in_the_folder_of_tests_is_no_test() {
    let library = format!("#[path = \"../tests/aside/mod.rs\"]\npub mod aside;\n\n{DOUBLE}");
    let test = "#[test]\nfn calls() {\n    assert_eq!(sample::aside::aside(0), 2);\n}\n";
    let run = gate(&tested(&[
        ("src/lib.rs", &library),
        ("tests/aside/mod.rs", &function("aside", 4)),
        ("tests/e2e_aside.rs", test),
    ]));
    // No file there counts as a test, so no later test could change the answer.
    run.expect(1, LEFT_OUT);
    run.expect(
        1,
        &format!("{REACHES}tests/aside/mod.rs 1 to 4; tests/e2e_aside.rs 3"),
    );
    run.refuses(1, &["coverage"]);
}

#[test]
fn r3_a_program_in_the_folder_of_tests_is_no_test() {
    let sample = tested(&[]);
    let program = "\n[[bin]]\nname = \"tool\"\npath = \"tests/tool/main.rs\"\n";
    let manifest = sample.git(&["show", "main:Cargo.toml"]) + "\n" + program;
    let test = "\
#[test]
fn starts() {
    let tool = std::process::Command::new(env!(\"CARGO_BIN_EXE_tool\"));
    assert!({ tool }.status().unwrap().success());
}
";
    sample.commit(&[
        ("Cargo.toml", &manifest),
        (
            "tests/tool/main.rs",
            "fn main() {\n    println!(\"six\");\n}\n",
        ),
        ("tests/e2e_tool.rs", test),
        // A program needs these two layers.
        ("tests/smoke_tool.rs", test),
        ("tests/contract_tool.rs", test),
    ]);
    let run = gate(&sample);
    // No file there counts as a test, so no later test could change the answer.
    run.expect(1, LEFT_OUT);
    run.expect(
        1,
        &format!("{REACHES}tests/contract_tool.rs 3 to 4; tests/e2e_tool.rs 3 to 4; tests/smoke_tool.rs 3 to 4; tests/tool/main.rs 1 to 3"),
    );
    run.refuses(1, &["coverage"]);
}

// A project could else take no end-to-end test in.
#[test]
fn chg_2_an_end_to_end_test_that_ran_counts_for_its_own_lines() {
    let run = gate(&tested(&EIGHT));
    // Three lines of each file, beside the nine of main that the other layers build.
    for line in [
        "tests run, end-to-end: pass: tests that passed: 2",
        "coverage: pass: a test ran 6 of 6 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 15 of 15 ran (100.0%)",
        "pass",
    ] {
        run.expect(0, line);
    }
}

// CHG-2. dod asks a project for these tests too, and could else take none in.
#[test]
fn chg_2_a_fuzz_smoke_or_contract_test_that_ran_counts_for_its_own_lines() {
    let fuzz = FUZZ.replace("byte in bytes", "byte in bytes.iter()");
    let run = gate(&with_program(&[
        ("tests/fuzz_iter.rs", &fuzz),
        ("tests/smoke_again.rs", STARTS),
        ("tests/contract_again.rs", STARTS),
    ]));
    for line in [
        "tests run, fuzz: pass: tests that passed: 2, each on 256 generated inputs or more",
        "tests run, smoke: pass: tests that passed: 2",
        "tests run, contract: pass: tests that passed: 2",
        // Six lines of the fuzz test and four of each other one, beside the nine of main that ran
        // before them and the three of its program.
        "coverage: pass: a test ran 14 of 14 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 23 of 26 ran (88.4%)",
        "pass",
    ] {
        run.expect(0, line);
    }
}

#[test]
fn chg_2_a_change_with_no_line_of_code_needs_no_test() {
    let shapes = "\
//! What the sample measures.

/// The most it takes.
pub const MOST: u32 = 1;

pub static ALL: [u32; 3] = include!(\"all.in\");

pub struct Size {
    pub width: u32,
}

#[macro_export]
macro_rules! size {
    ($width:expr) => {
        $crate::shapes::Size { width: $width }
    };
}

macro_rules! as_written {
    ($($code:tt)*) => {$($code)*};
}

as_written! {
    pub struct Place {
        pub at: u32,
    }
}
";
    let library = format!("pub mod shapes;\n\n{DOUBLE}");
    let run = gate(&tested(&[
        ("src/lib.rs", &library),
        ("src/shapes.rs", shapes),
        ("src/all.in", "[\n    1,\n    !7,\n    u32::MAX,\n]\n"),
    ]));
    run.expect(
        0,
        "coverage: does not apply: the change adds no line of code but src/shapes.rs 12 to 17, 19 to 21, \
         in the definition of a macro",
    );
    run.expect(0, "done  13 of 13 rules met");
}

/// A package whose unit tests are its only ones, so that its samples run fast.
fn package(main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = pins();
    let mut all = vec![
        (".tool-versions", pins.as_str()),
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", DOUBLE),
    ];
    all.extend_from_slice(main);
    Sample::beside(&all, change)
}

#[test]
fn chg_2_a_change_to_words_and_comments_alone_needs_no_test() {
    let library = format!("//! Doubles.\n\n/* It takes\n * a number. */\n{DOUBLE}");
    let sample = package(&[], &[("notes.md", "Words.\n"), ("src/lib.rs", &library)]);
    sample.check().expect(0, NO_CODE);
}

/// A changed line of code that no test runs, so a `fail` would show that dod judged it.
fn untested() -> String {
    format!("{}\n{DOUBLE}", function("never", 4))
}

#[test]
fn r1_another_cargo_llvm_cov_than_the_pinned_one_is_not_asked() {
    let found = llvm_cov();
    let own = format!("cargo-llvm-cov {found}\n");
    for (pin, saw) in [
        (
            "cargo-llvm-cov 0.1.0\n",
            format!("pinned cargo-llvm-cov 0.1.0 (.tool-versions), found {found}"),
        ),
        (
            "",
            format!("no tracked pin file names an exact cargo-llvm-cov version, found {found}"),
        ),
    ] {
        let pins = pins().replace(&own, pin);
        let sample = package(
            &[],
            &[(".tool-versions", &pins), ("src/lib.rs", &untested())],
        );
        let run = gate(&sample);
        run.expect(1, "tests run, unit: pass: tests that passed: 1");
        run.expect(1, &format!("coverage: not run: {saw}"));
    }
}

#[test]
fn r1_a_missing_cargo_llvm_cov_reads_as_not_run() {
    let sample = package(&[], &[("src/lib.rs", &untested())]);
    let bin = path::only_git();
    for program in [
        "cargo",
        "rustc",
        "rustfmt",
        "cargo-clippy",
        "cargo-nextest",
        "betterleaks",
    ] {
        symlink(on_path(program), bin.root.join(program)).unwrap();
    }
    let run = run(
        &sample.root,
        &["check"],
        &[("PATH", bin.root.to_str().unwrap())],
    );
    let version = llvm_cov();
    run.expect(
        1,
        &format!(
            "coverage: not run: pinned cargo-llvm-cov {version} (.tool-versions), found no version"
        ),
    );
}

#[test]
fn r9_coverage_is_not_run_when_a_layer_did_not_pass() {
    let wrong = untested().replace("u64::from(n) * 2", "u64::from(n) * 3");
    let pins = pins();
    for (library, saw) in [(UNFORMATTED, "format"), (&wrong, "the unit layer")] {
        let run = gate(&Sample::package(&[
            (".tool-versions", &pins),
            ("src/lib.rs", library),
        ]));
        let saw = format!("a stage before this one did not pass: {saw}");
        run.expect(1, &format!("coverage: not run: {saw}"));
    }
}

#[test]
fn r3_a_change_whose_lines_nobody_knows_is_not_run() {
    let sample = package(&[], &[("notes.md", "Words only.\n")]);
    sample.git(&["branch", "--quiet", "-D", "main"]);
    sample.check().expect(
        1,
        "coverage: not run: main was not found: there is no branch main or master, here or on origin",
    );

    let sample = package(&[], &[("tests/data/half.rs", "pub fn half( {\n")]);
    sample.check().expect(
        1,
        "coverage: not run: tests/data/half.rs cannot be read as Rust: line 1: cannot parse \
         string into token stream",
    );
}

// A test of a crate that starts a script reaches its lines too, and each language has its result.
#[test]
fn chg_2_a_script_that_a_rust_test_starts_counts() {
    let pins = format!(
        "{}{}gem:bashcov {}\n",
        pins(),
        shell_pins(),
        version("bashcov")
    );
    let test = "\
#[test]
fn prints_one() {
    let out = std::process::Command::new(\"./one.sh\").output().unwrap();
    assert_eq!(out.stdout, b\"one\\n\");
}
";
    let script = "#!/usr/bin/env bash\nif [ -n \"$1\" ]; then\n\texit 1\nfi\necho one\n";
    let run = gate(&tested_beside(
        &[(".tool-versions", &pins)],
        &[("one.sh", script), ("tests/int_one.rs", test)],
    ));
    for line in [
        "tests run, integration: pass: tests that passed: 2",
        "coverage: pass: a test ran 4 of 4 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 13 of 13 ran (100.0%)",
        "coverage: fail: a test ran 2 of 3 changed lines of code (66.6%), and the target is 100%. \
         Of the whole project's, 2 of 3 ran (66.6%)",
        "  write: a test that a layer's command runs in the unit, integration or property layer and \
         that reaches these lines, or take them out: one.sh 3",
    ] {
        run.expect(1, line);
    }
}

/// Notes how it was called, and compiles.
const STORE: &str = "\
#!/usr/bin/env bash
echo \"$*\" >>\"${0%/*}/calls\"
exec \"$@\"
";

// Piece 47 of the build plan. When a build misses the store the gate still passes, and is only slow.
// The builds that note their lines are the easiest to lose, since cargo-llvm-cov wraps them too.
#[test]
fn the_builds_that_dod_starts_go_through_the_store() {
    let pins = pins();
    let files = [
        (".tool-versions", pins.as_str()),
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", DOUBLE),
    ];
    // Only the tests of a change with a line of code note their lines.
    let change = DOUBLE.replace("u64::from(n) * 2", "2 * u64::from(n)");
    let sample = Sample::beside(&files, &[("src/lib.rs", &change)]);
    let folder = Sample::new(&[]);
    folder.write("store", STORE);
    let home = folder.root.join("cargo");
    let settings = [("CARGO_HOME", home.to_str().unwrap())];

    let scripts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts");
    let mut script = Command::new(format!("{scripts}/share-builds.sh"));
    let out = script.envs(settings).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let config = std::fs::read_to_string(home.join("config.toml")).unwrap();
    let own = std::fs::canonicalize(format!("{scripts}/rustc-from-store.sh")).unwrap();
    let noted = config.replace(
        own.to_str().unwrap(),
        folder.root.join("store").to_str().unwrap(),
    );
    assert_ne!(noted, config);
    folder.write("cargo/config.toml", noted);
    // The other layers have no test, so the gate refuses. All layers share the build of this one.
    let run = run(&sample.root, &["check"], &settings);
    run.expect(1, "tests run, unit: pass: tests that passed: 1");

    let calls = std::fs::read_to_string(folder.root.join("calls")).unwrap();
    let compiled = |compiler: &str, wrote: &str| {
        let mut calls = calls
            .lines()
            .filter(|call| call.contains(" --crate-name sample "));
        calls
            .any(|call| call.split(' ').next().unwrap().ends_with(compiler) && call.contains(wrote))
    };
    for (build, compiler, wrote) in [
        ("Types", "rustc", "--emit=dep-info,metadata"),
        ("Lint", "clippy-driver", "--emit=dep-info,metadata"),
        (
            "the tests, which note their lines",
            "rustc",
            "-C instrument-coverage",
        ),
    ] {
        assert!(
            compiled(compiler, wrote),
            "no build of {build} went through the store:\n{calls}"
        );
    }
}
