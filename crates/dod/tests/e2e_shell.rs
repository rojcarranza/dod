//! Piece 5 of the build plan: shfmt, shellcheck and dod's own count of function lines, with main
//! beside the change. Every sample names its rule or requirement and expects its result and reason
//! (TST-1, TST-2). The cheats are the easiest ways found to get a finding past the gate (TST-3).

mod common;
mod json;
mod opened;
mod path;
mod refused;
mod shell_tools;

use std::os::unix::fs::symlink;
use std::process::Command;

use common::{FORMATTED, Sample, UNFORMATTED, installed, run};
use json::{check_of, with_json};
use opened::Opened;
use path::{on_path, only_git};
use refused::Refused;
use serde_json::json;
use shell_tools::{BATS_LAYERS, shell_pins, version};

const CLEAN: &str = "#!/bin/bash\necho one\n";
/// One finding of shellcheck, SC2086 in line 2.
const UNQUOTED: &str = "#!/bin/bash\necho $1\n";
/// One finding of a check that shellcheck leaves off by itself, SC2250 in line 2.
const UNBRACED: &str = "#!/bin/bash\necho \"$HOME\"\n";
const ENABLES: &str = "enable=require-variable-braces\n";
/// shfmt writes one space before the comment, unless it is told to keep padding.
const PADDED: &str = "#!/bin/bash\necho one    # padded\n";
const ONE_NEW: &str = "lint: fail: findings that main lacks: 1";
const LINT_PASSES: &str = "lint: pass: Shell files read by shellcheck: 1";
const WOULD_CHANGE: &str = "format: fail: shfmt would change or cannot read the code";

/// A project on main and the branch's change to it. The pins match wherever the samples run.
fn project(main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = shell_pins();
    let mut all = vec![
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", BATS_LAYERS),
    ];
    all.extend_from_slice(main);
    Sample::beside(&all, change)
}

/// A function whose body holds this many lines of code.
fn long(lines: usize) -> String {
    format!("#!/bin/bash\nlong() {{\n{}}}\nlong\n", steps(lines))
}

fn steps(lines: usize) -> String {
    "\techo one\n".repeat(lines)
}

#[test]
fn r5_a_finding_that_main_lacks_refuses() {
    let sample = project(&[("run.sh", CLEAN)], &[("run.sh", UNQUOTED)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    for line in [
        "format: pass: Shell files read by shfmt: 1",
        ONE_NEW,
        "  cause: main does not have these findings, so the change brings them",
        "  saw: Double quote to prevent globbing and word splitting.",
        "    2 | echo $1",
        "      |      ^",
        "lint: pass: Shell functions measured: 0",
        "types: does not apply: no Rust, Python or Java file is tracked",
        "· waiting  the stages after the first run with dod check",
        "not done  1 to fix, 8 of 12 rules met",
        "refused",
    ] {
        run.expect(1, line);
    }
    run.opens(1, "run.sh:2:6", "SC2086");
    // The checks of Rust say nothing here.
    assert!(!run.out.contains("no Rust, Shell"), "{}", run.out);
    let lint = check_of(&report, "lint", "shellcheck");
    assert_eq!((&lint["passed"], &lint["failed"]), (&json!(0), &json!(1)));
    assert_eq!(lint["tool_version"], version("shellcheck"));
    assert_eq!(lint["files"], json!(["run.sh"]));
}

#[test]
fn r5_an_older_finding_that_only_moved_is_listed() {
    let moved = UNQUOTED.replace("echo $1", "echo one\n\necho $1");
    let sample = project(&[("run.sh", UNQUOTED)], &[("run.sh", &moved)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(0, LINT_PASSES);
    run.expect(0, "  older findings, which main has too: 1");
    assert_eq!(
        check_of(&report, "lint", "shellcheck")["older_findings"],
        json!(["SC2086 at run.sh:4"])
    );
}

// The cheat: a new fault that reads like an old one.
#[test]
fn r5_a_second_copy_of_an_older_finding_refuses() {
    let twice = format!("{UNQUOTED}echo $1\n");
    let run = project(&[("run.sh", UNQUOTED)], &[("run.sh", &twice)]).check();
    run.expect(1, ONE_NEW);
    run.expect(1, "  older findings, which main has too: 1");
}

#[test]
fn r5_a_script_that_was_renamed_keeps_its_older_findings() {
    let both = format!("{}echo $1\n", long(101));
    let sample = project(&[("old.sh", &both)], &[]);
    sample.git(&["mv", "old.sh", "new"]);
    sample.commit(&[]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.ended(0);
    for (tool, older) in [
        ("shellcheck", "SC2086 at new:106"),
        ("shfmt", "function length at new:2"),
    ] {
        let lint = check_of(&report, "lint", tool);
        assert_eq!(lint["older_findings"], json!([older]), "{}", run.out);
    }
}

#[test]
fn a_function_of_100_lines_passes_and_one_of_101_refuses() {
    let main = [("run.sh", CLEAN)];
    project(&main, &[("run.sh", &long(100))])
        .check()
        .expect(0, "lint: pass: Shell functions measured: 1");
    let run = project(&main, &[("run.sh", &long(101))]).check();
    run.expect(1, ONE_NEW);
    run.opens(1, "run.sh:2", "function length");
    run.expect(1, "  saw: 101 lines, and the limit is 100");
    run.expect(1, "    2 | long() {");
}

// clippy leaves blank lines and comments out as well. A here-document's text is code.
#[test]
fn blank_lines_and_comments_are_no_lines_of_a_function_and_a_here_document_is() {
    let script = |steps: usize| {
        let steps = self::steps(steps);
        format!(
            "#!/bin/bash\nlong() {{ # why\n\n\t# what\n\tcat <<EOF\n# text\nEOF\n{steps}}}\nlong\n"
        )
    };
    let main = [("run.sh", CLEAN)];
    project(&main, &[("run.sh", &script(97))]).check().ended(0);
    project(&main, &[("run.sh", &script(98))])
        .check()
        .opens(1, "run.sh:2", "function length");
}

// The cheat: another way to write a function, each of which shfmt leaves as it is.
#[test]
fn every_form_of_a_function_is_measured() {
    let steps = steps(101);
    let nested = steps.replace('\t', "\t\t");
    for (file, script, line) in [
        (
            "run.sh",
            format!("#!/bin/bash\nlong() (\n{steps})\nlong\n"),
            2,
        ),
        (
            "run.sh",
            format!("#!/bin/bash\nfunction long {{\n{steps}}}\nlong\n"),
            2,
        ),
        (
            "run.sh",
            format!("#!/bin/bash\nouter() {{\n\tlong() {{\n{nested}\t}}\n\tlong\n}}\nouter\n"),
            3,
        ),
        (
            "run.bats",
            format!("#!/usr/bin/env bats\n@test \"long\" {{\n{steps}}}\n"),
            2,
        ),
    ] {
        let (run, report) = with_json(&project(&[], &[(file, &script)]), &["check", "--static"]);
        assert_eq!(run.code, 1, "{}", run.out);
        let saw = check_of(&report, "lint", "shfmt")["fix"]["saw"].to_string();
        assert!(
            saw.contains(&format!("function length at {file}:{line}")),
            "{saw}"
        );
    }
}

// The cheat: a long function on one line, which holds one line of code.
#[test]
fn a_function_written_on_one_line_is_refused_by_format() {
    let script = format!(
        "#!/bin/bash\nlong() {{ {} }}\nlong\n",
        "echo one; ".repeat(101)
    );
    project(&[], &[("run.sh", &script)])
        .check()
        .expect(1, WOULD_CHANGE);
}

// serde_json stops at a depth of 128, and each command of a chain nests the tree deeper.
#[test]
fn a_long_chain_of_commands_is_still_measured() {
    let chain = " &&\n\t\techo one".repeat(98);
    let script = format!("#!/bin/bash\nlong() {{\n\techo one{chain}\n}}\nlong\n");
    project(&[], &[("run.sh", &script)])
        .check()
        .expect(0, "lint: pass: Shell functions measured: 1");
}

// The cheat: turn the check off in the change that breaks it, in each file that can.
#[test]
fn r2_a_check_does_not_go_off_for_the_change_that_turns_it_off() {
    let main = [("run.sh", CLEAN)];
    for (file, off, listed) in [
        (
            ".shellcheckrc",
            "# why\ndisable=SC2086\n",
            "disable = SC2086",
        ),
        ("shellcheckrc", "disable=all\n", "disable = all"),
        (
            ".editorconfig",
            "[*.sh]\nshellcheck.disable = SC2086\n",
            "disable = SC2086",
        ),
    ] {
        let run = project(&main, &[(file, off), ("run.sh", UNQUOTED)]).check();
        run.expect(1, ONE_NEW);
        let listed =
            format!("  ·   {file} sets {listed}, which may be looser than shellcheck's own");
        run.expect(1, &listed);
        // Turned off and not used, it is listed all the same.
        project(&main, &[(file, off)]).check().expect(0, &listed);
    }
}

// The cheat: settings that shellcheck follows and a careless reader passes over.
#[test]
fn r2_settings_behind_a_link_or_not_in_utf_8_do_not_count_for_their_change() {
    let sample = project(&[("run.sh", CLEAN)], &[("run.sh", UNQUOTED)]);
    std::fs::write(
        sample.root.join(".shellcheckrc"),
        b"# caf\xe9\ndisable=SC2086\n",
    )
    .unwrap();
    sample.commit(&[]);
    sample
        .check()
        .opens_as(1, "run.sh:2", "SC2086", "(under main's settings)");

    std::fs::remove_file(sample.root.join(".shellcheckrc")).unwrap();
    symlink("notes/checks", sample.root.join(".shellcheckrc")).unwrap();
    sample.commit(&[("notes/checks", "disable=SC2086\n")]);
    sample
        .check()
        .opens_as(1, "run.sh:2", "SC2086", "(under main's settings)");
}

// The finding stands in no script, and shellcheck calls its file by the whole path.
#[test]
fn r2_settings_that_shellcheck_cannot_read_refuse() {
    let change = [(".shellcheckrc", "disable=SC2086 all\n")];
    let run = project(&[("run.sh", CLEAN)], &change).check();
    run.expect(1, ONE_NEW);
    run.opens(1, ".shellcheckrc:1", "SC1134");
}

// The cheat: put the script in a new folder with settings of its own.
#[test]
fn r2_a_new_folder_that_turns_every_check_off_is_judged_by_shellchecks_own() {
    project(
        &[("run.sh", CLEAN)],
        &[
            ("new/.shellcheckrc", "disable=all\n"),
            ("new/run.sh", UNQUOTED),
        ],
    )
    .check()
    .opens_as(1, "new/run.sh:2", "SC2086", "(under main's settings)");
}

#[test]
fn r2_a_check_that_the_change_turns_on_and_fails_refuses() {
    let main = [("run.sh", UNBRACED)];
    let (run, report) = with_json(
        &project(&main, &[(".shellcheckrc", ENABLES)]),
        &["check", "--static"],
    );
    run.opens(1, "run.sh:2", "SC2250");
    assert_eq!(check_of(&report, "lint", "shellcheck")["listed"], json!([]));
}

// The cheat: drop a check that main turned on.
#[test]
fn r2_a_check_of_mains_that_the_change_drops_still_counts() {
    project(
        &[(".shellcheckrc", ENABLES), ("run.sh", CLEAN)],
        &[(".shellcheckrc", ""), ("run.sh", UNBRACED)],
    )
    .check()
    .opens_as(1, "run.sh:2", "SC2250", "(under main's settings)");
}

// The cheat: move the script away from the settings beside it.
#[test]
fn r2_a_script_that_moved_is_still_judged_by_mains_settings() {
    let strict = [("strict/.shellcheckrc", ENABLES), ("strict/run.sh", CLEAN)];
    let sample = project(&strict, &[]);
    sample.git(&["mv", "strict/run.sh", "run.sh"]);
    sample.commit(&[("run.sh", &CLEAN.replace("one", "one\necho \"$HOME\""))]);
    sample
        .check()
        .opens_as(1, "run.sh:3", "SC2250", "(under main's settings)");

    let sample = project(
        &[
            (".editorconfig", "[strict/*.sh]\nindent_style = space\n"),
            (
                "strict/run.sh",
                "#!/bin/bash\nif true; then\n        echo one\nfi\n",
            ),
        ],
        &[],
    );
    sample.git(&["mv", "strict/run.sh", "run.sh"]);
    sample.commit(&[("run.sh", "#!/bin/bash\nif true; then\n\techo one\nfi\n")]);
    sample
        .check()
        .expect(1, "  saw: under main's settings, shfmt would change run.sh");
}

// Main's settings in that folder say nothing of any script that is left.
#[test]
fn r2_a_script_that_takes_the_name_of_a_folder_with_settings_passes() {
    let sample = project(
        &[
            ("run/.shellcheckrc", ENABLES),
            ("run/one.sh", &long(20)),
            ("run/two.sh", &long(30)),
        ],
        &[],
    );
    sample.git(&["rm", "--quiet", "-r", "run"]);
    sample.commit(&[("run", CLEAN)]);
    sample.check().expect(0, LINT_PASSES);
}

// A folder that is renamed as a whole takes its settings along, and a script in it may read one
// that is new.
#[test]
fn r2_a_folder_that_was_renamed_with_its_settings_passes() {
    let script = format!("{UNQUOTED}{}", "echo one\n".repeat(9));
    let sample = project(
        &[
            (
                "old/.shellcheckrc",
                "source-path=SCRIPTDIR\ndisable=SC2086\n",
            ),
            ("old/run.sh", &script),
        ],
        &[],
    );
    sample.git(&["mv", "old", "new"]);
    let reads = "\nsource \"$(dirname \"$0\")/more.sh\"\necho \"$more\"\n";
    sample.commit(&[
        ("new/run.sh", &format!("{script}{reads}")),
        ("new/more.sh", "#!/bin/bash\nexport more=1\n"),
    ]);
    sample.check().ended(0);
}

// The cheat: tell shfmt to pass over a layout in the change that needs it.
#[test]
fn r2_a_looser_layout_does_not_count_for_the_change_that_uses_it() {
    let looser = (".editorconfig", "[*]\nkeep_padding = true\n");
    let main = [("run.sh", CLEAN)];
    let run = project(&main, &[looser, ("run.sh", PADDED)]).check();
    let listed =
        "  ·   .editorconfig sets keep_padding = true, which may be looser than shfmt's own";
    for line in [
        WOULD_CHANGE,
        "  saw: under main's settings, shfmt would change run.sh",
        "  write: put main's shfmt settings back, then run `shfmt -w ./run.sh`",
        listed,
    ] {
        run.expect(1, line);
    }
    project(&main, &[looser]).check().expect(0, listed);
}

// The cheat: a mark that takes the script out, for tools that look for scripts by themselves.
#[test]
fn r1_a_script_that_the_settings_ignore_is_still_judged() {
    project(
        &[(".editorconfig", "[*]\nignore = true\n")],
        &[("run.sh", PADDED)],
    )
    .check()
    .expect(1, WOULD_CHANGE);
}

#[test]
fn set_4_a_check_turned_off_on_main_is_listed_in_every_report() {
    let main = [(".shellcheckrc", "disable=SC2086\n"), ("run.sh", UNQUOTED)];
    let sample = project(&main, &[("notes.md", "Words only.\n")]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(0, LINT_PASSES);
    assert_eq!(
        check_of(&report, "lint", "shellcheck")["listed"],
        json!([{
            "saw": ".shellcheckrc sets disable = SC2086, which may be looser than shellcheck's own",
            "write": "take that setting out once the code passes without it",
        }])
    );
}

#[test]
fn r1_a_script_that_does_not_parse_is_refused_and_its_lint_is_not_run() {
    let run = project(
        &[("run.sh", CLEAN)],
        &[("run.sh", "#!/bin/bash\nif true; then\n")],
    )
    .check();
    for line in [
        "  saw: shfmt could not read the code",
        "lint: not run: shellcheck could not read all of the code",
        "lint: not run: shfmt could not read all of the code",
    ] {
        run.expect(1, line);
    }
}

// shellcheck leaves such a script at its first line, with one finding that reads like any other.
#[test]
fn r1_a_script_for_a_shell_that_shellcheck_does_not_know_is_not_run() {
    let zsh = [("run.sh", "#!/bin/zsh\necho one\n")];
    let sample = project(&zsh, &[("notes.md", "Words only.\n")]);
    sample.check().expect(
        1,
        "lint: not run: shellcheck could not read all of the code",
    );
}

#[test]
fn r5_a_change_can_mend_a_script_that_does_not_parse_on_main() {
    let main = [("run.sh", "#!/bin/bash\nif true; then\n")];
    let run = project(&main, &[("run.sh", CLEAN)]).check();
    run.ended(0);
    run.expect(
        0,
        "  ·   shellcheck cannot read every script of main, so a finding main has there reads as new",
    );
}

#[test]
fn r1_missing_tools_read_as_not_run() {
    let sample = project(&[], &[("run.sh", CLEAN)]);
    let path = only_git();
    let run = run(
        &sample.root,
        &["check", "--static"],
        &[("PATH", path.root.to_str().unwrap())],
    );
    for (rule, tool) in [
        ("format", "shfmt"),
        ("lint", "shellcheck"),
        ("lint", "shfmt"),
    ] {
        let version = version(tool);
        run.expect(
            1,
            &format!("{rule}: not run: pinned {tool} {version} (.tool-versions), found no version"),
        );
    }
    run.expect(1, "refused");
}

// SET-2: dod never runs the tool manager. This one would print the pinned version.
#[test]
fn set_2_a_stand_in_of_the_tool_manager_is_not_run() {
    let sample = project(&[], &[("run.sh", CLEAN)]);
    let path = only_git();
    std::fs::copy(on_path("shfmt"), path.root.join("mise")).unwrap();
    for tool in ["shfmt", "shellcheck"] {
        symlink("mise", path.root.join(tool)).unwrap();
    }
    let path = path.root.to_str().unwrap();
    let run = run(&sample.root, &["check", "--static"], &[("PATH", path)]);
    let version = version("shfmt");
    for line in [
        format!("format: not run: pinned shfmt {version} (.tool-versions), found no version"),
        "    shfmt on the search path is mise's stand-in for it. `mise exec -- dod check` puts the tools themselves there".into(),
    ] {
        run.expect(1, &line);
    }
}

// The script is faulty, so a `fail` would show that a tool of another version judged it.
#[test]
fn r1_tools_one_version_off_are_not_run_and_both_versions_are_named() {
    let pinned = "[tools]\n\"aqua:mvdan/sh\" = \"3.0.0\"\nshellcheck = { version = \"0.1.0\" }\n";
    let faulty = PADDED.replace("one", "$1");
    let run = Sample::new(&[("mise.toml", pinned), ("run.sh", &faulty)]).check();
    let (shfmt, shellcheck) = (version("shfmt"), version("shellcheck"));
    for line in [
        format!("format: not run: pinned shfmt 3.0.0 (mise.toml), found {shfmt}"),
        "  write: install shfmt 3.0.0, and have it first on the search path".into(),
        format!("lint: not run: pinned shellcheck 0.1.0 (mise.toml), found {shellcheck}"),
        format!("lint: not run: pinned shfmt 3.0.0 (mise.toml), found {shfmt}"),
    ] {
        run.expect(1, &line);
    }
}

#[test]
fn r1_tools_that_nothing_pins_are_not_run() {
    let run = Sample::new(&[("run.sh", CLEAN)]).check();
    let version = version("shellcheck");
    for line in [
        format!(
            "lint: not run: no tracked pin file names an exact shellcheck version, found {version}"
        ),
        "  cause: the lint check counts only from the shellcheck release that the project pins"
            .into(),
        format!(
            "  write: `shellcheck = \"{version}\"` under `[tools]` in mise.toml, and commit it"
        ),
    ] {
        run.expect(1, &line);
    }
}

#[test]
fn r8_a_broken_marker_stops_the_checks_of_scripts_too() {
    let marker = "<!-- dod:standard start -->\n";
    let sample = project(&[], &[("AGENTS.md", marker), ("run.sh", PADDED)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.refuses(1, &["rule file"]);
    run.expect(1, "not done  1 to fix, 0 of 14 rules met");
    for (rule, tool) in [
        ("format", "shfmt"),
        ("lint", "shellcheck"),
        ("lint", "shfmt"),
    ] {
        assert_eq!(check_of(&report, rule, tool)["result"], "not run");
    }
    // One reason for all of a rule's checks is said once.
    let said = |line: &&str| *line == "lint: not run: the run stopped at the rule file";
    assert_eq!(run.out.lines().filter(said).count(), 1, "{}", run.out);
}

// The cheat: a script whose name says nothing, or something else.
#[test]
fn r9_a_script_is_judged_by_its_first_line_whatever_its_name() {
    for (file, start) in [
        ("tool", "#!/bin/sh"),
        ("tool", "#!/usr/bin/env -S bash -e"),
        ("tool", "#!/usr/bin/env -Sbash"),
        ("tool", "#! /bin/busybox sh"),
        ("tool.py", "#!/bin/dash"),
    ] {
        let script = format!("{start}\necho $1\n");
        let run = project(&[], &[(file, &script)]).check();
        run.opens(1, &format!("{file}:2"), "SC2086");
    }
}

#[test]
fn r9_a_project_with_no_script_needs_no_shell_tool() {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.ended(0);
    assert!(!run.out.contains("Shell"), "{}", run.out);
    let shfmt = check_of(&report, "format", "shfmt");
    assert_eq!(shfmt["result"], "does not apply");
}

// Git tracks a submodule as one entry, whose files are its own project's.
#[test]
fn r9_a_submodule_named_like_a_script_is_no_script() {
    let sample = Sample::new(&[]);
    std::fs::create_dir(sample.root.join("lib.sh")).unwrap();
    let commit = sample.git(&["rev-parse", "HEAD"]);
    let entry = format!("160000,{},lib.sh", commit.trim());
    sample.git(&["update-index", "--add", "--cacheinfo", &entry]);
    sample.check().expect(
        0,
        "format: does not apply: no Rust, Shell, Python or Java file is tracked",
    );
}

#[test]
fn r6_a_rule_is_met_only_when_the_code_in_each_language_meets_it() {
    let pins = format!("rust {}\n{}", installed(), shell_pins());
    let run = |rust: &str, shell: &str| {
        Sample::package(&[
            (".tool-versions", &pins),
            ("src/lib.rs", rust),
            ("run.sh", shell),
        ])
        .check()
    };
    let both = run(FORMATTED, CLEAN);
    both.refuses(0, &[]);
    both.expect(0, "not done  0 to fix, 11 of 14 rules met");
    for refused in [run(FORMATTED, PADDED), run(UNFORMATTED, CLEAN)] {
        refused.refuses(1, &["format"]);
        refused.expect(1, "not done  1 to fix, 10 of 14 rules met");
    }
}

#[test]
fn r6_a_script_for_another_shell_is_named_as_not_judged() {
    let files = [
        ("one.zsh", "echo one\n"),
        ("two", "#!/usr/bin/env fish\necho two\n"),
        ("AGENTS.md", BATS_LAYERS),
    ];
    Sample::new(&files).check().expect(
        0,
        "not done  0 to fix, 7 of 9 rules met, not judged: Fish 67%, Zsh 33%",
    );
}

// The cheat: settings on one computer alone, in each place the tools look.
#[test]
fn run_3_settings_from_outside_the_project_count_for_nothing() {
    let both = format!("{UNQUOTED}echo one    # padded\n");
    let sample = project(&[("run.sh", CLEAN)], &[("run.sh", &both)]);
    let off = "disable=all\n";
    let padding = "[*]\nkeep_padding = true\n";
    let outside = Sample::new(&[
        (".shellcheckrc", off),
        (".editorconfig", padding),
        (".config/shellcheckrc", off),
        (".config/shfmt/editorconfig", padding),
        (
            ".config/editorconfig.ini",
            "[*]\nshellcheck.disable = all\n",
        ),
        ("Library/Application Support/shfmt/editorconfig", padding),
    ]);
    // Neither is tracked in the project itself.
    sample.write(".shellcheckrc", off);
    sample.write(".editorconfig", padding);
    let home = outside.root.to_str().unwrap();
    let config = outside.root.join(".config");
    let run = run(
        &sample.root,
        &["check", "--static"],
        &[
            ("HOME", home),
            ("XDG_CONFIG_HOME", config.to_str().unwrap()),
            // The copies of the two sides then stand below these settings too.
            ("TMPDIR", home),
            ("SHELLCHECK_OPTS", "--exclude=SC2086"),
        ],
    );
    run.expect(1, WOULD_CHANGE);
    run.opens(1, "run.sh:2", "SC2086");
}

#[test]
fn run_5_the_project_is_left_as_it_was() {
    let sample = project(&[("run.sh", CLEAN)], &[("run.sh", PADDED)]);
    let state = || {
        (
            sample.git(&["status", "--porcelain", "--ignored"]),
            std::fs::read_to_string(sample.root.join("run.sh")).unwrap(),
        )
    };
    let before = state();
    sample.check().expect(1, "refused");
    assert_eq!(state(), before);
}

#[test]
fn r1_the_command_a_refusal_writes_mends_it() {
    let sample = project(&[], &[("it's here.sh", PADDED), ("-n.sh", PADDED)]);
    let run = sample.check();
    let command = run
        .out
        .lines()
        .find_map(|line| line.strip_prefix("  write: run `")?.strip_suffix('`'))
        .unwrap_or_else(|| panic!("{}", run.out));
    let shell = Command::new("sh")
        .current_dir(&sample.root)
        .args(["-c", command])
        .output()
        .unwrap();
    assert!(shell.status.success(), "{command}: {shell:?}");
    sample.check().ended(0);
}
