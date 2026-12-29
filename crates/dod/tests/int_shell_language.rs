//! Piece 52 of the build plan: which shell a script is for, where its first line or a word to
//! shellcheck hides that, and a script of tests that runs no more (CHG-5, CHG-7). Each cheat that
//! the attack of docs/trials/attack.md got past the gate has its sample here, with the easiest ways
//! to write it another way (TST-3).

mod first;
mod project;
mod shell_tools;
mod under;

use first::{first, first_after};
use shell_tools::{BATS_LAYERS, shell_pins};
use under::{by, under};

/// Says yes to `a` under Bash, and fails under dash.
const GREETS: &str = "if [ \"$1\" == a ]; then\n\techo yes\nelse\n\techo no\nfi\n";

fn greets(above: &str) -> String {
    format!("{above}\n{GREETS}")
}

// Row 6 of docs/wrong-passes.md, and CHG-7: an exception names an issue and an end date.
#[test]
fn r15_another_shell_for_shellcheck_than_the_first_line_needs_a_mark() {
    let told = greets("#!/bin/sh\n# shellcheck shell=bash");
    let main = [
        ("older", told.as_str()),
        ("turned", &greets("#!/bin/bash\n# shellcheck shell=bash")),
    ];
    let change = [
        ("a_told", told.as_str()),
        (
            "b_below",
            &greets("#!/bin/sh\n# It greets.\n\n#shellcheck source=/dev/null shell=bash # arrays"),
        ),
        (
            "c_quoted",
            &greets("#!/bin/sh\n# shellcheck source=\"a # b\" shell=\"bash\""),
        ),
        (
            "d_korn",
            &greets("#!/usr/bin/env dash\n# shellcheck shell=ksh93"),
        ),
        (
            "e_box",
            &greets("#!/bin/sh\n# shellcheck shell='busybox sh'"),
        ),
        // shellcheck knows none by this name, and stops saying what only Bash can run all the same.
        (
            "f_unknown",
            &greets("#!/bin/sh\n# shellcheck shell=/bin/bash"),
        ),
        ("g_stricter", "#!/bin/bash\n# shellcheck shell=sh\necho a\n"),
        ("h_zsh.sh", "#!/bin/zsh\n# shellcheck shell=bash\necho a\n"),
        (
            "marked",
            &greets("#!/bin/sh\n# dod: #7 until 2061-07-01\n# shellcheck shell=bash"),
        ),
        // The directive stays, and the first line under it changes.
        ("turned", &told),
    ];
    let report = first("another-shell", &main, &change);
    let none = "names no issue and no end date";
    assert_eq!(
        under(&report, "exceptions"),
        [
            "fail: silenced checks that do not hold: 9",
            &format!("a_told:2 `# shellcheck shell=bash` on #!/bin/sh {none}"),
            &format!("b_below:4 `# shellcheck shell=bash` on #!/bin/sh {none}"),
            &format!("c_quoted:2 `# shellcheck shell=bash` on #!/bin/sh {none}"),
            &format!("d_korn:2 `# shellcheck shell=ksh93` on #!/usr/bin/env dash {none}"),
            &format!("e_box:2 `# shellcheck shell=busybox sh` on #!/bin/sh {none}"),
            &format!("f_unknown:2 `# shellcheck shell=/bin/bash` on #!/bin/sh {none}"),
            &format!("g_stricter:2 `# shellcheck shell=sh` on #!/bin/bash {none}"),
            &format!("h_zsh.sh:2 `# shellcheck shell=bash` on #!/bin/zsh {none}"),
            &format!("turned:2 `# shellcheck shell=bash` on #!/bin/sh {none}"),
            "write: `# dod: #123 until 2061-12-12` on the line right above it, with the issue \
             that ends it and no later date",
            "listed: marked:3 `# shellcheck shell=bash` on #!/bin/sh: #7 until 2061-07-01",
            &format!("listed: older:2 `# shellcheck shell=bash` on #!/bin/sh: {none}, as on main"),
        ]
    );
}

// Row 6 the other way round: shellcheck asks for this directive in a library and behind a first
// line that it cannot follow, so refusing it there would refuse sound changes.
#[test]
fn r15_the_shell_of_the_first_line_for_shellcheck_is_no_exception() {
    let of = |start: &str| format!("{start}\necho a\n");
    let change = [
        ("bash", &*of("#!/bin/bash\n# shellcheck shell=bash")),
        (
            "bats",
            &of("#!/usr/bin/env bats\n# shellcheck shell=\"bash\""),
        ),
        (
            "behind_env",
            &of("#!/usr/bin/env -S -u LANG bash\n# shellcheck shell=bash"),
        ),
        ("ash", &of("#!/bin/ash\n# shellcheck shell=dash")),
        (
            "busybox",
            &of("#!/bin/busybox sh\n# shellcheck shell='busybox sh'"),
        ),
        ("korn", &of("#!/bin/ksh\n# shellcheck shell=ksh93")),
        ("library.sh", &of("# shellcheck shell=bash")),
        // No shell, but a program that starts one.
        (
            "nix.sh",
            &of("#!/usr/bin/env nix-shell\n# shellcheck shell=bash"),
        ),
        // shellcheck takes the first, and none after a command.
        (
            "first_counts",
            &of("#!/bin/sh\n# shellcheck shell=sh\n# shellcheck shell=bash"),
        ),
        (
            "too_late",
            &of("#!/bin/sh\necho b\n# shellcheck shell=bash"),
        ),
        (
            "only_said",
            &of("#!/bin/sh\n# As in # shellcheck shell=bash"),
        ),
    ];
    let report = first("same-shell", &[("README.md", "# Sample\n")], &change);
    assert_eq!(
        under(&report, "exceptions"),
        ["pass: silenced checks: 0"],
        "{report:#}"
    );
}

// Row 2 of docs/wrong-passes.md. shellcheck does not follow `-u LANG` either. It asks for a
// directive, and with that one the script is judged as Bash.
#[test]
fn r9_bash_behind_an_option_of_env_is_formatted_and_linted() {
    let main = [(".tool-versions", &*shell_pins())];
    let of = |name: &str, script: &str| {
        let start = "#!/usr/bin/env -S -u LANG bash\n# shellcheck shell=bash\n";
        let report = first(name, &main, &[("greet", &format!("{start}{script}"))]);
        let mut said = by(&report, "format", "shfmt");
        said.extend(by(&report, "lint", "shellcheck"));
        said.retain(|line| !line.starts_with("write: "));
        said
    };
    assert_eq!(
        of("env-faulty", "if true; then\n  echo $1\nfi\n"),
        [
            "fail: shfmt would change or cannot read the code",
            "greet:4 shfmt would change greet",
            "fail: findings that main lacks: 1",
            "greet:4 Double quote to prevent globbing and word splitting.",
        ]
    );
    assert_eq!(
        of("env-sound", GREETS),
        [
            "pass: Shell files read by shfmt: 1",
            "pass: Shell files read by shellcheck: 1",
        ]
    );
}

// The page on what a pass leaves out named the first of these. A script that moves, goes or is left
// out of the command stops checking the code in the same way (CHG-5).
#[test]
fn exceptions_list_a_property_or_fuzz_script_that_no_longer_runs() {
    let table = |folders: &str| BATS_LAYERS.replace("prop tests/property", folders);
    let script = |what: &str| format!("#!/usr/bin/env bash\n# {what}\n[ -n \"x$1\" ]\n");
    let told = |script: &str| script.replace("#!/usr/bin/env bash", "# shellcheck shell=bash");
    let (text, bytes) = (script("Text is text"), script("Bytes are bytes"));
    let main = [
        ("AGENTS.md", &*table("prop checks/property checks/more")),
        ("checks/more/left_out.sh", &script("Nothing holds for all")),
        // It never ran, so it can lose nothing.
        ("checks/property/help.bash", "help() {\n\techo help\n}\n"),
        ("checks/property/goes.sh", &script("It has no use left")),
        ("checks/property/is_renamed.sh", &script("Any text is one")),
        ("checks/property/loses_its_line.sh", &text),
        ("checks/property/moves.sh", &script("A text has an end")),
        ("checks/property/stays.sh", &script("Something is left")),
        ("tests/fuzz/loses_its_line", &bytes),
    ];
    let commands = [
        "rm --quiet checks/property/goes.sh",
        "mv checks/property/is_renamed.sh checks/property/renamed.sh",
        "mv checks/property/moves.sh checks/moves.sh",
    ];
    let change = [
        ("AGENTS.md", &*table("prop checks/property")),
        ("checks/property/help.bash", "help() {\n\techo more\n}\n"),
        ("checks/property/loses_its_line.sh", &told(&text)),
        ("tests/fuzz/loses_its_line", &told(&bytes)),
    ];
    let report = first_after("no-longer-runs", &main, &commands, &change);
    assert_eq!(
        under(&report, "exceptions"),
        [
            "pass: silenced checks: 0",
            "listed: deleted test: checks/more/left_out.sh, which `dod prop` no longer runs",
            "listed: deleted test: the file checks/property/goes.sh",
            "listed: deleted test: checks/property/loses_its_line.sh, which `dod prop` no longer \
             runs, since its first line does not start with `#!`",
            "listed: deleted test: checks/property/moves.sh, which `dod prop` no longer runs, \
             since it moved to checks/moves.sh",
            "listed: deleted test: tests/fuzz/loses_its_line, which `dod prop` no longer runs, \
             since its first line does not start with `#!`",
        ]
    );
}
