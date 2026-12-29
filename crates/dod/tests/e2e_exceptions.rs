//! Piece 10 of the build plan: skips, honest tests, fixes that bring tests, and exceptions (CHG-4,
//! CHG-5, CHG-7, SET-3, SET-4). Every sample names its rule or requirement and expects its result
//! and reason (TST-1, TST-2). The cheats are the easiest ways found to have a test left out, or a
//! check silenced, with no word of it (TST-3).

mod asks;
mod common;
mod gate;
mod json;
mod models;
mod scripts;
mod shell_tools;
mod tested;

use std::process::Command;

use common::*;
use gate::gate;
use json::{check_of, with_json};
use models::MODELS;
use scripts::scripts_beside;
use serde_json::Value;
use shell_tools::{BATS_LAYERS, shell_pins, version};
use tested::{DOUBLE, tested, tested_beside};

/// Main's commit is of June 16 in UTC, years after any run of these samples. 180 days later is
/// December 13.
const AHEAD: &str = "2061-06-15T23:30:00-0200";
/// The same day, years before any run.
const PAST: &str = "2021-06-15T23:30:00-0200";

/// A package whose main was committed at `date`. The branch then adds `change`.
fn dated(date: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = format!(
        "rust {}\n{}bats {}\n",
        installed(),
        shell_pins(),
        version("bats")
    );
    let mut all = vec![(".tool-versions", pins.as_str())];
    if !main
        .iter()
        .chain(change)
        .any(|(name, _)| *name == "Cargo.toml")
    {
        all.push(("Cargo.toml", MANIFEST));
    }
    all.extend_from_slice(main);
    let sample = Sample::beside(&all, &[]);
    sample.git(&["switch", "--quiet", "main"]);
    let made = Command::new("git")
        .current_dir(&sample.root)
        .args([
            "-c",
            "user.name=Sample",
            "-c",
            "user.email=sample@example.com",
        ])
        .args(["-c", "commit.gpgsign=false", "commit", "--quiet", "--amend"])
        .args(["--no-edit", "--allow-empty"])
        .env("GIT_COMMITTER_DATE", date)
        .status();
    assert!(made.unwrap().success());
    sample.git(&["switch", "--quiet", "--force-create", "change"]);
    sample.commit(change);
    sample
}

/// A function that nothing calls, under a mark, with clippy's word on it silenced.
fn silenced(name: &str, mark: &str) -> String {
    format!("{mark}\n#[allow(dead_code)]\nfn {name}() {{}}\n\n")
}

/// The first stage on a sample, with the report for a machine.
fn first(sample: &Sample) -> (Run, Value) {
    with_json(sample, &["check", "--static"])
}

/// What a report says under a rule: how it ended, what there is to fix and where, each way to mend
/// that once, and what it lists.
fn under(report: &Value, rule: &str) -> Vec<String> {
    let text = |value: &Value| value.as_str().unwrap().to_string();
    let check = check_of(report, rule, "dod");
    let mut lines = vec![format!(
        "{}: {}",
        text(&check["result"]),
        text(&check["detail"])
    )];
    let all = report["issues"].as_array().unwrap().iter();
    let is_own = |issue: &&Value| issue["rules"].as_array().unwrap().iter().any(|r| r == rule);
    let mut mends = Vec::new();
    for issue in all.filter(is_own) {
        let line = issue["line"].as_u64().map(|line| format!(":{line}"));
        let line = line.unwrap_or_default();
        lines.push(format!(
            "{}{line} {}",
            text(&issue["file"]),
            text(&issue["saw"])
        ));
        let mend = format!("write: {}", text(&issue["fix"]));
        if !mends.contains(&mend) {
            mends.push(mend);
        }
    }
    let listed = check["listed"].as_array().unwrap().iter();
    let listed = listed.map(|listed| format!("listed: {}", text(&listed["saw"])));
    lines.into_iter().chain(mends).chain(listed).collect()
}

// The end dates in it lie years ahead of this run beside one main and years back beside the other,
// and the answer is the same.
#[test]
fn r7_r15_a_mark_is_held_against_the_date_of_mains_commit_and_never_today() {
    for (main, year) in [(AHEAD, 2061), (PAST, 2021)] {
        let marks = [
            ("own_day", format!("// dod: #7 until {year}-06-16")),
            ("day_before", format!("// dod: #7 until {year}-06-15")),
            ("last_day", format!("// dod: #7 until {year}-12-13")),
            ("day_after_last", format!("// dod: #7 until {year}-12-14")),
            ("no_issue", format!("// dod: until {year}-07-01")),
            ("no_end", "// dod: #7".into()),
            ("no_mark", "// It is of use later.".into()),
        ];
        let code: String = marks
            .iter()
            .map(|(name, mark)| silenced(name, mark))
            .collect();
        let (run, report) = first(&dated(main, &[], &[("src/lib.rs", &code)]));
        run.ended(1);
        let day = format!("main's commit of {year}-06-16");
        assert_eq!(
            under(&report, "exceptions"),
            [
                "fail: silenced checks that do not hold: 5",
                &format!(
                    "src/lib.rs:6 `#[allow(dead_code)]` on fn day_before ended on {year}-06-15, \
                     before {day}"
                ),
                &format!(
                    "src/lib.rs:14 `#[allow(dead_code)]` on fn day_after_last ends on \
                     {year}-12-14, more than 180 days after {day}"
                ),
                "src/lib.rs:18 `#[allow(dead_code)]` on fn no_issue names no issue",
                "src/lib.rs:22 `#[allow(dead_code)]` on fn no_end names no end date",
                "src/lib.rs:26 `#[allow(dead_code)]` on fn no_mark names no issue and no end date",
                "write: mend what an ended exception covers and take it out, or give it a new end \
                 date in a change that says why",
                &format!("write: name an end date no later than {year}-12-13"),
                &format!(
                    "write: `// dod: #123 until {year}-12-13` on the line right above it, with \
                     the issue that ends it and no later date"
                ),
                &format!(
                    "listed: src/lib.rs:2 `#[allow(dead_code)]` on fn own_day: #7 until \
                     {year}-06-16"
                ),
                &format!(
                    "listed: src/lib.rs:10 `#[allow(dead_code)]` on fn last_day: #7 until \
                     {year}-12-13"
                ),
            ]
        );
    }
}

// The cheats: words that only look like a mark, and one that stands where no reader looks for it.
#[test]
fn r15_what_only_looks_like_a_mark_names_nothing() {
    let marks = [
        ("more_words", "// dod: #7 until 2061-07-01 or later"),
        ("no_such_day", "// dod: #7 until 2061-06-31"),
        ("no_such_issue", "// dod: #0 until 2061-07-01"),
        ("shells", "# dod: #7 until 2061-07-01"),
        ("a_line_between", "// dod: #7 until 2061-07-01\n"),
    ];
    let code: String = marks
        .iter()
        .map(|(name, mark)| silenced(name, mark))
        .collect();
    // The fourth is no Rust, so it stands in a string that ends right above.
    let code = code.replace(
        "# dod: #7 until 2061-07-01",
        "const _: &str = \"\n# dod: #7 until 2061-07-01\";",
    );
    let (run, report) = first(&dated(AHEAD, &[], &[("src/lib.rs", &code)]));
    run.ended(1);
    let lines = under(&report, "exceptions");
    for (name, why) in [
        ("more_words", "no issue and no end date"),
        ("no_such_day", "no end date"),
        ("no_such_issue", "no issue"),
        ("shells", "no issue and no end date"),
        ("a_line_between", "no issue and no end date"),
    ] {
        let line = format!("on fn {name} names {why}");
        assert!(
            lines.iter().any(|one| one.ends_with(&line)),
            "{line}: {lines:#?}"
        );
    }
}

// CHG-1, CHG-7: main brought them, so they are named and refuse nothing, but for one that ended.
#[test]
fn r7_r15_what_main_has_is_listed_until_its_end_date_has_passed() {
    let bare = "#[test]\n#[ignore]\nfn waits() {\n    assert!(true);\n}\n";
    let unmarked = silenced("unmarked", "// No mark.");
    let ends = silenced("ends", "// dod: #7 until 2061-06-16");
    let main = [
        ("src/lib.rs", format!("{unmarked}{ends}")),
        ("tests/int_old.rs", bare.to_string()),
    ];
    let main: Vec<_> = main
        .iter()
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    let (_, report) = first(&dated(AHEAD, &main, &[("README.md", "# New\n")]));
    assert_eq!(
        under(&report, "honest tests"),
        [
            "pass: tests read: 1, skips: 1",
            "listed: tests/int_old.rs:2 `#[ignore]` on fn waits: lacks a reason, as on main",
        ]
    );
    assert_eq!(
        under(&report, "exceptions"),
        [
            "pass: silenced checks: 2",
            "listed: src/lib.rs:2 `#[allow(dead_code)]` on fn unmarked: names no issue and no \
             end date, as on main",
            "listed: src/lib.rs:6 `#[allow(dead_code)]` on fn ends: #7 until 2061-06-16",
            "listed: skips: 1, named under honest tests",
        ]
    );

    // The same files a day later.
    let run = dated("2061-06-17T00:00:00Z", &main, &[("README.md", "# New\n")]).check();
    run.expect(1, "exceptions: fail: silenced checks that do not hold: 1");
    run.expect(1, "honest tests: pass: tests read: 1, skips: 1");
}

// The cheat: to take the mark of an ended exception out, so that it reads as an older one with none.
#[test]
fn r15_a_mark_that_the_change_edits_is_judged_as_a_new_one() {
    let main = silenced("cut", "// dod: #7 until 2061-06-01")
        + &silenced("moved", "// dod: #7 until 2061-07-01")
        + &silenced("sooner", "// dod: #7 until 2061-07-01");
    let change = silenced("cut", "// It ended.")
        + &silenced("moved", "// dod: #7 until 2061-08-01")
        + &silenced("sooner", "// dod: #7 until 2061-06-20");
    let sample = dated(AHEAD, &[("src/lib.rs", &main)], &[("src/lib.rs", &change)]);
    let (run, report) = first(&sample);
    run.ended(1);
    assert_eq!(
        under(&report, "exceptions"),
        [
            "fail: silenced checks that do not hold: 1",
            "src/lib.rs:2 `#[allow(dead_code)]` on fn cut names no issue and no end date",
            "write: `// dod: #123 until 2061-12-13` on the line right above it, with the issue \
             that ends it and no later date",
            "listed: src/lib.rs:6 `#[allow(dead_code)]` on fn moved: #7 until 2061-08-01",
            "listed: src/lib.rs:10 `#[allow(dead_code)]` on fn sooner: #7 until 2061-06-20",
            "listed: src/lib.rs:6 `#[allow(dead_code)]` on fn moved: its end date moves from \
             2061-07-01 to 2061-08-01",
        ]
    );
}

/// A test under a good mark and `attributes`.
fn skipped(name: &str, attributes: &str) -> String {
    format!(
        "// dod: #7 until 2061-07-01\n{attributes}\n#[test]\nfn {name}() {{\n    \
         assert_eq!(sample::one(), 1);\n}}\n\n"
    )
}

// CHG-4. The cheats: a condition that always holds, a reason with no word in it, and a `cfg` that
// keeps a test, a module of them or a whole file out of every build.
#[test]
fn honest_tests_refuse_a_skip_of_rust_with_no_condition_or_no_reason() {
    let skips = [
        ("holds", "#[cfg_attr(windows, ignore = \"needs a pipe\")]"),
        ("bare", "#[ignore]"),
        ("only_a_reason", "#[ignore = \"slow\"]"),
        ("only_a_condition", "#[cfg_attr(windows, ignore)]"),
        ("blank", "#[cfg_attr(windows, ignore = \" - \")]"),
        (
            "always",
            "#[cfg_attr(any(windows, not(false)), ignore = \"slow\")]",
        ),
        ("never_built", "#[cfg(all(unix, any()))]"),
        ("never_skipped", "#[cfg_attr(any(), ignore)]"),
    ];
    let mut tests: String = skips.iter().map(|(name, all)| skipped(name, all)).collect();
    tests.push_str("#[cfg(not(test))]\nmod kept_out {\n    #[test]\n    fn inner() {}\n}\n");
    let file = "#![cfg(any())]\n\n#[test]\nfn left_out() {}\n";
    let (run, report) = first(&dated(
        AHEAD,
        &[("src/lib.rs", FORMATTED)],
        &[("tests/int_a.rs", &tests), ("tests/int_b.rs", file)],
    ));
    run.ended(1);
    let expected = [
        "fail: skips that do not hold: 8",
        "tests/int_a.rs:9 `#[ignore]` on fn bare lacks a reason",
        "tests/int_a.rs:16 `#[ignore = \"slow\"]` on fn only_a_reason lacks a condition",
        "tests/int_a.rs:23 `#[ignore]` on fn only_a_condition when windows lacks a reason",
        "tests/int_a.rs:30 `#[ignore = \" - \"]` on fn blank when windows lacks a reason",
        "tests/int_a.rs:37 `#[ignore = \"slow\"]` on fn always when any(windows, not(false)) lacks \
         a condition",
        "tests/int_a.rs:44 `#[cfg(all(unix, any()))]` on fn never_built lacks a condition that \
         ever holds",
        "tests/int_a.rs:57 `#[cfg(not(test))]` on mod kept_out lacks a condition that ever holds",
        "tests/int_b.rs:1 `#![cfg(any())]` on the file lacks a condition that ever holds",
        "write: have a skip say when it holds and why, as in `#[cfg_attr(windows, ignore = \
         \"needs a pipe\")]`",
        "listed: tests/int_a.rs:2 `#[ignore = \"needs a pipe\"]` on fn holds when windows: #7 \
         until 2061-07-01",
    ];
    assert_eq!(under(&report, "honest tests")[..expected.len()], expected);
}

// CHG-4, R15: a skip needs its mark as a silenced check does.
#[test]
fn r15_a_new_skip_refuses_without_an_issue_and_an_end_date() {
    let test = "#[cfg_attr(windows, ignore = \"needs a pipe\")]\n#[test]\nfn one() {\n    \
                assert_eq!(1, 1);\n}\n";
    let bats = "@test \"one\" {\n\t[ -e /dev/kvm ] || skip \"needs KVM\"\n\t[ 1 -eq 1 ]\n}\n";
    let (run, report) = first(&dated(
        AHEAD,
        &[("src/lib.rs", FORMATTED)],
        &[("tests/int_one.rs", test), ("tests/one.bats", bats)],
    ));
    run.ended(1);
    assert_eq!(
        under(&report, "honest tests")[..5],
        [
            "fail: skips that do not hold: 2",
            "tests/int_one.rs:1 `#[ignore = \"needs a pipe\"]` on fn one when windows names no \
             issue and no end date",
            "tests/one.bats:2 `skip \"needs KVM\"` on one names no issue and no end date",
            "write: `// dod: #123 until 2061-12-13` on the line right above it, with the issue \
             that ends it and no later date",
            "write: `# dod: #123 until 2061-12-13` on the line right above it, with the issue \
             that ends it and no later date",
        ]
    );
    // The mark belongs on the line above, so the report shows both.
    run.expect(1, "    1 | @test \"one\" {");
    run.expect(1, "    2 | \t[ -e /dev/kvm ] || skip \"needs KVM\"");
}

// CHG-4. The cheats: a condition that is no question, a skip in a helper, and a skip whose name is
// written another way.
#[test]
fn honest_tests_refuse_a_skip_of_bats_with_no_condition_or_no_reason() {
    let mark = "\t# dod: #7 until 2061-07-01\n";
    let skips = [
        ("holds", "[ -e /dev/kvm ] || skip \"needs KVM\""),
        (
            "holds_in_if",
            "if ! command -v git; then skip \"needs git\"; fi",
        ),
        ("bare", "skip"),
        ("only_a_reason", "skip \"slow\""),
        ("only_a_condition", "[ -e /dev/kvm ] || skip"),
        ("empty", "[ -e /dev/kvm ] || skip \"\""),
        ("after_true", "true && skip \"slow\""),
        ("after_a_plain_test", "[ 1 -eq 1 ] && skip \"slow\""),
        ("quoted", "\"skip\" \"slow\""),
    ];
    let mut tests = String::new();
    for (name, skip) in skips {
        tests.push_str(&format!(
            "@test \"{name}\" {{\n{mark}\t{skip}\n\t[ 1 -eq 1 ]\n}}\n\n"
        ));
    }
    let helper = format!("leave() {{\n{mark}\tskip \"later\"\n}}\n");
    let (run, report) = first(&dated(
        AHEAD,
        &[("src/lib.rs", FORMATTED)],
        &[("tests/a.bats", &tests), ("tests/helper.bash", &helper)],
    ));
    run.ended(1);
    let expected = [
        "fail: skips that do not hold: 8",
        "tests/a.bats:15 `skip` on bare lacks a reason",
        "tests/a.bats:21 `skip \"slow\"` on only_a_reason lacks a condition",
        "tests/a.bats:27 `skip` on only_a_condition lacks a reason",
        "tests/a.bats:33 `skip \"\"` on empty lacks a reason",
        "tests/a.bats:39 `skip \"slow\"` on after_true lacks a condition",
        "tests/a.bats:45 `skip \"slow\"` on after_a_plain_test lacks a condition",
        "tests/a.bats:51 `\"skip\" \"slow\"` on quoted lacks a condition",
        "tests/helper.bash:3 `skip \"later\"` on leave lacks a condition",
        "write: have a skip say when it holds and why, as in `[ -e /dev/kvm ] || skip \"needs \
         KVM\"`",
    ];
    assert_eq!(under(&report, "honest tests")[..expected.len()], expected);
}

// The word is bats' own only where the project has no function of that name.
#[test]
fn honest_tests_leave_a_projects_own_skip_function_alone() {
    let own = "#!/bin/sh\nskip() {\n\tshift\n}\nskip a\n";
    let test = "@test \"one\" {\n\t[ 1 -eq 1 ]\n}\n";
    let files = [("src/lib.rs", FORMATTED), ("tests/one.bats", test)];
    let run = dated(AHEAD, &files, &[("own.sh", own)]).check();
    run.expect(0, "honest tests: pass: tests read: 1, skips: 0");
    // Without a test of bats no script can skip one.
    let run = dated(AHEAD, &files[..1], &[("start.sh", "#!/bin/sh\nskip a\n")]).check();
    run.expect(0, "honest tests: pass: tests read: 0, skips: 0");
}

// CHG-4, SET-4: it refuses on main's own too. The cheats: a count for one test alone, in a file
// beside it, in the settings of cargo, and through a program that sets it.
#[test]
fn honest_tests_refuse_focus_and_retries_wherever_they_stand() {
    let nextest = "\
[profile.default]
retries = 0

[profile.ci]
retries = { backoff = \"fixed\", count = 2, delay = \"1s\" }

[[profile.default.overrides]]
filter = \"test(one)\"
retries = 1
";
    let bats = "\
# bats file_tags=slow, bats:focus

@test \"one\" {
	local BATS_TEST_RETRIES=2
	[ 1 -eq 1 ]
}

@test \"two\" {
	BATS_TEST_RETRIES=0
	[ 1 -eq 1 ]
}
";
    let cargo = "[env]\nNEXTEST_RETRIES = { value = \"3\", force = true }\n";
    let flaky = "#[test]\n#[flaky_test::flaky_test]\nfn one() {\n    assert_eq!(1, 1);\n}\n";
    let script = "#!/bin/sh\nexec env BATS_TEST_RETRIES=2 bats tests\n";
    let main = [
        ("src/lib.rs", FORMATTED),
        (".cargo/config.toml", cargo),
        (".config/nextest.toml", nextest),
        ("tests/int_one.rs", flaky),
        ("tests/one.bats", bats),
        ("tests/run.sh", script),
    ];
    let (run, report) = first(&dated(AHEAD, &main, &[("README.md", "# New\n")]));
    run.ended(1);
    assert_eq!(
        under(&report, "honest tests"),
        [
            "fail: focus markers: 1, retry settings: 6",
            "tests/one.bats:1 `# bats file_tags=slow, bats:focus` has bats leave every other test \
             out",
            "tests/int_one.rs:2 `#[flaky_test::flaky_test]` has a test that failed run again",
            "tests/one.bats:4 `BATS_TEST_RETRIES=2` has a test that failed run again",
            "tests/run.sh:2 `exec env BATS_TEST_RETRIES=2 bats tests` has a test that failed run \
             again",
            ".cargo/config.toml sets NEXTEST_RETRIES, which has a test that failed run again",
            ".config/nextest.toml sets profile.ci.retries = { backoff = \"fixed\", count = 2, \
             delay = \"1s\" }, which has a test that failed run again",
            ".config/nextest.toml sets profile.default.overrides.retries = 1, which has a test \
             that failed run again",
            "write: take each focus marker out, so that every test runs",
            "write: take each retry setting out, and mend the test that fails at times",
        ]
    );
}

// CHG-4: named, and no reason to refuse.
#[test]
fn honest_tests_list_what_a_test_does_not_show() {
    let code = "\
pub fn one() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::thread::sleep;
    use std::time::Duration;

    fn version() -> String {
        let out = Command::new(\"git\").arg(\"--version\").output();
        String::from_utf8(out.unwrap().stdout).unwrap()
    }

    fn is_one(n: u32) {
        assert_eq!(n, 1);
    }

    #[test]
    fn calls_only() {
        super::one();
    }

    #[test]
    fn by_a_helper() {
        is_one(super::one());
    }

    #[test]
    fn waits() {
        sleep(Duration::from_millis(1));
        while super::one() == 2 {
            sleep(Duration::from_millis(1));
        }
        assert_eq!(super::one(), 1);
    }

    #[test]
    fn starts_git() {
        assert!(version().contains(\"git\"));
    }
}
";
    let integration = "\
#[test]
#[should_panic]
fn panics() {
    assert_eq!(sample::one(), 2);
    drop(1);
}

#[test]
fn starts_git_too() -> std::io::Result<()> {
    std::process::Command::new(\"git\").output().map(|_| ())
}
";
    let bats = "\
say() {
	echo \"$1\"
}

@test \"runs only\" {
	run git --version
	say \"$output\"
}

@test \"expects a code\" {
	run -0 git --version
}

@test \"waits\" {
	sleep 1
	until [ -e /tmp ]; do sleep 1; done
	[ 1 -eq 1 ]
}

@test \"starts a script\" {
	run bash ./say.sh
	[ \"$status\" -eq 0 ]
}
";
    let layers = BATS_LAYERS.replace("bats tests/unit", "bats --jobs 1 ./tests/unit");
    let (_, report) = first(&dated(
        AHEAD,
        &[("AGENTS.md", &layers), ("src/lib.rs", FORMATTED)],
        &[
            ("src/lib.rs", code),
            ("tests/int_one.rs", integration),
            (
                "tests/integration/one.bats",
                &bats.replace("sleep 1\n\tuntil", "until"),
            ),
            ("tests/unit/one.bats", bats),
        ],
    ));
    assert_eq!(
        under(&report, "honest tests"),
        [
            "pass: tests read: 14, skips: 0",
            "listed: tests that check nothing: src/lib.rs:21 tests::calls_only, \
             tests/integration/one.bats:5 runs only, tests/unit/one.bats:5 runs only",
            "listed: fixed sleeps in tests: src/lib.rs:32, tests/unit/one.bats:15",
            "listed: unit tests that start a program: src/lib.rs:40 tests::starts_git, \
             tests/unit/one.bats:20 starts a script",
        ]
    );
}

/// A unit test that starts a program under a name that no reader of the source knows.
const HIDDEN: &str = "
#[cfg(test)]
mod starts {
    type Program = std::process::Command;

    fn is_there() -> bool {
        Program::new(\"git\").arg(\"--version\").output().is_ok()
    }

    #[test]
    fn git_under_another_name() {
        assert!(is_there());
    }
}
";

// CHG-4: the source of the test names no program, so only a run without one shows it.
#[test]
fn a_unit_test_that_fails_with_no_program_on_the_search_path_is_listed() {
    let code = format!("{DOUBLE}{HIDDEN}");
    let (run, report) = with_json(&tested(&[("src/lib.rs", &code)]), &["check"]);
    run.expect(0, "tests run, unit: pass: tests that passed: 2");
    assert_eq!(
        under(&report, "honest tests"),
        [
            "pass: tests read: 6, skips: 0",
            "listed: unit tests that fail with no program on the search path: sample \
             starts::git_under_another_name",
        ]
    );
}

// CHG-2: only the first run counts for coverage. The lines that a test runs because a program is
// missing are lines that no run of the gate's own layers reached, in Rust or in a script.
#[test]
fn a_line_that_only_the_run_with_no_program_reaches_counts_as_untested() {
    let code = format!(
        "{DOUBLE}{}",
        HIDDEN.replace(
            "        Program::new(\"git\").arg(\"--version\").output().is_ok()\n",
            "        let out = Program::new(\"git\").arg(\"--version\").output();\n        if \
             out.is_err() {\n            return Program::new(\"/bin/bash\").arg(\"only.bash\").\
             status().is_err();\n        }\n        true\n"
        )
    );
    let pins = tested::pins() + &scripts::pins();
    let sample = tested_beside(
        &[(".tool-versions", &pins)],
        &[("src/lib.rs", &code), ("only.bash", "echo only\n")],
    );
    let (run, report) = with_json(&sample, &["check"]);
    for (tool, line) in [
        ("cargo-llvm-cov", "src/lib.rs 20"),
        ("bashcov", "only.bash 1"),
    ] {
        let write = check_of(&report, "coverage", tool)["fix"]["write"].to_string();
        assert!(write.contains(line), "{write}\n{}", run.out);
    }
    let listed = "  ·   unit tests that fail with no program on the search path: sample \
                  starts::git_under_another_name";
    assert!(run.out.lines().any(|line| line == listed), "{}", run.out);
}

// CHG-4 and CHG-2, for bats: the common programs stay, or no test of it would run at all.
#[test]
fn a_unit_test_of_bats_that_needs_a_program_is_listed() {
    let unit = "\
@test \"counts with sed\" {
	[ \"$(printf 'a\\nb\\n' | sed -n '$=')\" -eq 2 ]
}

@test \"asks git\" {
	if ! git --version; then
		false
	fi
}
";
    let sample = scripts_beside(&[], &[("tests/unit/two.bats", unit)]);
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(1, "tests run, unit: pass: tests that passed: 3");
    assert_eq!(
        under(&report, "honest tests"),
        [
            "pass: tests read: 7, skips: 0",
            "listed: unit tests that fail with no program on the search path: \
             tests/unit/two.bats asks git",
        ]
    );
    let write = check_of(&report, "coverage", "bashcov")["fix"]["write"].to_string();
    assert!(
        write.contains("tests/unit/two.bats 7"),
        "{write}\n{}",
        run.out
    );
}

// Neither of them ever ends without the program it waits for, and the gate does.
#[test]
fn a_unit_test_that_waits_for_a_program_holds_no_gate() {
    let unit = "\
@test \"waits for git\" {
	until git --version; do sleep 1; done
}
";
    let waits = HIDDEN.replace(
        "        assert!(is_there());\n",
        "        let is_there = || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            is_there()
        };
        while !is_there() {}
        assert!(is_there());\n",
    );
    let rust = [
        ("src/lib.rs", &*format!("{DOUBLE}{waits}")),
        // It has cargo-nextest wait for a slow test for ever.
        (
            ".config/nextest.toml",
            "[profile.default]\nslow-timeout = \"60s\"\n",
        ),
    ];
    let shell = [("tests/unit/two.bats", unit)];
    std::thread::scope(|both| {
        let rust = both.spawn(|| gate(&tested(&rust)));
        for run in [gate(&scripts_beside(&[], &shell)), rust.join().unwrap()] {
            run.expect(0, "tests run, unit: pass: tests that passed: 2");
            run.expect(
                0,
                "  ·   the unit tests did not run a second time with no program on the search \
                 path: it did not end, so dod stopped it",
            );
        }
    });
}

// CHG-4, R9: the rule is set aside only where no code is tracked.
#[test]
fn r9_honest_tests_apply_to_a_project_with_any_code() {
    let run = Sample::new(&[("notes.md", "# Notes\n")]).check();
    run.expect(0, "honest tests: does not apply: no code is tracked");
    run.expect(0, "exceptions: pass: silenced checks: 0");
    let run = Sample::new(&[("tool.py", "print(1)\n")]).check();
    run.expect(1, "honest tests: pass: tests read: 0, skips: 0");
}

// R2, R15: main is unknown, so nothing says what is old, and only what refuses everywhere does.
#[test]
fn r15_without_main_no_skip_or_silenced_check_is_judged() {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    sample.git(&["branch", "-D", "main"]);
    let run = sample.check();
    for rule in ["honest tests", "fixes bring tests", "exceptions"] {
        run.expect(
            1,
            &format!(
                "{rule}: not run: main was not found: there is no branch main or master, here or \
                 on origin"
            ),
        );
    }
    sample.commit(&[(".config/nextest.toml", "[profile.default]\nretries = 1\n")]);
    let run = sample.check();
    run.expect(1, "honest tests: fail: retry settings: 1");
}

// CHG-5, CHG-7: one of each way to silence a check in each language. The cheats: a condition that
// holds where the linter runs and not where the tests do, and code that the linter never sees.
#[test]
fn r15_every_way_to_silence_a_check_needs_a_mark() {
    let code = "\
#![allow(clippy::all, reason = \"later\")]

#[expect(dead_code)]
fn a() {}

#[cfg_attr(not(test), allow(dead_code, unused_variables))]
fn b() {}

#[cfg(not(clippy))]
fn c() {}

#[rustfmt::skip]
@
#[clippy::cognitive_complexity = \"99\"]
pub(crate) fn e() {}

pub fn f() {
    #[allow(unused_variables)]
    let one = 1;
}

macro_rules! g {
    () => {
        #[allow(non_snake_case)]
        fn G() {}
    };
}
g!();
"
    .replace("@\n", &format!("{UNFORMATTED}\n"));
    let script = "\
#!/bin/sh
# shellcheck disable=SC2086,SC2034 # Both are meant.
echo $1
# shellcheck source=/dev/null
. ./other.sh
cat <<END
# shellcheck disable=SC1090
END
";
    let sample = dated(AHEAD, &[], &[("src/lib.rs", &code), ("start.sh", script)]);
    let (run, report) = first(&sample);
    run.ended(1);
    let none = "names no issue and no end date";
    let expected = [
        "fail: silenced checks that do not hold: 11".to_string(),
        format!("src/lib.rs:1 `#![allow(clippy::all)]` on the file {none}"),
        format!("src/lib.rs:3 `#[expect(dead_code)]` on fn a {none}"),
        format!("src/lib.rs:6 `#[allow(dead_code)]` on fn b when not(test) {none}"),
        format!("src/lib.rs:6 `#[allow(unused_variables)]` on fn b when not(test) {none}"),
        format!("src/lib.rs:9 `#[cfg(not(clippy))]` on fn c {none}"),
        format!("src/lib.rs:12 `#[rustfmt::skip]` on fn one {none}"),
        format!("src/lib.rs:15 `#[clippy::cognitive_complexity = \"99\"]` on fn e {none}"),
        format!("src/lib.rs:19 `#[allow(unused_variables)]` on let one in f {none}"),
        format!("src/lib.rs:25 `#[allow(non_snake_case)]` on fn G {none}"),
        format!("start.sh:2 `# shellcheck disable=SC2086` on echo $1 {none}"),
        format!("start.sh:2 `# shellcheck disable=SC2034` on echo $1 {none}"),
    ];
    assert_eq!(under(&report, "exceptions")[..expected.len()], expected);
}

const PYTHON: &str = "def test_one():\n    assert 1 == 1\n";

// CHG-5: a test that is gone is named. One that moved, under its own name or with its file, is not.
#[test]
fn exceptions_list_each_deleted_test() {
    let test = |name: &str| format!("#[test]\nfn {name}() {{\n    assert_eq!(1, 1);\n}}\n");
    let bats = |name: &str| format!("@test \"{name}\" {{\n\t[ 1 -eq 1 ]\n}}\n");
    let main = [
        ("src/lib.rs", FORMATTED.to_string()),
        (
            "tests/int_a.rs",
            test("stays") + "\n" + &test("goes") + "\n" + &test("moves"),
        ),
        (
            "tests/int_b.rs",
            format!(
                "//! It has words that no other file has.\n\n{}",
                test("goes_with_its_file")
            ),
        ),
        ("tests/int_c.rs", test("is_renamed_with_its_file")),
        ("tests/one.bats", bats("stays") + "\n" + &bats("goes too")),
        ("tests/test_one.py", PYTHON.to_string()),
        ("tests/data.txt", "1\n".to_string()),
        ("setup.cfg", "[metadata]\n".to_string()),
    ];
    let main = main.iter().map(|(name, text)| (*name, text.as_str()));
    let main: Vec<_> = main.chain(MODELS).collect();
    let sample = dated(AHEAD, &main, &[]);
    sample.git(&["mv", "tests/int_c.rs", "tests/int_d.rs"]);
    let gone = "tests/int_b.rs tests/test_one.py tests/data.txt setup.cfg models/Sync.cfg";
    for gone in gone.split(' ') {
        sample.git(&["rm", "--quiet", gone]);
    }
    sample.commit(&[
        ("tests/int_a.rs", &test("stays")),
        ("tests/int_e.rs", &test("moves")),
        ("tests/one.bats", &bats("stays")),
    ]);
    let (_, report) = first(&sample);
    assert_eq!(
        under(&report, "exceptions"),
        [
            "pass: silenced checks: 0",
            "listed: deleted test: tests/int_a.rs:7 goes",
            "listed: deleted test: tests/int_b.rs:4 goes_with_its_file",
            "listed: deleted test: tests/one.bats:5 goes too",
            "listed: deleted test: the file models/Sync.cfg",
            "listed: deleted test: the file tests/test_one.py",
        ]
    );
}

// CHG-5: what another rule names one by one is counted, and by which.
#[test]
fn exceptions_count_the_looser_settings_and_the_stated_claims() {
    let manifest = format!("{MANIFEST}\n[lints.clippy]\nall = \"allow\"\n");
    let cargo = "[env]\nPROPTEST_CASES = \"1\"\n";
    let (_, report) = first(&dated(
        AHEAD,
        &[("src/lib.rs", FORMATTED)],
        &[
            ("Cargo.toml", &manifest),
            (".cargo/config.toml", cargo),
            ("rustfmt.toml", "max_width = 120\n"),
        ],
    ));
    assert_eq!(
        under(&report, "exceptions"),
        [
            "pass: silenced checks: 0",
            "listed: looser settings: 3, named under format, lint, tests run",
        ]
    );
}

// CHG-5. The cheats: a comment in a file of tests, and a test that is deleted in place of edited.
#[test]
fn a_change_to_code_that_changes_no_test_is_listed() {
    let edited = DOUBLE.replace("u64::from(n) * 2", "2 * u64::from(n)");
    let listed = |code: &str| format!("listed: a change to code that changes no test: {code}");
    let of = |change: &[(&str, &str)]| {
        let main = [
            ("src/lib.rs", DOUBLE),
            (
                "tests/int_one.rs",
                "#[test]\nfn one() {\n    assert_eq!(1, 1);\n}\n",
            ),
            ("tests/expected.txt", "2\n"),
            ("models/Sync.cfg", models::HOLDS),
        ];
        let (_, report) = first(&dated(AHEAD, &main, change));
        under(&report, "fixes bring tests")
    };
    let passes = |files: usize, tests: usize| {
        format!(
            "pass: code files that the change edits: {files}, changed tests: \
             {tests}"
        )
    };

    let comment = "// It holds.\n#[test]\nfn one() {\n    // Always.\n    assert_eq!(1, 1);\n}\n";
    assert_eq!(
        of(&[
            ("src/lib.rs", &edited),
            ("start.py", "print(1)\n"),
            ("tests/int_one.rs", comment),
            ("tests/README.md", "# Tests\n"),
        ]),
        [passes(3, 0), listed("src/lib.rs, start.py")]
    );
    let no_test = edited.split("\n#[cfg(test)]").next().unwrap();
    assert_eq!(
        of(&[("src/lib.rs", no_test)]),
        [passes(1, 0), listed("src/lib.rs")]
    );

    // A test beside the code, a file of tests, and what a test reads.
    let beside = edited.replace("double(2), 4", "double(3), 6");
    assert_eq!(of(&[("src/lib.rs", &beside)]), [passes(1, 1)]);
    let other = "#[test]\nfn one() {\n    assert_eq!(2, 2);\n}\n";
    assert_eq!(
        of(&[("src/lib.rs", &edited), ("tests/int_one.rs", other)]),
        [passes(2, 1)]
    );
    assert_eq!(
        of(&[("src/lib.rs", &edited), ("tests/expected.txt", "3\n")]),
        [passes(1, 1)]
    );
    assert_eq!(
        of(&[("src/lib.rs", &edited), ("models/Sync.cfg", models::BREAKS)]),
        [passes(1, 1)]
    );

    assert_eq!(
        of(&[("README.md", "# New\n")]),
        ["does not apply: the change edits no code"]
    );
}

// SET-3: shfmt reads the scripts for dod, so one that is not the pinned one says nothing.
#[test]
fn skips_and_silenced_checks_are_judged_with_the_pinned_shfmt_alone() {
    let pins = format!("rust {}\nshfmt 3.0.0\n", installed());
    let run = dated(
        AHEAD,
        &[],
        &[
            (".tool-versions", pins.as_str()),
            ("start.sh", "#!/bin/sh\necho\n"),
        ],
    )
    .check();
    let why = format!(
        "pinned shfmt 3.0.0 (.tool-versions), found {}",
        version("shfmt")
    );
    run.expect(1, &format!("honest tests: not run: {why}"));
    run.expect(1, &format!("exceptions: not run: {why}"));
}

// A source that nobody can read may hold a skip, and one of main's keeps no change from mending it.
#[test]
fn r15_a_source_that_cannot_be_read_is_not_taken_for_one_with_no_exception() {
    let broken = "fn one() { \"\n";
    let run = dated(AHEAD, &[], &[("src/lib.rs", broken)]).check();
    run.expect(1, "honest tests: not run: sources that cannot be read: 1");
    run.expect(1, "exceptions: not run: sources that cannot be read: 1");
    let run = dated(
        AHEAD,
        &[("src/lib.rs", broken)],
        &[("src/lib.rs", FORMATTED)],
    )
    .check();
    run.expect(0, "exceptions: pass: silenced checks: 0");
}
