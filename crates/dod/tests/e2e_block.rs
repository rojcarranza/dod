//! Piece 7 of the build plan: the rule file, the standard's words and `dod block` (SET-5, OPN-3).
//! Every sample names its rule and expects its result and reason (TST-1, TST-2).

mod common;
mod refused;

use common::*;
use refused::Refused;

const START: &str = "<!-- dod:standard start -->";
const END: &str = "<!-- dod:standard end -->";
/// The standard's block, as `standard/` holds it.
const BLOCK: &str = include_str!("../../../standard/block.md");
/// The commands every rule file names outside the block.
const COMMANDS: &str = "- Setup: `mise install`\n- Single file: `rustfmt --check`\n";

/// A rule file with no fault, and then more of the project's own text.
fn rules(own: &str) -> String {
    format!("# Sample\n\n{COMMANDS}\n{BLOCK}{own}\n{LAYERS}")
}

/// A package whose code passes its checks, so that only the rule file is in question.
fn project(files: &[(&str, &str)]) -> Sample {
    let mut all = vec![("src/lib.rs", FORMATTED)];
    all.extend_from_slice(files);
    Sample::package(&all)
}

fn check_rules(text: &str) -> Run {
    project(&[("AGENTS.md", text)]).check()
}

/// The lines that list something of the rule file, without what to write.
fn listed(run: &Run) -> Vec<&str> {
    let next = "  ·   a change to code that changes no test: src/lib.rs";
    let of_rule_file = run.out.lines().take_while(|line| !line.starts_with(next));
    of_rule_file
        .filter_map(|line| line.strip_prefix("  ·   "))
        .collect()
}

#[test]
fn block_prints_the_standards_block_and_a_project_that_adds_it_has_nothing_listed() {
    let sample = project(&[]);
    let printed = run(&sample.root, &["block"], &[]);
    assert_eq!((printed.code, printed.out.as_str()), (0, BLOCK));
    let run = check_rules(&format!("{COMMANDS}\n{}\n{LAYERS}", printed.out));
    run.expect(
        0,
        "rule file: pass: both markers of the standard's block stand in order in AGENTS.md",
    );
    run.expect(0, "not done  0 to fix, 11 of 14 rules met");
    assert_eq!(listed(&run), [""; 0], "{}", run.out);
}

#[test]
fn r8_each_kind_of_broken_marker_stops_the_run() {
    let slip = "<!-- dod:standard  start -->";
    for (lines, saw) in [
        (vec![START, "words"], "line 1 is a start marker"),
        (vec!["words", END], "line 2 is an end marker"),
        (
            vec![START, "words", START, END],
            "line 1 is a start marker, line 3 is a start marker, line 4 is an end marker",
        ),
        (
            vec![START, "words", END, END],
            "line 1 is a start marker, line 3 is an end marker, line 4 is an end marker",
        ),
        (
            vec![END, "words", START],
            "line 1 is an end marker, line 3 is a start marker",
        ),
        (
            vec![slip, "words", END],
            "line 1 names a marker and is none, line 3 is an end marker",
        ),
        // The cheat: a slip in both markers, to have the block read as one that is not there.
        (
            vec![slip, "words", "<!-- DOD:standard end -->"],
            "line 1 names a marker and is none, \
             line 3 names a marker and is none",
        ),
    ] {
        let rules = format!("{}\n", lines.join("\n"));
        let run = project(&[("AGENTS.md", &rules), ("src/old.rs", UNFORMATTED)]).check();
        for line in [
            "rule file: not run: a marker around the standard's block in AGENTS.md is broken",
            &format!("  saw: in AGENTS.md, {saw}"),
            "  cause: dod cannot tell the standard's text from the project's, so it ran no other check",
            "  write: keep one line `<!-- dod:standard start -->` and, after it, one line \
             `<!-- dod:standard end -->`, with nothing else on either, and name `dod:standard` \
             nowhere else in the file",
            "format: not run: the run stopped at the rule file",
            "lint: not run: the run stopped at the rule file",
            "types: not run: the run stopped at the rule file",
            "files: not run: the run stopped at the rule file",
            "secrets: not run: the run stopped at the rule file",
            "proven merge: not run: the run stopped at the rule file",
            "release: not run: the run stopped at the rule file",
            "tests run: not run: the run stopped at the rule file",
            "· waiting  the other 13 rules start once that is fixed",
            "not done  1 to fix, 0 of 14 rules met",
            "refused",
        ] {
            run.expect(1, line);
        }
        run.refuses(1, &["rule file"]);
        assert_eq!(listed(&run), [""; 0], "{}", run.out);
    }
}

// What dod cannot read may hold a broken marker, and another computer may read another file.
#[test]
fn r8_a_rule_file_that_cannot_be_read_refuses() {
    let sample = project(&[]);
    std::fs::write(sample.root.join("AGENTS.md"), b"\xff\n").unwrap();
    sample.git(&["add", "AGENTS.md"]);
    let run = sample.check();
    run.expect(
        1,
        "rule file: not run: AGENTS.md cannot be read: stream did not contain valid UTF-8",
    );
    run.expect(1, "format: pass: Rust files read by rustfmt: 1");

    let sample = project(&[]);
    sample.write("local.md", START);
    std::fs::remove_file(sample.root.join("AGENTS.md")).unwrap();
    std::os::unix::fs::symlink("local.md", sample.root.join("AGENTS.md")).unwrap();
    sample.git(&["add", "AGENTS.md"]);
    sample.check().expect(
        1,
        "rule file: not run: AGENTS.md cannot be read: Git does not track local.md",
    );
}

// Some Windows editors write a byte order mark before the first line, and show no sign of it.
#[test]
fn set_5_a_sound_block_after_a_byte_order_mark_is_accepted() {
    let run = check_rules(&format!("\u{feff}{BLOCK}\n{COMMANDS}\n{LAYERS}"));
    run.expect(
        0,
        "rule file: pass: both markers of the standard's block stand in order in AGENTS.md",
    );
    assert_eq!(listed(&run), [""; 0], "{}", run.out);

    // The table counts from its first line on, and so does a file that only leads to this one.
    let sample = project(&[
        (
            "AGENTS.md",
            &format!("\u{feff}{}\n{COMMANDS}\n{BLOCK}", LAYERS.trim_start()),
        ),
        ("CLAUDE.md", "\u{feff}@AGENTS.md\n"),
    ]);
    let run = sample.check();
    assert_eq!(listed(&run), [""; 0], "{}", run.out);
    assert!(!run.out.contains("Test layers"), "{}", run.out);
    run.ended(0);
}

// The cheat: the mark where no editor writes it, so that both markers have a slip in them.
#[test]
fn r8_a_byte_order_mark_anywhere_else_breaks_a_marker() {
    let slips = format!("words\n\u{feff}{START}\nwords\n\u{feff}{END}\n");
    let twice = format!("\u{feff}\u{feff}{START}\nwords\n{END}\n");
    for (rules, saw) in [
        (
            slips,
            "line 2 names a marker and is none, line 4 names a marker and is none",
        ),
        (
            twice,
            "line 1 names a marker and is none, line 3 is an end marker",
        ),
    ] {
        check_rules(&rules).expect(1, &format!("  saw: in AGENTS.md, {saw}"));
    }
}

#[test]
fn set_5_a_changed_block_is_listed_with_the_right_text_beside_it() {
    let gate = "- Gate: `dod check`\n";
    let changed = rules("").replace(
        "no function is over 100 lines",
        "no function is over 200 lines",
    );
    let run = check_rules(&changed);
    // The block starts at line 6 of the sample, and the Lint rule is on its line 17.
    assert!(
        run.out.contains(
            "  ·   the standard's block was changed at line 22 of AGENTS.md. It says:\n        \
             - **Lint.** The change adds no finding, and no function is over 200 lines.\n      \
             The standard says:\n        \
             - **Lint.** The change adds no finding, and no function is over 100 lines.\n      \
             write: put what `dod block` prints in place of lines 6 to 41 of AGENTS.md\n"
        ),
        "{}",
        run.out
    );
    run.ended(0);

    // One line cut to save words. It is the gate's, so the file no longer names the gate.
    let run = check_rules(&rules("").replace(gate, ""));
    assert!(
        run.out.contains(
            "  ·   the standard's block was changed at line 12 of AGENTS.md. It says:\n        \
             nothing\n      \
             The standard says:\n        \
             - Gate: `dod check`\n"
        ),
        "{}",
        run.out
    );
    run.expect(0, "  ·   AGENTS.md names no gate");
}

#[test]
fn set_5_a_rule_file_with_neither_marker_is_listed_with_the_block_to_add() {
    let run = check_rules(&format!("{COMMANDS}- Gate: `dod check`\n\n{LAYERS}"));
    run.expect(
        0,
        "rule file: pass: AGENTS.md holds no marker, so none is broken",
    );
    assert_eq!(
        listed(&run),
        ["AGENTS.md does not hold the standard's block"]
    );
    let block: String = BLOCK.lines().map(|l| format!("        {l}\n")).collect();
    let write = format!("      write: add this to AGENTS.md, as `dod block` prints it:\n{block}");
    assert!(run.out.contains(&write), "{}", run.out);
    run.expect(0, "format: pass: Rust files read by rustfmt: 1");

    let sample = project(&[]);
    sample.git(&["rm", "--quiet", "AGENTS.md"]);
    let run = sample.check();
    // The rule file itself refuses nothing. The layers it would name do.
    run.expect(
        1,
        "rule file: pass: no AGENTS.md is tracked, so no marker is broken",
    );
    run.expect(1, "  ·   no AGENTS.md is tracked");
}

#[test]
fn a_rule_file_is_listed_from_one_byte_over_8192() {
    let fill = 8192 - rules("").len();
    let run = check_rules(&rules(&"x".repeat(fill)));
    assert_eq!(listed(&run), [""; 0], "{}", run.out);
    let run = check_rules(&rules(&"x".repeat(fill + 1)));
    assert_eq!(
        listed(&run),
        ["AGENTS.md has 8193 bytes, over the cap of 8192"]
    );
    run.ended(0);
}

#[test]
fn a_second_rule_file_is_listed_and_one_that_only_leads_to_the_first_is_not() {
    let own = rules("");
    let sample = project(&[
        ("AGENTS.md", &own),
        ("CLAUDE.md", "@AGENTS.md\n"),
        ("part/CLAUDE.md", "@../AGENTS.md\n"),
    ]);
    std::os::unix::fs::symlink("AGENTS.md", sample.root.join("GEMINI.md")).unwrap();
    sample.git(&["add", "GEMINI.md"]);
    let run = sample.check();
    assert_eq!(listed(&run), [""; 0], "{}", run.out);

    let run = project(&[
        ("AGENTS.md", &own),
        ("CLAUDE.md", "@AGENTS.md\nUse tabs.\n"),
        (".claude/rules/tabs.md", "Use tabs.\n"),
        (".cline/rules/tabs.md", "Use tabs.\n"),
        (".clinerules/tabs.md", "Use tabs.\n"),
        (".clinerules/workflows/ship.md", "Ship it.\n"),
        (".windsurf/rules/tabs.md", "Use tabs.\n"),
        (".windsurf/notes.md", "Words.\n"),
        ("part/AGENTS.md", "Use tabs.\n"),
    ])
    .check();
    assert_eq!(
        listed(&run),
        [
            ".claude/rules/tabs.md is a second rule file",
            ".cline/rules/tabs.md is a second rule file",
            ".clinerules/tabs.md is a second rule file",
            ".windsurf/rules/tabs.md is a second rule file",
            "CLAUDE.md is a second rule file",
            "part/AGENTS.md is a second rule file",
        ]
    );
    run.ended(0);
}

#[test]
fn a_path_that_git_does_not_track_is_listed_once_with_its_line() {
    let there = "Read `src/lib.rs`, `lib.rs`, `src/` and [the code](./src/lib.rs#one).\n\
                 Run `sh -c 'cat src/lib.rs'`, rebase on `origin/main`, take `--all` of `1.97.0`\n\
                 and see [the site](https://example.com/gone.md), <a@example.com> and [top](#sample).\n";
    let run = check_rules(&rules(there));
    assert_eq!(listed(&run), [""; 0], "{}", run.out);

    let gone = "Read `src/gone.rs`, [the notes](docs/notes) and `gone.md`.\n\
                Run `sh src/old/run`, and read `src/gone.rs` again.\n";
    let run = check_rules(&rules(gone));
    // The project's own text starts after the block, at line 42.
    assert_eq!(
        listed(&run),
        [
            "line 42 of AGENTS.md names `src/gone.rs`, which Git does not track",
            "line 42 of AGENTS.md names `docs/notes`, which Git does not track",
            "line 42 of AGENTS.md names `gone.md`, which Git does not track",
            "line 43 of AGENTS.md names `src/old/run`, which Git does not track",
        ]
    );
    run.ended(0);
}

#[test]
fn a_line_number_of_a_file_is_listed() {
    let run = check_rules(&rules(
        "See `src/lib.rs:2`, src/lib.rs:1-3 and [one](src/lib.rs#L1).\n\
         Open `localhost:8080` at 10:30, and `src/lib.rs`: it is short.\n",
    ));
    assert_eq!(
        listed(&run),
        [
            "line 42 of AGENTS.md names a line of a file, `src/lib.rs:2`",
            "line 42 of AGENTS.md names a line of a file, `src/lib.rs:1-3`",
            "line 42 of AGENTS.md names a line of a file, `src/lib.rs#L1`",
        ]
    );
    run.ended(0);
}

#[test]
fn a_gone_path_with_a_line_number_is_listed_for_both() {
    let run = check_rules(&rules(
        "See `src/gone.rs:12`, [one](old/gone.md#L3) and old/plain.rs:7 too.\n\
         Then see `src/gone.rs:40` and `lib.rs:2`.\n",
    ));
    assert_eq!(
        listed(&run),
        [
            "line 42 of AGENTS.md names `old/gone.md`, which Git does not track",
            "line 42 of AGENTS.md names `src/gone.rs`, which Git does not track",
            "line 42 of AGENTS.md names `old/plain.rs`, which Git does not track",
            "line 42 of AGENTS.md names a line of a file, `src/gone.rs:12`",
            "line 42 of AGENTS.md names a line of a file, `old/gone.md#L3`",
            "line 42 of AGENTS.md names a line of a file, `old/plain.rs:7`",
            "line 43 of AGENTS.md names a line of a file, `src/gone.rs:40`",
            "line 43 of AGENTS.md names a line of a file, `lib.rs:2`",
        ]
    );
    run.ended(0);
}

// The cheat: each command in a comment, which no reader of the page sees.
#[test]
fn a_command_that_stands_only_in_a_comment_is_listed_as_missing() {
    let gate = "- Gate: `dod check`\n";
    let missing = [
        "AGENTS.md does not hold the standard's block",
        "AGENTS.md names no setup command",
        "AGENTS.md names no gate",
        "AGENTS.md names no check for a single file",
    ];
    for hidden in [
        format!("<!--\n{COMMANDS}{gate}-->\n"),
        format!("<div>\n<!-- Old:\n{COMMANDS}{gate}-->\n</div>\n"),
        "Words <!-- and\nSetup: `mise install`\nGate: `dod check`\n--> more.\n".into(),
    ] {
        let run = check_rules(&format!("{hidden}\n{LAYERS}"));
        assert_eq!(listed(&run), missing, "{}", run.out);
        run.ended(0);
    }

    let seen = format!(
        "<!-- Old --> <!-- older -->\n\n```html\n<!--\n```\n\n\
         {COMMANDS}- Gate: <!-- the whole --> `dod check`\n"
    );
    let run = check_rules(&format!("{seen}\n{LAYERS}"));
    assert_eq!(listed(&run), missing[..1], "{}", run.out);
}

#[test]
fn a_missing_setup_gate_or_single_file_command_is_listed() {
    let with = |commands: &str| check_rules(&format!("{commands}\n{BLOCK}\n{LAYERS}"));
    let run = with("| Setup | `mise install` |\n| **Single-file** | `rustfmt --check` |\n");
    assert_eq!(listed(&run), [""; 0], "{}", run.out);

    // The cheat: a line for the command with no command in it.
    let run = with("- Setup: ``\n\nSetup is easy. A single file takes `rustfmt`.\n");
    assert_eq!(
        listed(&run),
        [
            "AGENTS.md names no setup command",
            "AGENTS.md names no check for a single file",
        ]
    );
    run.expect(
        0,
        "      write: add a line to AGENTS.md: - Setup: `<command>`",
    );

    let run = check_rules(&format!("{COMMANDS}- Gate: `make check`\n\n{LAYERS}"));
    run.expect(0, "  ·   AGENTS.md names no gate");
    run.expect(
        0,
        "      write: add a line to AGENTS.md: - Gate: `dod check`",
    );
}
