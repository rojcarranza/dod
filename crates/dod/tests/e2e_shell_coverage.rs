//! Piece 12 of the build plan: coverage of the changed lines of Shell (CHG-2, CHG-3, SET-4), on
//! Linux and on macOS alike. Every sample names its rule or requirement and expects its result and
//! reason (TST-1, TST-2). The cheats are the easiest ways found to have an untested line pass
//! (TST-3).

mod asks;
mod common;
mod gate;
mod json;
mod models;
mod path;
mod refused;
mod scripts;
mod shell_tools;

use std::fs::Permissions;
use std::os::unix::fs::{PermissionsExt, symlink};

use common::*;
use gate::gate;
use json::{check_of, with_json};
use path::on_path;
use refused::Refused;
use scripts::{IN_UNIT, UNIT, pins, scripts_beside};
use serde_json::json;
use shell_tools::version;

const REACHES: &str = "  write: a test that a layer's command runs in the unit, integration or \
                       property layer and that reaches these lines, or take them out: ";

/// An end-to-end test and its helper.
const STAYS: [(&str, &str); 2] = [
    (
        "tests/e2e/helper.bash",
        "trimmed() {\n\tbash trim.sh \"$1\"\n}\n",
    ),
    (
        "tests/e2e/stays.bats",
        "\
load helper

@test \"a text with no space stays as it is\" {
	run trimmed a
	[ \"$output\" = a ]
}
",
    ),
];

fn scripts(change: &[(&str, &str)]) -> Sample {
    scripts_beside(&[], change)
}

/// A function with this many lines of code, which are all but its first and its last.
fn function(name: &str, lines: usize) -> String {
    let steps = "\tn=$((n + 1))\n".repeat(lines - 2);
    format!("{name}() {{\n\tlocal n=$1\n{steps}\techo \"$n\"\n}}\n")
}

/// 100 changed lines of code, of which a test runs all but the `untested` of `lib/never.bash`.
/// Four are those of the test itself.
fn hundred(untested: usize) -> [(&'static str, String); 3] {
    let ran = 96 - untested;
    let test = format!(
        "source lib/ran.bash\n\n@test \"counts up\" {{\n\trun ran 0\n\t[ \"$status\" = 0 ]\n\
         \t[ \"$output\" = {} ]\n}}\n",
        ran - 2
    );
    [
        ("lib/never.bash", function("never", untested)),
        ("lib/ran.bash", function("ran", ran)),
        ("tests/unit/ran.bats", test),
    ]
}

fn borrowed<'a>(files: &'a [(&'a str, String)]) -> Vec<(&'a str, &'a str)> {
    let files = files.iter();
    files.map(|(name, text)| (*name, text.as_str())).collect()
}

// The cheat: settings of SimpleCov, in which bashcov counts, that leave the untested file out
// (SET-4).
#[test]
fn r4_94_of_100_changed_lines_refuse_whatever_the_settings_say() {
    let change = hundred(6);
    let mut change = borrowed(&change);
    change.push((
        ".simplecov",
        "SimpleCov.configure do\n  add_filter 'never'\n  minimum_coverage 0\nend\n",
    ));
    let (run, report) = with_json(&scripts(&change), &["check"]);
    // main has 19 lines of code, of which 13 run: a test of the last stage counts for none but its own
    // lines, and only where the change edits it.
    let saw = "a test ran 94 of 100 changed lines of code (94.0%), and the target is 100%. Of the \
               whole project's, 107 of 119 ran (89.9%)";
    for line in [
        "tests run, unit: pass: tests that passed: 2",
        &format!("coverage: fail: {saw}"),
        "  cause: under 95% refuses, and a line that no test ran counts as untested whatever mark it \
         carries. Only what Bash 4.3 or later runs counts as run",
        &format!("{REACHES}lib/never.bash 2 to 7"),
        "   1  lib/never.bash:2  no test runs lines 2 to 7",
        "refused",
    ] {
        run.expect(1, line);
    }
    run.refuses(1, &["coverage"]);
    let check = check_of(&report, "coverage", "bashcov");
    assert_eq!(
        (&check["language"], &check["tool_version"]),
        (&json!("Shell"), &json!(version("bashcov")))
    );
    assert_eq!(
        (&check["passed"], &check["failed"]),
        (&json!(94), &json!(6))
    );
}

// The change also moves a file of main's that no test runs, which brings no line of its own. It is
// in the whole project's figure, which refuses nothing. The shell that starts dod has settings for
// Bash and bashcov of its own, which say nothing about the project (RUN-3).
#[test]
fn r4_95_of_100_changed_lines_pass_and_the_other_5_are_named() {
    let older = function("older", 10);
    let main = [("lib/older.bash", &*older)];
    let sample = scripts_beside(&main, &borrowed(&hundred(5)));
    sample.git(&["mv", "lib/older.bash", "lib/moved.bash"]);
    sample.commit(&[]);
    let run = run(
        &sample.root,
        &["check"],
        &[
            ("BASH_ENV", "/dev/null"),
            ("PS4", "+"),
            ("RUBYOPT", "-rno-such-library"),
            ("SIMPLECOV_MERGE_TIMEOUT", "0"),
        ],
    );
    for line in [
        "coverage: pass: a test ran 95 of 100 changed lines of code (95.0%), and the target is \
         100%. Of the whole project's, 108 of 129 ran (83.7%)",
        "  ·   changed lines of code that no test ran: lib/never.bash 2 to 6",
        "pass",
    ] {
        run.expect(0, line);
    }
}

// The cheats: the coverage tool's own mark around an untested line, and code that the tests seem
// to run. The last file has Bash run texts of their own, whose lines it counts from about the line
// that the text stands on. So their commands have the numbers of lines that no test ran.
#[test]
fn r3_a_line_that_no_test_ran_counts_as_untested_whatever_seems_to_run_it() {
    let marked = "\
# :nocov:
marked() {
	echo marked # :nocov:
}
# :nocov:
echo read
[ $# -gt 0 ] || exit 0
echo after
";
    let elsewhere = "echo from\necho here\n";
    let for_sh = "#!/bin/sh\necho plain\n";
    let spills = format!(
        "eval \"$(printf ':\\n%.0s' {{1..20}})\"\n{}echo \"$(\n{})\"\n{}",
        function("never", 10),
        "\t:\n".repeat(10),
        function("later", 10),
    );
    let test = "\
@test \"looks like much\" {
	run bash lib/marked.bash
	[ \"$output\" = read ]
	run ./plain.sh
	[ \"$output\" = plain ]
	run bash lib/spills.bash
	[ \"$status\" = 0 ]
	cd \"$BATS_TEST_TMPDIR\"
	mkdir lib
	printf 'echo one\\necho two\\n' >lib/elsewhere.bash
	run bash lib/elsewhere.bash
	[ \"$status\" = 0 ]
}
";
    let run = gate(&scripts(&[
        ("lib/marked.bash", marked),
        ("lib/elsewhere.bash", elsewhere),
        ("lib/spills.bash", &spills),
        ("plain.sh", for_sh),
        ("tests/unit/much.bats", test),
    ]));
    for line in [
        "tests run, unit: pass: tests that passed: 2",
        &format!(
            "{REACHES}lib/elsewhere.bash 1 to 2; lib/marked.bash 3, 8; lib/spills.bash 3 to 12, 15 to 24, 27 to 36; plain.sh 2"
        ),
        "    Bash names no line that it runs in a `$(...)` of more than one command, or in one that \
         it may pass over, such as inside `${name:+...}`, so move this code into a function that the \
         `$(...)` calls: lib/spills.bash 15 to 24",
        "    no other shell than Bash says which lines it runs, so have the tests start these with \
         `bash`: plain.sh",
    ] {
        run.expect(1, line);
    }
    run.refuses(1, &["coverage"]);
}

// Each layer is the only one that reaches its script. The last one's own lines count too.
#[test]
fn chg_2_a_test_of_each_layer_counts_and_what_a_script_prints_stays_as_it_was() {
    let warn = "#!/usr/bin/env bash\necho out\necho \"$1\" >&2\n";
    let warns = "\
@test \"warns\" {
	run --separate-stderr ./warn.sh careful
	[ \"$output\" = out ]
	[ \"$stderr\" = careful ]
}
";
    let twice = "twice() {\n\tprintf '%s.' \"$1$1\"\n}\n";
    let doubles = "\
#!/usr/bin/env bash
# shellcheck source=lib/twice.bash
cd lib && source ./twice.bash
[ \"$(twice \"$1\")\" = \"$1$1.\" ]
";
    let run = gate(&scripts(&[
        ("lib/ran.bash", &function("ran", 5)),
        ("lib/twice.bash", twice),
        ("warn.sh", warn),
        ("tests/unit/ran.bats", &hundred(91)[2].1),
        (
            "tests/integration/warn.bats",
            &format!("bats_require_minimum_version 1.5.0\n\n{warns}"),
        ),
        ("tests/property/doubles.sh", doubles),
    ]));
    // 5, 1 and 2 of the scripts, and 4, 4 and 2 of the tests.
    run.expect(
        0,
        "coverage: pass: a test ran 18 of 18 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 31 of 37 ran (83.7%)",
    );
}

// A project could else take no end-to-end test in.
#[test]
fn chg_2_an_end_to_end_test_that_ran_counts_for_its_own_lines() {
    let run = gate(&scripts(&STAYS));
    // One line of the helper and three of the test. main has 19, of which 13 run before that layer.
    for line in [
        "tests run, end-to-end: pass: tests that passed: 2",
        "coverage: pass: a test ran 4 of 4 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 17 of 23 ran (73.9%)",
        "pass",
    ] {
        run.expect(0, line);
    }
}

// CHG-2. dod asks a project for these tests too, and could else take none in.
#[test]
fn chg_2_a_fuzz_smoke_or_contract_test_that_ran_counts_for_its_own_lines() {
    let quiet = "\
#!/usr/bin/env bash
said=$(bash trim.sh \"$(tr -d '\\0')\" 2>&1 >/dev/null)
[ -z \"$said\" ]
";
    let stays = "\
@test \"a text with no space stays as it is\" {
	run bash trim.sh a
	[ \"$output\" = a ]
}
";
    let run = gate(&scripts(&[
        ("tests/fuzz/quiet.sh", quiet),
        ("tests/smoke/stays.bats", stays),
        ("tests/contract/stays.bats", stays),
    ]));
    for line in [
        "tests run, fuzz: pass: tests that passed: 2, each on 256 generated inputs or more",
        "tests run, smoke: pass: tests that passed: 2",
        "tests run, contract: pass: tests that passed: 2",
        // Two lines of each. main has 19, of which 13 run before that stage.
        "coverage: pass: a test ran 6 of 6 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 19 of 25 ran (76.0%)",
        "pass",
    ] {
        run.expect(0, line);
    }
}

// CHG-2 counts the product's lines for the unit, integration and property layers alone. Each test here
// reaches a script that no other test does, and its own lines count.
#[test]
fn chg_2_a_script_that_only_a_test_of_the_last_stage_reaches_counts_as_untested() {
    let script = "#!/usr/bin/env bash\nbash trim.sh \"$1\"\n";
    let starts = |name: &str| {
        format!("@test \"{name} starts\" {{\n\trun bash {name} a\n\t[ \"$output\" = a ]\n}}\n")
    };
    let run = gate(&scripts(&[
        ("end.sh", script),
        ("fuzzed.sh", script),
        ("smoked.sh", script),
        ("agreed.sh", script),
        ("tests/e2e/starts.bats", &starts("end.sh")),
        (
            "tests/fuzz/starts.sh",
            "#!/usr/bin/env bash\nbash fuzzed.sh \"$(tr -d '\\0')\" >/dev/null\n",
        ),
        ("tests/smoke/starts.bats", &starts("smoked.sh")),
        ("tests/contract/starts.bats", &starts("agreed.sh")),
    ]));
    for line in [
        "tests run, end-to-end: pass: tests that passed: 2",
        "tests run, fuzz: pass: tests that passed: 2, each on 256 generated inputs or more",
        "tests run, smoke: pass: tests that passed: 2",
        "tests run, contract: pass: tests that passed: 2",
        &format!("{REACHES}agreed.sh 2; end.sh 2; fuzzed.sh 2; smoked.sh 2"),
    ] {
        run.expect(1, line);
    }
    run.refuses(1, &["coverage"]);
}

// Bash 5.3, which Homebrew installs, names another line of such a command than the Bash of the
// runners' Linux.
#[test]
fn r3_a_command_over_several_lines_counts_the_same_on_each_system() {
    let long = "\
#!/usr/bin/env bash
names=(
	one
	two
)
text=$(
	printf '%s\\n' \"${names[@]}\" |
		sort
) || exit 1
printf '%s\\n' \"a
b\" \"$(
	echo c | sort
)\" || exit 1
if [[ $text == one &&
	-z $1 ]]; then
	echo \\
		never
fi
cat <<END
$text
END
";
    let test = "\
@test \"prints\" {
	run ./long.sh
	[ \"${lines[4]}\" = two ]
}
";
    let run = gate(&scripts(&[
        ("long.sh", long),
        ("tests/unit/long.bats", test),
    ]));
    // `names`, both lines that end in `exit`, the start of each command, and the test's two.
    run.expect(
        1,
        "coverage: fail: a test ran 9 of 11 changed lines of code (81.8%), and the target is 100%. \
         Of the whole project's, 22 of 30 ran (73.3%)",
    );
    run.expect(1, &format!("{REACHES}long.sh 16 to 17"));
}

// Bash starts nothing for a redirection alone.
#[test]
fn chg_2_a_change_with_no_line_of_code_needs_no_test() {
    let script = "#!/bin/sh\nif true; then\n\techo one\nfi\n";
    let more = script.replace("\techo", "\t# Says one.\n\n\techo") + ">one.log\n";
    let sample = Sample::beside(&[("run.sh", script)], &[("run.sh", &more)]);
    sample.check().expect(
        1,
        "coverage: does not apply: the change adds no line of code in Rust, Shell or Python",
    );
}

/// A changed line of code that no test runs, so a `fail` would show that dod judged it.
const UNTESTED: (&str, &str) = ("lib/never.bash", "never() {\n\techo never\n}\n");

#[test]
fn r1_another_bashcov_than_the_pinned_one_is_not_asked() {
    let found = version("bashcov");
    let own = format!("gem:bashcov {found}\n");
    for (pin, saw, write) in [
        (
            "gem:bashcov 3.3.0\n",
            format!("pinned bashcov 3.3.0 (.tool-versions), found {found}"),
            "install bashcov 3.3.0, and have it first on the search path".to_string(),
        ),
        (
            "",
            format!("no tracked pin file names an exact bashcov version, found {found}"),
            format!("`\"gem:bashcov\" = \"{found}\"` under `[tools]` in mise.toml, and commit it"),
        ),
    ] {
        let pins = pins().replace(&own, pin);
        let run = gate(&scripts(&[(".tool-versions", &pins), UNTESTED]));
        run.expect(1, "tests run, unit: pass: tests that passed: 1");
        run.expect(1, &format!("coverage: not run: {saw}"));
        run.expect(1, &format!("  write: {write}"));
    }
}

#[test]
fn r1_a_missing_bashcov_reads_as_not_run() {
    let bin = path::only_git();
    for program in ["bash", "betterleaks", "shellcheck", "shfmt"] {
        symlink(on_path(program), bin.root.join(program)).unwrap();
    }
    let run = run(
        &scripts(&[UNTESTED]).root,
        &["check"],
        &[("PATH", bin.root.to_str().unwrap())],
    );
    let version = version("bashcov");
    run.expect(
        1,
        &format!("coverage: not run: pinned bashcov {version} (.tool-versions), found no version"),
    );
}

// The Bash of macOS. It would write what it runs between what a test prints, and dod would read
// that no line ran.
#[test]
fn r1_a_bash_that_cannot_say_which_lines_ran_reads_as_not_run() {
    let bin = path::only_git();
    let bash = bin.root.join("bash");
    if cfg!(target_os = "macos") {
        symlink("/bin/bash", bash).unwrap();
    } else {
        // It answers dod so. The bats and the bashcov that mise installs start with a Bash too,
        // which is the one of this computer.
        let own = on_path("bash");
        let script = format!(
            "#!/bin/sh\ncase $* in\n*BASH_VERSINFO*) echo 3 2 ;;\n*) exec {} \"$@\" ;;\nesac\n",
            own.display()
        );
        std::fs::write(&bash, script).unwrap();
        std::fs::set_permissions(&bash, Permissions::from_mode(0o755)).unwrap();
    }
    for program in ["bashcov", "betterleaks", "shellcheck", "shfmt"] {
        symlink(on_path(program), bin.root.join(program)).unwrap();
    }
    let sample = scripts(&[UNTESTED]);
    let (github, rest) = (github(&sample.root), std::env::var("PATH").unwrap());
    let path = format!("{}:{}:{rest}", bin.root.display(), github.display());
    let run = run(&sample.root, &["check"], &[("PATH", &path)]);
    run.expect(
        1,
        "coverage: not run: the tests need Bash 4.3 or later to say which lines they run, found \
         Bash 3.2",
    );
}

#[test]
fn r9_coverage_is_not_run_when_the_tests_did_not_run_or_a_layer_did_not_pass() {
    // The Rust beside the scripts counts in the stage before bats too.
    let pins = format!("{}rust {}\n", pins(), installed());
    let beside =
        |library| Sample::package(&[(".tool-versions", &pins), ("src/lib.rs", library), UNTESTED]);
    let wrong = UNIT.replace("= 'a b'", "= a");
    let fails = "@test \"trims a letter\" {\n\t[ \"$(bash trim.sh a)\" = b ]\n}\n";
    for (run, saw) in [
        (
            beside(FORMATTED).check(),
            "`--static` asks for the first stage alone",
        ),
        (
            gate(&beside(UNFORMATTED)),
            "a stage before this one did not pass: format",
        ),
        (
            gate(&scripts(&[(IN_UNIT, &wrong)])),
            "a stage before this one did not pass: the unit layer",
        ),
        // Its own lines are the ones that wait for that layer.
        (
            gate(&scripts(&[("tests/e2e/fails.bats", fails)])),
            "a stage before this one did not pass: the end-to-end layer",
        ),
    ] {
        run.expect(run.code, &format!("coverage: not run: {saw}"));
    }
}

#[test]
fn r3_a_script_that_dod_cannot_read_is_not_run() {
    let run = scripts(&[("tests/data/half.bash", "half() {\n")]).check();
    run.expect(
        1,
        "coverage: not run: tests/data/half.bash cannot be read as Shell: \
         ./tests/data/half.bash:1:8: `{` must be followed by a statement list",
    );
}
