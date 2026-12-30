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

/// Says yes for a file that is not there, since the `$?` is the one of the `echo`.
fn looks(above: &str) -> String {
    let looks = "is_there() {\n\t[ -e \"$1\" ]\n\techo \"looked at $1\"\n\treturn $?\n}\n";
    format!("{above}\n\n{looks}\nis_there \"$1\"\n")
}

// Row 33 of docs/wrong-passes.md, and CHG-7: an exception names an issue and an end date.
#[test]
fn r15_less_analysis_by_shellcheck_needs_a_mark() {
    let told = |words: &str| looks(&format!("#!/bin/sh\n# shellcheck {words}"));
    let off = told("extended-analysis=false");
    let main = [(".tool-versions", &*shell_pins()), ("older", &off)];
    let change = [
        ("a_off", &*off),
        ("b_none", &told("extended-analysis='none' # It is slow")),
        // It follows no value into a sourced file.
        ("c_local", &told("extended-analysis=local")),
        (
            "d_glued",
            &told("source=\"a # b\"extended-analysis=false# why"),
        ),
        ("e_quote", &told("source=it's extended-analysis=false")),
        (
            "f_first",
            &told("extended-analysis=false\n# shellcheck extended-analysis=true"),
        ),
        (
            "g_library.sh",
            &looks("# shellcheck shell=sh extended-analysis=false"),
        ),
        (
            "marked",
            &looks("#!/bin/sh\n# dod: #7 until 2061-07-01\n# shellcheck extended-analysis=false"),
        ),
        // Its first command changes, and the directive is still the one of main.
        ("older", &off.replace("is_there", "is_here")),
    ];
    let report = first("less-analysis", &main, &change);
    let none = "names no issue and no end date";
    let of = |place: &str, value: &str| {
        format!("{place} `# shellcheck extended-analysis={value}` on the whole script")
    };
    assert_eq!(
        under(&report, "exceptions"),
        [
            "fail: silenced checks that do not hold: 7",
            &format!("{} {none}", of("a_off:2", "false")),
            &format!("{} {none}", of("b_none:2", "none")),
            &format!("{} {none}", of("c_local:2", "local")),
            &format!("{} {none}", of("d_glued:2", "false")),
            &format!("{} {none}", of("e_quote:2", "false")),
            &format!("{} {none}", of("f_first:2", "false")),
            &format!("{} {none}", of("g_library.sh:1", "false")),
            "write: `# dod: #123 until 2061-12-12` on the line right above it, with the issue \
             that ends it and no later date",
            &format!("listed: {}: #7 until 2061-07-01", of("marked:3", "false")),
            &format!("listed: {}: {none}, as on main", of("older:2", "false")),
        ]
    );
    // Only `local` still says so, which shows that the others do hide it.
    let mut found = by(&report, "lint", "shellcheck");
    found.retain(|line| line.contains("$?"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("c_local:7 "), "{found:?}");
}

// Row 33 the other way round: each of these leaves shellcheck's own analysis on, so lint still
// refuses the script and there is nothing to mark.
#[test]
fn r15_the_whole_analysis_by_shellcheck_is_no_exception() {
    let told = |words: &str| looks(&format!("#!/bin/sh\n# shellcheck {words}"));
    let main = [(".tool-versions", &*shell_pins())];
    let change = [
        ("a_true", &*told("extended-analysis=true")),
        ("b_full", &told("extended-analysis=\"full\"")),
        (
            "c_first_counts",
            &told("extended-analysis=true\n# shellcheck extended-analysis=false"),
        ),
        (
            "d_too_late",
            &looks("#!/bin/sh\n:\n# shellcheck extended-analysis=false"),
        ),
        (
            "e_only_said",
            &told("source=a # mode=slow extended-analysis=false"),
        ),
        ("f_unknown", &told("extended-analysis=no")),
    ];
    let report = first("whole-analysis", &main, &change);
    assert_eq!(
        under(&report, "exceptions"),
        ["pass: silenced checks: 0"],
        "{report:#}"
    );
    let mut found = by(&report, "lint", "shellcheck");
    found.retain(|line| line.contains("$?"));
    let files: Vec<_> = found
        .iter()
        .filter_map(|line| line.split(':').next())
        .collect();
    assert_eq!(
        files,
        [
            "a_true",
            "b_full",
            "c_first_counts",
            "d_too_late",
            "e_only_said",
            "f_unknown"
        ],
    );
}

// Row 33 with a quote that never ends: shellcheck then reads nothing of the script, so there is
// nothing to mark, and the change is refused for that.
#[test]
fn r15_a_directive_that_shellcheck_cannot_read_leaves_lint_not_run() {
    let open = looks("#!/bin/sh\n# shellcheck extended-analysis='false");
    let main = [(".tool-versions", &*shell_pins())];
    let report = first("open-quote", &main, &[("open", &open)]);
    assert_eq!(
        under(&report, "exceptions"),
        ["pass: silenced checks: 0"],
        "{report:#}"
    );
    let mut checks = report["checks"].as_array().unwrap().iter();
    let lint = checks.find(|check| check["rule"] == "lint" && check["tool"] == "shellcheck");
    let lint = lint.unwrap();
    assert_eq!(lint["result"], "not run", "{lint:#}");
}

// Found with row 33: a key right behind a quoted value, or after a quote inside one, silenced its
// check unseen.
#[test]
fn r15_a_silenced_check_behind_a_quote_needs_a_mark() {
    let told = |words: &str| looks(&format!("#!/bin/sh\n# shellcheck {words}"));
    let main = [(".tool-versions", &*shell_pins())];
    let change = [
        ("a_glued", &*told("source=\"a\"disable=SC2320")),
        ("b_quote", &told("source=it's disable=SC2320# why")),
    ];
    let report = first("behind-a-quote", &main, &change);
    let of = |file: &str| {
        format!(
            "{file}:2 `# shellcheck disable=SC2320` on is_there() {{ names no issue and no end date"
        )
    };
    assert_eq!(
        under(&report, "exceptions"),
        [
            "fail: silenced checks that do not hold: 2",
            &of("a_glued"),
            &of("b_quote"),
            "write: `# dod: #123 until 2061-12-12` on the line right above it, with the issue \
             that ends it and no later date",
        ]
    );
    assert_eq!(
        by(&report, "lint", "shellcheck"),
        ["pass: Shell files read by shellcheck: 2"]
    );
}

/// Gives the folder to clear a name with a space in it.
const FOLDER: &str = "#!/bin/sh\nfolder=\"My builds\"\nexport folder\n";

/// Reads [`FOLDER`], where the project keeps it in `lib`.
const READS: &str = ". ./lib/folder.sh";

const NULL: &str = "# shellcheck source=/dev/null";

/// Clears another folder than the one that is meant, unless `$folder` is quoted. shellcheck says so
/// only once it has read [`FOLDER`].
fn clears(above: &str, reads: &str) -> String {
    format!("#!/bin/sh\nfolder=builds\n{above}\n{reads}\nrm -r $folder\n")
}

/// The scripts that shellcheck tells to quote `$folder`.
fn told_to_quote(report: &serde_json::Value) -> Vec<String> {
    let found = by(report, "lint", "shellcheck");
    let quote = |line: &String| line.contains("Double quote to prevent globbing");
    let files = found.iter().filter(|line| quote(line));
    let files = files.filter_map(|line| line.split(':').next());
    files.map(str::to_string).collect()
}

// Row 38 of docs/wrong-passes.md, and CHG-7: an exception names an issue and an end date.
#[test]
fn r15_a_script_of_the_project_that_shellcheck_is_kept_from_needs_a_mark() {
    let older = clears(NULL, READS);
    let main = [
        (".tool-versions", &*shell_pins()),
        ("lib/folder.sh", FOLDER),
        ("lib/other.sh", "#!/bin/sh\necho other\n"),
        ("link.sh", "-> lib/folder.sh"),
        ("older", &older),
    ];
    let change = [
        ("a_null", &*older),
        (
            "b_other",
            &clears("# shellcheck source=lib/other.sh", READS),
        ),
        ("c_itself", &clears("# shellcheck source=c_itself", READS)),
        (
            "d_variable",
            &clears(NULL, ". \"$(dirname \"$0\")/lib/folder.sh\""),
        ),
        // shellcheck finds this one only by a directive that names it.
        ("bin/e_beside", &clears(NULL, ". \"$1/../lib/folder.sh\"")),
        ("f_link", &clears(NULL, ". ./link.sh")),
        ("g_dots", &clears(NULL, ". .//lib/./folder.sh")),
        // shellcheck takes it for one of the project, as where a project holds what it installs.
        ("h_installed", &clears(NULL, ". /lib/folder.sh")),
        (
            "i_dashes",
            &clears(NULL, "source -- ./lib/folder.sh").replace("/bin/sh", "/bin/bash"),
        ),
        (
            "j_path",
            &clears(NULL, "source -p lib folder.sh").replace("/bin/sh", "/bin/bash"),
        ),
        (
            "k_first",
            &clears(
                "# shellcheck source=/dev/null source=lib/folder.sh\n\n# It is slow.",
                READS,
            ),
        ),
        (
            "l_nearest",
            &clears(NULL, READS).replace(
                "folder=builds",
                "# shellcheck source=lib/folder.sh\nfolder=builds",
            ),
        ),
        (
            "m_block",
            &clears(NULL, "if [ \"$1\" ]; then\n\t. ./lib/folder.sh\nfi"),
        ),
        (
            "n_whole",
            &clears("", &format!("{READS}\n. ./lib/other.sh\n{READS}"))
                .replace("folder=builds", &format!("{NULL}\nfolder=builds")),
        ),
        ("o_two_lines", &clears(NULL, ". \\\n\t./lib/folder.sh")),
        // The report names the places of a script from its top down.
        (
            "p_in_order",
            &clears(NULL, READS).replace("rm -r", "# shellcheck disable=SC2115\nrm -r"),
        ),
        (
            "marked",
            &clears(&format!("# dod: #7 until 2061-07-01\n{NULL}"), READS),
        ),
        // Another line of it changes, and the directive is still the one of main.
        ("older", &older.replace("rm -r", "rm -fr")),
    ];
    let report = first("kept-from", &main, &change);
    let none = "names no issue and no end date";
    let of = |place: &str, reads: &str| format!("{place} `{NULL}` on {reads} {none}");
    assert_eq!(
        under(&report, "exceptions"),
        [
            "fail: silenced checks that do not hold: 18",
            &of("a_null:3", READS),
            &format!("b_other:3 `# shellcheck source=lib/other.sh` on {READS} {none}"),
            &of("bin/e_beside:3", ". \"$1/../lib/folder.sh\""),
            &format!("c_itself:3 `# shellcheck source=c_itself` on {READS} {none}"),
            &of("d_variable:3", ". \"$(dirname \"$0\")/lib/folder.sh\""),
            &of("f_link:3", ". ./link.sh"),
            &of("g_dots:3", ". .//lib/./folder.sh"),
            &of("h_installed:3", ". /lib/folder.sh"),
            &of("i_dashes:3", "source -- ./lib/folder.sh"),
            &of("j_path:3", "source -p lib folder.sh"),
            &of("k_first:3", READS),
            &of("l_nearest:4", READS),
            &of("m_block:3", READS),
            &of("n_whole:2", READS),
            &of("n_whole:2", ". ./lib/other.sh"),
            &of("o_two_lines:3", READS),
            &of("p_in_order:3", READS),
            &format!("p_in_order:5 `# shellcheck disable=SC2115` on rm -r $folder {none}"),
            "write: `# dod: #123 until 2061-12-12` on the line right above it, with the issue \
             that ends it and no later date",
            &format!("listed: marked:4 `{NULL}` on {READS}: #7 until 2061-07-01"),
            &format!("listed: older:3 `{NULL}` on {READS}: {none}, as on main"),
        ]
    );
    // shellcheck says so of none of them, though each clears the wrong folder.
    assert_eq!(told_to_quote(&report), [""; 0], "{report:#}");
}

// Rows 38 and 43 of docs/wrong-passes.md: a script of the project is one under any name.
#[test]
fn r15_a_directive_that_hides_a_script_under_another_name_needs_a_mark() {
    let main = [
        (".tool-versions", &*shell_pins()),
        ("lib/folder.txt", FOLDER.trim_start_matches("#!/bin/sh\n")),
    ];
    let reads = ". ./lib/folder.txt";
    let change = [
        ("hidden", &*clears(NULL, reads)),
        ("led", &clears("# shellcheck source=lib/folder.txt", reads)),
        // No shell runs it, so the directive hides nothing.
        ("only_named", &clears(NULL, "cat ./notes.txt")),
        ("notes.txt", "A note.\n"),
    ];
    let report = first("kept-from-another-name", &main, &change);
    assert_eq!(
        under(&report, "exceptions"),
        [
            "fail: silenced checks that do not hold: 1",
            &format!("hidden:3 `{NULL}` on {reads} names no issue and no end date"),
            "write: `# dod: #123 until 2061-12-12` on the line right above it, with the issue \
             that ends it and no later date",
        ]
    );
    assert_eq!(told_to_quote(&report), ["led"], "{report:#}");
}

// Row 38 the other way round: shellcheck asks for this directive where it cannot find a script by
// itself, so refusing one that says where it is, or that the project has none, would refuse sound
// changes.
#[test]
fn r15_a_script_that_shellcheck_is_led_to_or_cannot_find_is_no_exception() {
    let main = [
        (".tool-versions", &*shell_pins()),
        ("lib/folder.sh", FOLDER),
        ("link.sh", "-> lib/folder.sh"),
    ];
    let led = |to: &str| format!("# shellcheck source={to}");
    let change = [
        ("a_same", &*clears(&led("lib/folder.sh"), READS)),
        ("b_dots", &clears(&led("'./lib/../lib/folder.sh'"), READS)),
        ("c_link", &clears(&led("link.sh"), READS)),
        (
            "bin/d_beside",
            &clears(
                &led("SCRIPTDIR/../lib/folder.sh"),
                ". \"$1/../lib/folder.sh\"",
            ),
        ),
        (
            "e_path",
            &clears("# shellcheck source-path=lib source=folder.sh", READS),
        ),
        // It stands in the script's own folder by then.
        (
            "f_moved",
            &clears(
                &format!("cd lib || exit\n{}", led("lib/folder.sh")),
                ". ./folder.sh",
            ),
        ),
        (
            "g_nearest",
            &clears(&led("lib/folder.sh"), READS)
                .replace("folder=builds", &format!("{NULL}\nfolder=builds")),
        ),
        (
            "h_first",
            &clears(&format!("{}\n\n{NULL}", led("lib/folder.sh")), READS),
        ),
        ("i_other_command", &clears(&format!("{NULL}\n:"), READS)),
        // From here on the project has no such script, or only a run tells which one it is.
        ("j_named", &clears(NULL, ". \"$1\"")),
        ("k_not_there", &clears(NULL, ". ./settings.sh")),
        ("l_of_the_system", &clears(NULL, ". /etc/os-release")),
        ("m_at_home", &clears(NULL, ". \"$HOME/.profile\"")),
        ("n_folder", &clears(NULL, ". ./lib")),
        (
            "tests/unit/o_load.bats",
            "#!/usr/bin/env bats\n\n@test \"a\" {\n\t# shellcheck source=/dev/null\n\tload \
             ../../lib/folder.sh\n\t[ \"$folder\" ]\n}\n",
        ),
    ];
    let report = first("led-to", &main, &change);
    assert_eq!(
        under(&report, "exceptions"),
        ["pass: silenced checks: 0"],
        "{report:#}"
    );
    // It read the script wherever it was led to it, and so says what is wrong.
    assert_eq!(
        told_to_quote(&report),
        [
            "a_same",
            "b_dots",
            "bin/d_beside",
            "c_link",
            "e_path",
            "f_moved",
            "g_nearest",
            "h_first",
            "i_other_command",
        ]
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
