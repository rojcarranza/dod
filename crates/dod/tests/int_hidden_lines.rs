//! Pieces 51 and 58 of the build plan: lines of code that no test runs, in places that dod's reader
//! of Rust or of Shell passed over, or that a change left to `dod join` (CHG-2, CHG-3). Each cheat
//! that got past Coverage in docs/wrong-passes.md has its sample here, with the easiest ways to
//! write it another way (TST-3), and beside it the ordinary code that looks alike and passes.
//! The last test keeps the number of dod's own lines that ran the same in every run.

mod asks;
mod common;
mod gate;
mod links;
mod models;
mod refused;
mod scripts;
mod shell_tools;
mod tested;

use common::*;
use gate::gate;
use links::link;
use refused::Refused;
use scripts::scripts_beside;
use shell_tools::BATS_LAYERS;
use tested::{DOUBLE, manifest, tested};

/// The lines that the fix for Coverage names.
fn untested(run: &Run) -> &str {
    let mut lines = run.out.lines();
    let fix =
        lines.find_map(|line| line.split_once("that reaches these lines, or take them out: "));
    fix.unwrap_or_else(|| panic!("no line is untested in:\n{}", run.out))
        .1
}

// Rows 12, 13 and 16 of docs/wrong-passes.md. The functions for Windows are named like a test that
// passed. No line of `src/lib.rs` is code but those of `DOUBLE`, which main has.
#[test]
fn r3_rust_that_no_test_ran_counts_whatever_takes_it_in_or_marks_it() {
    let never = "\
use std::include as take;

macro_rules! table {
    ($name:literal) => {
        include!(concat!(\"tables/\", $name, \".in\"))
    };
}

pub fn calls<const N: u32, I: Iterator<Item = u32>>(n: u32) -> u32 {
    include!(\"calls.txt\")
}

pub fn put_together(n: u32) -> u32 {
    include!(concat!(\"s\", 'h'))
}

pub fn renamed(n: u32) -> u32 {
    take!(\"\\x6fther\")
}

pub fn from_a_macro(n: u32) -> u32 {
    table!(\"one\")
}

#[cfg(windows)]
pub fn in_capitals(n: u32) -> u32 {
    r#include!(\"CAPITALS\")
}

#[cfg(windows)]
#[rust_analyzer::test]
fn doubles_two() {
    std::process::exit(1);
}

#[cfg(windows)]
#[miri::test]
fn doubles_three() {
    std::process::exit(1);
}

include!(concat!(\"items\", \".in\"));

#[cfg(windows)]
#[path = r\"module\"]
pub mod module;
";
    let calls =
        "u32::wrapping_div(\n    u32::saturating_add(n, 100),\n    u32::saturating_sub(n, 1),\n)\n";
    let steps = "if n > 100 {\n    std::process::exit(1)\n} else {\n    n\n}\n";
    let further = "{\n    include!(\"further\")\n}\n";
    let library = format!("pub mod never;\n\n{DOUBLE}");
    let example = "\n[[example]]\nname = \"shown\"\npath = \"src/shown\"\n";
    let run = gate(&tested(&[
        ("Cargo.toml", &(manifest() + example)),
        ("src/lib.rs", &library),
        ("src/never.rs", never),
        ("src/calls.txt", calls),
        ("src/items.in", UNFORMATTED),
        ("src/sh", steps),
        ("src/other", further),
        ("src/further", steps),
        ("src/tables/one.in", calls),
        ("src/capitals", steps),
        ("src/module", "pub fn never(n: u32) -> u32 {\n    n\n}\n"),
        ("src/shown", "fn main() {\n    std::process::exit(1);\n}\n"),
    ]));
    assert_eq!(
        untested(&run),
        "src/calls.txt 1 to 3; src/capitals 1 to 4; src/further 1 to 4; src/items.in 1; \
         src/module 2; \
         src/never.rs 9 to 11, 13 to 15, 17 to 19, 21 to 23, 27, 33, 39; src/other 2; \
         src/sh 1 to 4; src/shown 2; src/tables/one.in 1 to 3"
    );
    run.refuses(1, &["coverage"]);
}

// The same attribute in the first stage. No build makes a test of what it marks (CHG-5).
#[test]
fn chg_5_a_test_under_the_attribute_of_a_tool_is_no_changed_test() {
    let library = format!(
        "\
{FORMATTED}
#[rust_analyzer::test]
pub fn one_is_one() {{
    assert_eq!(one(), 1);
}}
"
    );
    let run = Sample::package(&[("src/lib.rs", &library)]).check();
    run.expect(0, "  ·   a change to code that changes no test: src/lib.rs");
}

// Only a macro's caller gives the name here, so any file may be the one. A text that is no Rust is
// left alone.
#[test]
fn r3_a_file_counts_when_only_the_caller_of_a_macro_names_it() {
    let library = format!(
        "\
macro_rules! whole {{
    ($name:expr) => {{
        include!($name)
    }};
}}

pub fn never(n: u32) -> u32 {{
    whole!(\"never\")
}}

{DOUBLE}"
    );
    let run = gate(&tested(&[
        ("src/lib.rs", &library),
        (
            "src/never",
            "if n > 100 {\n    std::process::exit(1)\n} else {\n    n\n}\n",
        ),
        ("src/notes.txt", "Nothing in here is Rust.\n"),
    ]));
    assert_eq!(untested(&run), "src/lib.rs 7 to 9; src/never 1 to 4");
    run.refuses(1, &["coverage"]);
}

// The other side of rows 12 and 13: the compiler works out what a static holds, so no test could run
// it. Nothing takes in `steps.txt`, which reads as Rust.
#[test]
fn chg_2_a_table_that_a_static_takes_in_needs_no_test() {
    let sizes = "\
pub struct Size(pub u32);

impl Size {
    pub const ONE: Self = Self(1);
}

pub static SIZES: [Option<Size>; 2] = include!(\"sizes.in\");
pub const NAMES: &[&str] = &include!(concat!(\"names.\", 2));
pub const FLAGS: [bool; 1] = include!(concat!(\"flags.\", true));
";
    let library = format!("pub mod sizes;\n\n{DOUBLE}");
    let run = gate(&tested(&[
        ("src/lib.rs", &library),
        ("src/sizes.rs", sizes),
        (
            "src/sizes.in",
            "[\n    Some(Size(2)),\n    Some(Size::ONE),\n]\n",
        ),
        ("src/names.2", "[\n    \"one\",\n    \"two\",\n]\n"),
        ("src/flags.true", "[true]\n"),
        (
            "src/steps.txt",
            "if n > 100 {\n    std::process::exit(1)\n}\n",
        ),
    ]));
    run.expect(
        0,
        "coverage: does not apply: the change adds no line of code in Rust, Shell or Python",
    );
}

// Row 30 of docs/wrong-passes.md. The build runs the script's first lines, and nobody gives it the
// arguments for the others. Up to the edition of 2021 cargo takes `[project]` for `[package]`.
#[test]
fn r3_a_build_script_counts_whatever_the_manifest_calls_it() {
    let maker = "\
fn main() {
    println!(\"cargo::rerun-if-changed=maker\");
    if std::env::args().count() > 9 {
        println!(\"cargo::rustc-cfg=never\");
        std::process::exit(1);
    }
}

#[cfg(windows)]
pub fn never(n: u32) -> u32 {
    n
}
";
    let named = manifest().replace("[package]\n", "[package]\nbuild = \"maker\"\n");
    let older = named
        .replace("[package]", "[project]")
        .replace("2024", "2021");
    for manifest in [named, older] {
        let run = gate(&tested(&[("Cargo.toml", &manifest), ("maker", maker)]));
        assert_eq!(untested(&run), "maker 4 to 5, 11");
        run.refuses(1, &["coverage"]);
    }
}

// Row 31 of docs/wrong-passes.md: `never.rs` leads to its code by one link, `deep.rs` by two, and a
// `path` names the link `alias`. No build here is one for Windows.
#[test]
fn r3_rust_behind_a_link_counts_whatever_its_file_is_called() {
    let modules = "\
#[cfg(windows)]
pub mod never;

#[cfg(windows)]
pub mod deep;

#[cfg(windows)]
#[path = \"alias\"]
pub mod alias;
";
    let library = format!("{modules}\n{DOUBLE}");
    let never = "pub fn never(n: u32) -> u32 {\n    n\n}\n";
    let sample = tested(&[
        ("src/lib.rs", &library),
        ("src/never.txt", never),
        ("text/deep.txt", never),
        ("src/alias.txt", never),
    ]);
    link(
        &sample,
        &[
            ("src/never.rs", "never.txt"),
            ("src/deep.rs", "deep.in"),
            ("src/deep.in", "../text/deep.txt"),
            ("src/alias", "alias.txt"),
        ],
    );
    let run = gate(&sample);
    assert_eq!(
        untested(&run),
        "src/alias.txt 2; src/never.txt 2; text/deep.txt 2"
    );
    run.refuses(1, &["coverage"]);
}

// The other side of rows 30 and 31: a test runs what the link leads to, and neither the link to a
// text nor another `build` in the manifest makes Rust of one.
#[test]
fn chg_2_a_link_to_code_that_a_test_ran_needs_nothing_more() {
    let triple = "\
pub fn triple(n: u32) -> u64 {
    u64::from(n) * 3
}

#[cfg(test)]
mod tests {
    #[test]
    fn triples_two() {
        assert_eq!(super::triple(2), 6);
    }
}
";
    let text = "This isn't Rust (and nobody builds it.\n";
    let builds = "\n[package.metadata.pages]\nbuild = \"pages\"\n";
    let sample = tested(&[
        ("Cargo.toml", &(manifest() + builds)),
        ("src/lib.rs", &format!("pub mod triple;\n\n{DOUBLE}")),
        ("shared/triple.txt", triple),
        ("shared/about.txt", text),
        ("pages", text),
    ]);
    link(
        &sample,
        &[
            ("src/triple.rs", "../shared/triple.txt"),
            ("about", "shared/about.txt"),
        ],
    );
    let run = gate(&sample);
    let ran = "coverage: pass: a test ran 6 of 6 changed lines of code (100.0%), and the target is \
               100%. ";
    assert!(
        run.out.lines().any(|line| line.starts_with(ran)),
        "{}",
        run.out
    );
    run.ended(0);
}

fn scripts(change: &[(&str, &str)]) -> Sample {
    scripts_beside(&[], change)
}

/// A test that starts a script and reads that it ended well.
fn starts(script: &str) -> String {
    format!("@test \"{script} starts\" {{\n\trun bash {script} one\n\t[ \"$status\" = 0 ]\n}}\n")
}

// Rows 14 and 15 of docs/wrong-passes.md. The test gives no second argument, so Bash runs nothing
// that stands in one of the parts for it.
#[test]
fn r3_a_command_that_bash_may_pass_over_counts_as_untested() {
    let passed_over = "\
#!/usr/bin/env bash
: \"${2:+$(
	printf never |
		cat
)}\"
: \"${2#\"$(
	printf never
)\"}\"
: \"${2/a/$(
	printf '%s' never \\
		at \\
		all
)}\"
: \"${2:+
$(printf never)
$(printf never)
}\"
if [[ -n $2 && $(
	printf never |
		cat
) ]]; then
	:
fi
case $1 in
one) : ;;
\"$(
	printf never |
		cat
)\") : ;;
esac
";
    let run = gate(&scripts(&[
        ("passed_over.sh", passed_over),
        ("tests/unit/starts.bats", &starts("passed_over.sh")),
    ]));
    assert_eq!(
        untested(&run),
        "passed_over.sh 3 to 4, 7, 10 to 12, 15 to 16, 19 to 20, 22, 27 to 29"
    );
    run.refuses(1, &["coverage"]);
}

#[test]
fn r3_the_commands_in_a_file_name_that_bash_reads_from_count_as_untested() {
    let reads = "\
#!/usr/bin/env bash
: \"$(<\"$(
	if [[ -n $2 ]]; then
		printf never
	fi
	printf /dev/null
)\")\"
";
    let run = gate(&scripts(&[
        ("reads.sh", reads),
        ("tests/unit/starts.bats", &starts("reads.sh")),
    ]));
    assert_eq!(untested(&run), "reads.sh 3 to 4, 6");
    run.refuses(1, &["coverage"]);
}

// The same where no command stands beside the redirection. shellcheck finds fault with that, but main
// may have turned its rule off.
#[test]
fn r3_the_commands_in_the_name_of_a_redirection_alone_count_as_untested() {
    let empties = "\
#!/usr/bin/env bash
if [[ -n $2 ]]; then
	>\"$(
		printf never |
			cat
	)\"
fi
";
    let main = [(".shellcheckrc", "disable=SC2188\n")];
    let change = [
        ("empties.sh", empties),
        ("tests/unit/starts.bats", &starts("empties.sh")),
    ];
    let run = gate(&scripts_beside(&main, &change));
    assert_eq!(untested(&run), "empties.sh 4 to 5");
    run.refuses(1, &["coverage"]);
}

// The other side of rows 14 and 15: a command that stands on the line of what runs it, or that runs
// whenever it does.
#[test]
fn chg_2_an_ordinary_substitution_counts_with_the_command_around_it() {
    let ordinary = "\
#!/usr/bin/env bash
folder() {
	printf /dev
}
printf '%s\\n' \"${1:-$(pwd)}\" \\
	\"${2:-$(folder)}\" \\
	\"${3:-one
two}\"
: \"$(<\"$(
	printf /dev/null |
		cat
)\")\"
if [[ -n $1 &&
	$(pwd) == /* &&
	-z $2 ]]; then
	exit 0
fi
";
    let run = gate(&scripts(&[
        ("ordinary.sh", ordinary),
        ("tests/unit/starts.bats", &starts("ordinary.sh")),
    ]));
    // Each of the five commands counts once, and so does each of the test's two.
    run.expect(
        0,
        "coverage: pass: a test ran 7 of 7 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 20 of 26 ran (76.9%)",
    );
}

// Row 32 of docs/wrong-passes.md, with the other places that such a `$(...)` may stand in. Bash 5.1
// to 5.3 may give the command around one the number of a line in it, whether that line ran or not.
// The test gives no second argument.
#[test]
fn r3_the_last_command_of_a_longer_substitution_counts_as_untested() {
    let last = "\
#!/usr/bin/env bash
first=$([[ -n $2 ]] && printf '%s' never \\
	at \\
	all)
second=$(
	[[ -n $2 ]] && printf '%s' never \\
		at \\
		all
)
printf '%s' \"$first$second\" \"$([[ -n $2 ]] && printf '%s' never \\
	at \\
	all)\"
cat \\
	<([[ -n $2 ]] && printf '%s' never \\
		at \\
		all)
third=$([[ -n $2 ]] &&
	if [[ -n $1 ]]; then
		printf never
	fi)
fourth=$(case $2 in
	one)
		printf never
		;;
	*) : ;;
	esac)
[[ -z $third$fourth ]]
";
    let run = gate(&scripts(&[
        ("last.sh", last),
        ("tests/unit/starts.bats", &starts("last.sh")),
    ]));
    assert_eq!(
        untested(&run),
        "last.sh 3, 6 to 8, 11 to 12, 14 to 15, 18 to 19, 22 to 23, 25"
    );
    run.refuses(1, &["coverage"]);
}

// The other side of row 32: ordinary lines that hold a `$(...)` of two commands.
#[test]
fn chg_2_a_longer_substitution_counts_with_the_command_whose_lines_it_shares() {
    let shares = "\
#!/usr/bin/env bash
folder=$(cd \"$(dirname \"$0\")\" && pwd)
above=$(cd \"$folder/..\" &&
	pwd)
printf '%s\\n' \"$folder\" \\
	\"$(cd \"$above\" && pwd)\"
text=$(printf '%s ' \"$above\" \\
	and \\
	more || true)
[[ -n $text ]]
";
    let run = gate(&scripts(&[
        ("shares.sh", shares),
        ("tests/unit/starts.bats", &starts("shares.sh")),
    ]));
    // A command counts once, and once more where it ends on the line of another. So 1, 2, 2, 2 and 1
    // of the script, and the test's two.
    run.expect(
        0,
        "coverage: pass: a test ran 10 of 10 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 23 of 29 ran (79.3%)",
    );
}

// Row 17 of docs/wrong-passes.md. A project whose main names no second system may have `dod check`
// alone for its gate, so no other run would judge the lines.
#[test]
fn r3_a_change_that_names_a_second_system_has_its_lines_judged_all_the_same() {
    let heading = "## Test layers\n";
    let on =
        |systems: &str| BATS_LAYERS.replace(heading, &format!("{heading}\nSystems: {systems}\n"));
    let (one, both) = (on("linux"), on("linux, macos"));
    let never = "never() {\n\techo never\n}\n";
    for main in [BATS_LAYERS, &one] {
        let main = [("AGENTS.md", main)];
        let change = [("AGENTS.md", &*both), ("lib/never.bash", never)];
        let run = gate(&scripts_beside(&main, &change));
        assert_eq!(untested(&run), "lib/never.bash 2");
        run.refuses(1, &["coverage"]);
    }
}

// Row 45 of docs/wrong-passes.md. The last test runs the script, which reads one file and starts the
// other, so Bash notes the lines that ran in both.
#[test]
fn r3_shell_that_no_test_ran_counts_under_a_name_that_says_nothing_of_it() {
    let script = "#!/usr/bin/env bash\nsource lib/more.txt\nbash lib/started.txt\n";
    let never = "never() {\n\tlocal n=$1\n\tn=$((n + 1))\n\techo \"$n\"\n\treturn 1\n}\n";
    let more = format!("# shellcheck shell=bash\n{never}echo read\n");
    let started = more.replace("read", "started");
    let test = "\
@test \"reads and starts\" {
	run bash more.sh
	[ \"$output\" = $'read\\nstarted' ]
}
";
    let run = gate(&scripts_beside(
        &[],
        &[
            ("more.sh", script),
            ("lib/more.txt", &more),
            ("lib/started.txt", &started),
            ("tests/unit/more.bats", test),
        ],
    ));
    assert_eq!(
        untested(&run),
        "lib/more.txt 3 to 6; lib/started.txt 3 to 6"
    );
    run.refuses(1, &["coverage"]);
}

/// A unit test of Rust that waits for Git, which it starts under a name that no reader of the source
/// knows.
const WAITS: &str = "
#[cfg(test)]
mod waits {
    type Program = std::process::Command;

    fn is_there() -> bool {
        std::thread::sleep(std::time::Duration::from_millis(100));
        Program::new(\"git\").arg(\"--version\").output().is_ok()
    }

    #[test]
    fn for_git() {
        while !is_there() {}
        assert!(is_there());
    }
}
";

// CHG-4 and RUN-3. The tests run a second time with no program on the search path, up to a time
// limit. Neither of these ever ends there, and the gate does. On a busy computer the second run of
// any sample reaches that limit by chance, and the lines behind it are dod's own. So this test stands
// in a layer that counts for coverage, or two runs on one commit would tell two numbers of lines.
#[test]
fn a_unit_test_that_waits_for_a_program_holds_no_gate() {
    let rust = [
        ("src/lib.rs", &*format!("{DOUBLE}{WAITS}")),
        // It has cargo-nextest wait for a slow test for ever.
        (
            ".config/nextest.toml",
            "[profile.default]\nslow-timeout = \"60s\"\n",
        ),
    ];
    let bats = "@test \"waits for git\" {\n\tuntil git --version; do sleep 1; done\n}\n";
    let shell = [("tests/unit/two.bats", bats)];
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
