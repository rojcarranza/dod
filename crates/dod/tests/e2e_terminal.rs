//! Piece 38 of the build plan on a real terminal: the full-screen list that the owner chose on
//! Dec 26, 2026, the numbered list that it leaves behind, the line that says what dod is doing,
//! and color (RPT-1, RUN-4).

mod common;
mod window;

use std::path::Path;

use common::*;
use window::Window;

const DOWN: &str = "\u{1b}[B";
const UP: &str = "\u{1b}[A";
const ESCAPE: &str = "\u{1b}";

/// A finding of clippy at a line, and a file over 1,000 lines.
fn two() -> Sample {
    let lib = "pub fn one() -> u32 {\n    return 1;\n}\n";
    Sample::package(&[
        ("src/lib.rs", lib),
        ("src/long.rs", &"// one\n".repeat(1001)),
    ])
}

fn open(
    sample: &Sample,
    args: &[&str],
    (columns, rows): (u16, u16),
    env: &[(&str, &str)],
) -> Window {
    let mut dod = dod(&sample.root, args);
    for name in ["NO_COLOR", "VISUAL", "EDITOR"] {
        dod.env_remove(name);
    }
    dod.env("TERM", "xterm-256color").envs(env.iter().copied());
    Window::open(dod, columns, rows)
}

const FIRST: &str = "\
dod  2 to fix, 9 of 14 rules met, 6 noted

>  1  lint   src/lib.rs:2:5  unneeded `return` statement
   2  files  src/long.rs     1,001 lines, and the limit is 1,000
────────────────────────────────────────────────────────────────────────────────
  2 |     return 1;
    |     ^^^^^^^^
    |
  help: remove `return`
    |
  2 -     return 1;
  2 +     1

  saw: unneeded `return` statement
  cause: main does not have these findings, so the change brings them
  write: mend it, then run `dod check` again
  asks: A change adds no finding of the linter, and no function over 100
    lines.





up and down move   Enter opens it whole   q quits   o opens your editor there";

const SECOND: &str = "\
dod  2 to fix, 9 of 14 rules met, 6 noted

   1  lint   src/lib.rs:2:5  unneeded `return` statement
>  2  files  src/long.rs     1,001 lines, and the limit is 1,000
────────────────────────────────────────────────────────────────────────────────
  saw: 1,001 lines, and the limit is 1,000
  cause: a change takes no code file over 1,000 lines, and main has none this
    long there
  write: split the file by what its parts are for, until each has at most
    1,000 lines
  asks: Code files stay small, and no built binary is kept in the project.












up and down move   Enter opens it whole   q quits   o opens your editor there";

#[test]
fn run_4_arrow_keys_move_through_the_issues_and_the_list_stays_behind() {
    let sample = two();
    let mut window = open(&sample, &["check", "--static"], (80, 24), &[]);
    window.becomes(FIRST);
    window.press(DOWN);
    window.becomes(SECOND);
    // There is nothing after the last one.
    window.press(DOWN);
    window.press(UP);
    window.becomes(FIRST);
    window.press("q");

    let (code, left) = window.end();
    let [change, main] =
        ["HEAD", "main"].map(|name| sample.git(&["rev-parse", name])[..7].to_string());
    let (title, left) = left.split_once('\n').unwrap();
    // Without the working line, which came before it on the same row.
    assert!(
        title.starts_with(&format!("change {change} beside main {main}, checked in ")),
        "{title}"
    );
    assert_eq!(
        (code, left),
        (
            1,
            "
✓ met      rule file, honest tests, fixes bring tests, format, types, secrets,
           proven merge, exceptions, release
· noted    6 that refuse nothing: dod show noted
· waiting  the stages after the first run with dod check

✗ lint  1 to fix
   1  src/lib.rs:2:5  unneeded `return` statement

✗ files  1 to fix
   2  src/long.rs  1,001 lines, and the limit is 1,000

not done  2 to fix, 9 of 14 rules met"
        )
    );
    assert!(
        window.raw.contains("checking lint with clippy, "),
        "{:?}",
        window.raw
    );
    assert!(window.raw.contains("\u{1b}[31m"), "{:?}", window.raw);
}

/// One finding of rustfmt, on the first line of `src/lib.rs`.
fn unformatted() -> Sample {
    let pin = format!("rust {}\n", installed());
    let main = [
        ("Cargo.toml", MANIFEST),
        (".tool-versions", &pin),
        ("src/lib.rs", FORMATTED),
    ];
    Sample::beside(&main, &[("src/lib.rs", UNFORMATTED)])
}

/// Stands in for an editor at this path, under a name that dod knows, and writes what it was told
/// to open to the file that `TOLD` names.
fn put_editor(at: &Path) {
    let editor = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/window/vim");
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(editor, at).unwrap();
}

#[test]
fn run_4_an_issue_opens_whole_and_in_the_editor() {
    let sample = unformatted();
    sample.check().expect(1, "refused");
    sample.write("README.md", "# Another sample\n");
    sample.git(&["add", "README.md"]);

    // The first folder of dod's search path.
    let programs = sample.root.with_extension("github");
    put_editor(&programs.join("vim"));
    let told = programs.join("told");
    let env = [("EDITOR", "vim"), ("TOLD", told.to_str().unwrap())];
    let mut window = open(&sample, &["show"], (80, 12), &env);
    window.becomes(SHORT);

    window.press("\r");
    window.becomes(WHOLE);
    window.press(DOWN);
    window.becomes(WHOLE_LOWER);
    window.press(ESCAPE);
    window.becomes(SHORT);

    window.press("o");
    window.until("opened src/lib.rs:1 in your editor");
    assert_eq!(std::fs::read_to_string(&told).unwrap(), "+1 ./src/lib.rs\n");
    window.press("q");
    assert_eq!(window.end().0, 0);
}

/// A shell reads the editor's command, and a path with a space in it has to be quoted there. The
/// file still has to open at its line.
#[test]
fn run_4_an_editor_whose_path_has_a_space_opens_at_the_line() {
    let sample = unformatted();
    sample.check().expect(1, "refused");
    let programs = sample.root.with_extension("github");
    let vim = programs.join("My Tools/vim");
    let code = programs.join("Visual Studio Code.app/Contents/Resources/app/bin/code");
    put_editor(&vim);
    put_editor(&code);
    let (vim, code) = (vim.to_str().unwrap(), code.to_str().unwrap());

    let told = programs.join("told");
    for (variable, command, opened) in [
        ("EDITOR", format!("'{vim}'"), "+1 ./src/lib.rs\n"),
        (
            "VISUAL",
            format!("\"{code}\" --wait"),
            "--wait --goto ./src/lib.rs:1\n",
        ),
        ("EDITOR", vim.replace(' ', "\\ "), "+1 ./src/lib.rs\n"),
    ] {
        let env = [
            (variable, command.as_str()),
            ("TOLD", told.to_str().unwrap()),
        ];
        let mut window = open(&sample, &["show"], (80, 12), &env);
        window.until("q quits");
        window.press("o");
        window.until("opened src/lib.rs:1 in your editor");
        let read = std::fs::read_to_string(&told).unwrap();
        assert_eq!(read, opened, "{variable}={command}");
        window.press("q");
        assert_eq!(window.end().0, 0);
    }
}

/// A window of 12 rows, too low for all of an issue.
const SHORT: &str = "\
dod  1 to fix, 10 of 14 rules met, 5 noted
files changed since this report: run dod check again
>  1  format  src/lib.rs:1  rustfmt would lay this out differently
────────────────────────────────────────────────────────────────────────────────
  -pub fn one()->u32{1}
  +pub fn one() -> u32 {
  +    1
  +}

  saw: rustfmt would change src/lib.rs
  4 more lines: Enter opens it whole
up and down move   Enter opens it whole   q quits   o opens your editor there";
const WHOLE: &str = "\
dod  1 to fix, 10 of 14 rules met, 5 noted
files changed since this report: run dod check again
1 of 1  format
src/lib.rs:1

  -pub fn one()->u32{1}
  +pub fn one() -> u32 {
  +    1
  +}

  saw: rustfmt would change src/lib.rs
up and down move   Esc goes back   q quits   o opens your editor there";
const WHOLE_LOWER: &str = "\
dod  1 to fix, 10 of 14 rules met, 5 noted
files changed since this report: run dod check again
src/lib.rs:1

  -pub fn one()->u32{1}
  +pub fn one() -> u32 {
  +    1
  +}

  saw: rustfmt would change src/lib.rs
  cause: the code is not laid out as the pinned rustfmt writes it, or rustfmt
up and down move   Esc goes back   q quits   o opens your editor there";

/// Twelve files over 1,000 lines, in a window too narrow for their lines.
const TWELVE: &str = "
✓ met      rule file, honest tests, fixes bring tests,
           secrets, proven merge, exceptions
· noted    5 that refuse nothing: dod show noted
· waiting  the stages after the first run with dod check

✗ files  12 to fix
   1  jobs/nightly/report_01.py  1,001 lines, and the limit…
   2  jobs/nightly/report_02.py  1,001 lines, and the limit…
   3  jobs/nightly/report_03.py  1,001 lines, and the limit…
   4  jobs/nightly/report_04.py  1,001 lines, and the limit…
   5  jobs/nightly/report_05.py  1,001 lines, and the limit…
   6  jobs/nightly/report_06.py  1,001 lines, and the limit…
   7  jobs/nightly/report_07.py  1,001 lines, and the limit…
   8  jobs/nightly/report_08.py  1,001 lines, and the limit…
   9  jobs/nightly/report_09.py  1,001 lines, and the limit…
  10  jobs/nightly/report_10.py  1,001 lines, and the limit…
      2 more: dod show files

✗ tests run  5 to fix
  13  AGENTS.md  `cargo nextest run --lib --bins` of the un…
  14  AGENTS.md  `cargo nextest run --test 'int_*'` of the …
  15  AGENTS.md  `cargo nextest run --test 'prop_*'` of the…
  16  AGENTS.md  `cargo nextest run --test 'e2e_*'` of the …
  17  AGENTS.md  `cargo nextest run --test 'fuzz_*'` of the…

not done  17 to fix, 6 of 9 rules met, not judged: Python 100%";

#[test]
fn rpt_1_a_long_list_in_a_narrow_window_without_color() {
    let long = "x = 1\n".repeat(1001);
    let names = (1..=12).map(|at| format!("jobs/nightly/report_{at:02}.py"));
    let names: Vec<String> = names.collect();
    let files = names.iter().map(|name| (name.as_str(), long.as_str()));
    let sample = Sample::new(&files.collect::<Vec<_>>());
    let check = ["check", "--static"];

    let mut window = open(&sample, &check, (60, 24), &[("NO_COLOR", "1")]);
    window.until("q quits");
    window.press("q");
    let (code, left) = window.end();
    let (_, left) = left.split_once('\n').unwrap();
    assert_eq!((code, left), (1, TWELVE));
    // An order for a color or a weight ends with an m.
    let mut orders = window.raw.split("\u{1b}[").skip(1);
    let colored = orders.find(|order| {
        let end = order.find(|letter: char| letter.is_ascii_alphabetic());
        end.is_some_and(|end| order[end..].starts_with('m'))
    });
    assert_eq!(colored, None);

    // A terminal that takes no orders gets none, and so no keys either.
    let mut plain = open(&sample, &check, (60, 24), &[("TERM", "dumb")]);
    let (code, left) = plain.end();
    let (_, left) = left.split_once('\n').unwrap();
    let next = "
  dod show 1          opens the first, with its code and its fix
  dod show files      opens all 12 of that rule
  dod show handover   tells a coding agent how to fix it all
  dod show rules      names the 4 rules dod does not check yet and the 6 for agents";
    assert_eq!((code, left), (1, format!("{TWELVE}{next}").as_str()));
    assert!(!plain.raw.contains('\u{1b}'), "{:?}", plain.raw);
}

#[test]
fn rpt_2_a_hand_over_fits_a_narrow_window() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    sample.check().ended(1);
    let mut window = open(&sample, &["show", "handover"], (60, 24), &[]);
    let (code, left) = window.end();
    assert_eq!(code, 0, "{left}");
    // A step and an item go on under their own words, and not under their mark.
    for part in [
        "
2. After each one, run what stands at \"done when\". Git has
   to know a new file first: `git add <file>`.
3. After the last one, commit and run `dod check`. It ends
   with `pass` once nothing is left. Until then, `dod show
   handover` prints what it found next.
",
        "
  - Never edit the standard's block in `AGENTS.md`. `dod
    block` prints its words, and they are taken over whole.
",
    ] {
        assert!(left.contains(part), "no {part} in:\n{left}");
    }
    let wide = left.lines().find(|line| line.chars().count() > 60);
    assert_eq!(wide, None);
}
