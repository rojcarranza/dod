//! Piece 78 of the build plan: Shell that a script has a shell run under a name that says nothing of
//! it, which Format, Lint, Honest tests and Fixes bring tests passed over. Each cheat in
//! docs/wrong-passes.md has its sample here, with other ways to write it (TST-3), and beside it the
//! ordinary text that no rule on code may touch. Coverage has its sample in `int_hidden_lines`.

mod first;
mod project;
mod shell_tools;
mod under;

use first::{first, first_after};
use serde_json::Value;
use shell_tools::{BATS_LAYERS, shell_pins};
use under::{by, under};

/// The first stage's report on a main that pins the tools for Shell, and a change to it.
fn report(name: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Value {
    let pins = shell_pins();
    let mut all = vec![
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", BATS_LAYERS),
    ];
    all.extend_from_slice(main);
    first(name, &all, change)
}

/// A script that reads one file and starts another.
const RUNS: (&str, &str) = (
    "run.sh",
    "#!/usr/bin/env bash\n. ./lib.txt\nbash started.txt\n",
);

const MENDS: &str = "write: mend it, then run `dod check` again";

// Row 42 of docs/wrong-passes.md.
#[test]
fn format_refuses_a_layout_that_a_script_runs_under_another_name() {
    let loose = "if true; then\n  echo 1\nfi\n";
    let change = [RUNS, ("lib.txt", loose), ("started.txt", loose)];
    assert_eq!(
        by(&report("loose", &[], &change), "format", "shfmt"),
        [
            "fail: shfmt would change or cannot read the code",
            "lib.txt:2 shfmt would change lib.txt",
            "started.txt:2 shfmt would change started.txt",
            "write: run `shfmt -w ./lib.txt`",
            "write: run `shfmt -w ./started.txt`",
        ]
    );

    let laid_out = loose.replace("  ", "\t");
    let change = [RUNS, ("lib.txt", &laid_out), ("started.txt", &laid_out)];
    assert_eq!(
        by(&report("laid-out", &[], &change), "format", "shfmt"),
        ["pass: Shell files read by shfmt: 3"]
    );
}

// Row 43 of docs/wrong-passes.md. The directive keeps shellcheck from following the script there.
#[test]
fn lint_refuses_a_finding_in_a_file_that_a_script_reads_under_another_name() {
    let script = "\
#!/usr/bin/env bash
# shellcheck source=/dev/null
source \"$(dirname \"$0\")/lib/more.txt\"
";
    let older = "# shellcheck shell=bash\necho $1\n";
    let newer = format!("{older}rm $2\n");
    let quotes = "Double quote to prevent globbing and word splitting.";
    let refused = |lines: &[usize]| {
        let mut says = vec![format!("fail: findings that main lacks: {}", lines.len())];
        says.extend(
            lines
                .iter()
                .map(|line| format!("lib/more.txt:{line} {quotes}")),
        );
        says.push(MENDS.into());
        says
    };
    let main = [("run.sh", script), ("lib/more.txt", older)];
    let edited = report("more-found", &main, &[("lib/more.txt", &newer)]);
    assert_eq!(by(&edited, "lint", "shellcheck"), refused(&[3]));

    // CHG-1: on main no script reads it, so nothing there is a finding of main's.
    let main = [("run.sh", "#!/bin/sh\necho 1\n"), main[1]];
    let read = report("first-read", &main, &[("run.sh", script)]);
    assert_eq!(by(&read, "lint", "shellcheck"), refused(&[2]));

    let steps = "\techo 1\n".repeat(101);
    let long = format!("# shellcheck shell=bash\nlong() {{\n{steps}}}\n");
    let change = [("run.sh", script), ("lib/more.txt", &long)];
    assert_eq!(
        by(&report("long-function", &[], &change), "lint", "shfmt"),
        [
            "fail: findings that main lacks: 1",
            "lib/more.txt:2 101 lines, and the limit is 100",
            MENDS,
        ]
    );
}

// Row 44 of docs/wrong-passes.md.
#[test]
fn honest_tests_refuse_a_skip_in_a_helper_under_another_name() {
    let test = "load helper.txt\n\n@test \"adds\" {\n\tneeds\n\t[ $((1 + 1)) = 2 ]\n}\n";
    let change = [
        ("tests/unit/helper.txt", "needs() {\n\tskip\n}\n"),
        ("tests/unit/adds.bats", test),
    ];
    assert_eq!(
        under(&report("helper", &[], &change), "honest tests"),
        [
            "fail: skips that do not hold: 1",
            "tests/unit/helper.txt:2 `skip` on needs lacks a reason",
            "write: have a skip say when it holds and why, as in `[ -e /dev/kvm ] || skip \"needs \
             KVM\"`",
        ]
    );
}

// Row 47 of docs/wrong-passes.md, and the same gap where Exceptions names a deleted file of tests.
#[test]
fn a_change_to_shell_under_another_name_is_a_change_to_code() {
    let main = [
        RUNS,
        ("lib.txt", "echo 1\n"),
        ("started.txt", "echo 1\n"),
        ("tests/unit/helper.txt", "one() {\n\techo 1\n}\n"),
        ("tests/unit/one.bats", "load helper.txt\n"),
    ];
    let change = [("lib.txt", "echo 2\n"), ("started.txt", "echo 2\n")];
    assert_eq!(
        under(&report("no-test", &main, &change), "fixes bring tests"),
        [
            "pass: code files that the change edits: 2, changed tests: 0",
            "listed: a change to code that changes no test: lib.txt, started.txt",
        ]
    );

    let gone = first_after("gone", &main, &["rm --quiet tests/unit/helper.txt"], &[]);
    assert_eq!(
        under(&gone, "exceptions"),
        [
            "pass: silenced checks: 0",
            "listed: deleted test: the file tests/unit/helper.txt",
        ]
    );
}

// The other side: a text that a script only prints, hands on or names, and what another shell or
// another language reads there, is no Shell. shfmt would change each of them, or cannot read it.
#[test]
fn no_rule_on_shell_judges_a_text_that_no_shell_runs() {
    let script = "\
#!/usr/bin/env bash
cat ./notes.txt
echo bash notes.txt
bash ./tool.sh notes.txt
./notes.txt
if [ -n \"$ZSH_VERSION\" ]; then
	. ./init.zsh
fi
load() {
	python3 \"$1\"
}
load ./table.py
";
    let change = [
        ("run.sh", script),
        ("tool.sh", "#!/bin/sh\necho 1\n"),
        ("notes.txt", "A  note   of a person.\n"),
        ("init.zsh", "print   ${(k)commands}\n"),
        ("table.py", "print(  1 )\n"),
    ];
    assert_eq!(
        by(&report("no-shell", &[], &change), "format", "shfmt"),
        ["pass: Shell files read by shfmt: 2"]
    );
}
