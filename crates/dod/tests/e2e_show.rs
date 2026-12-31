//! Piece 38 of the build plan: the numbered list and `dod show` (RPT-1), typed by hand from what
//! the owner approved on Dec 26, 2026: grouped by rule, no code in the list, noted items as a
//! count, and marks.

mod common;
mod gate;
mod steady;
mod tested;

use std::os::unix::fs::PermissionsExt;

use common::*;
use gate::gate;
use steady::without_times;
use tested::{DOUBLE, llvm_cov, pins, tested};

/// 8 lines of code, and with the one of `src/two.rs` 1% of the sample.
const LIB: &str = "\
pub mod two;

pub fn one() -> u32 {
    return 1;
}

/// Both of them.
pub fn both() -> u32 {
    one() + two::one()
}
";

/// A file that rustfmt would change, a finding of clippy and a file over 1,000 lines.
fn many() -> Sample {
    Sample::package(&[
        (".tool-versions", &pins()),
        ("src/lib.rs", LIB),
        ("src/two.rs", UNFORMATTED),
        ("report.rb", &"x = 1\n".repeat(1001)),
    ])
}

fn show(sample: &Sample, part: &str) -> Run {
    let args: Vec<&str> = "show".split(' ').chain(part.split_whitespace()).collect();
    run(&sample.root, &args, &[])
}

/// The first line of the list, which names the commits that differ in each run.
fn title(sample: &Sample) -> String {
    let [change, main] =
        ["HEAD", "main"].map(|name| sample.git(&["rev-parse", name])[..7].to_string());
    format!("change {change} beside main {main}, checked in\n\n")
}

/// The report from the line that starts this way.
fn from<'a>(out: &'a str, start: &str) -> &'a str {
    let at = out.find(&format!("\n{start}"));
    &out[at.unwrap_or_else(|| panic!("no line starts with {start:?} in:\n{out}")) + 1..]
}

const MANY: &str = "\
✓ met      rule file, honest tests, fixes bring tests, types, secrets, proven merge, exceptions, release
· noted    5 that refuse nothing: dod show noted
· waiting  tests run, coverage and what was asked for start once format, lint and files are met

✗ format  1 to fix
   1  src/two.rs:1  rustfmt would lay this out differently

✗ lint  1 to fix
   2  src/lib.rs:4:5  unneeded `return` statement

✗ files  1 to fix
   3  report.rb  1,001 lines, and the limit is 1,000

not done  3 to fix, 8 of 14 rules met, not judged: Ruby 99%
";

/// Where a report with something to fix sends a coding agent, right before its last line.
const AGENT: &str = "\
for a coding agent: `dod show handover` prints what to fix in order, and how to see that each is \
done
";

const MANY_OPENED: &str = "\
format  1 to fix
1 of 3  src/two.rs:1
  asks: The code is laid out as its language's own formatter writes it.
  met when: the pinned formatter would change no tracked file.
  saw: rustfmt would change src/two.rs
  cause: the code is not laid out as the pinned rustfmt writes it, or rustfmt cannot read it
  write: run `rustfmt --edition 2024 ./src/two.rs`
    -pub fn one()->u32{1}
    +pub fn one() -> u32 {
    +    1
    +}

lint  1 to fix
2 of 3  src/lib.rs:4:5  clippy::needless_return
  asks: A change adds no finding of the linter, and no function over 100 lines.
  met when: the pinned linter finds nothing in the change that it does not find on main. \
Older findings are listed, and not refused.
  saw: unneeded `return` statement
  cause: main does not have these findings, so the change brings them
  write: mend it, then run `dod check` again
    4 |     return 1;
      |     ^^^^^^^^
      |
    help: remove `return`
      |
    4 -     return 1;
    4 +     1

files  1 to fix
3 of 3  report.rb
  asks: Code files stay small, and no built binary is kept in the project.
  met when: the change takes no code file over 1,000 lines and adds no binary. \
Listed, and not refused: a code file from 500 lines, and one that was over 1,000 before.
  saw: 1,001 lines, and the limit is 1,000
  cause: a change takes no code file over 1,000 lines, and main has none this long there
  write: split the file by what its parts are for, until each has at most 1,000 lines

";

const LINT_ALONE: &str = "\
2 of 3  lint, clippy::needless_return
src/lib.rs:4:5

  4 |     return 1;
    |     ^^^^^^^^
    |
  help: remove `return`
    |
  4 -     return 1;
  4 +     1

  saw: unneeded `return` statement
  cause: main does not have these findings, so the change brings them
  write: mend it, then run `dod check` again
  asks: A change adds no finding of the linter, and no function over 100 lines.

  next: dod show 3
";

const LINT_OPENED: &str = "  1 to fix
2 of 3  src/lib.rs:4:5  clippy::needless_return
  asks: A change adds no finding of the linter, and no function over 100 lines.
  saw: unneeded `return` statement
  cause: main does not have these findings, so the change brings them
  write: mend it, then run `dod check` again
    4 |     return 1;
      |     ^^^^^^^^
      |
    help: remove `return`
      |
    4 -     return 1;
    4 +     1

";

#[test]
fn rpt_1_the_list_and_every_part_that_show_opens() {
    let sample = many();
    let run = gate(&sample);
    let whole = without_times(&run.out);
    let title = title(&sample);
    assert_eq!(run.code, 1, "{whole}");
    assert_eq!(
        from(&whole, "format  "),
        format!("{MANY_OPENED}{title}{MANY}{AGENT}refused\n")
    );

    let shown = |part: &str| {
        let run = show(&sample, part);
        assert_eq!(run.code, 0, "{part}: {}", run.out);
        without_times(&run.out)
    };
    let next = "  dod show 1          opens the first, with its code and its fix\n  \
                dod show handover   tells a coding agent how to fix it all\n  \
                dod show rules      names the 4 rules dod does not check yet and the 6 for agents\n";
    assert_eq!(shown(""), format!("{title}{MANY}{next}"));
    assert_eq!(shown("all"), whole);
    assert_eq!(shown("2"), LINT_ALONE);
    assert_eq!(shown("lint"), format!("lint{LINT_OPENED}"));
    // As a shell completes it, and as the report writes it.
    assert_eq!(
        shown("./src/two.rs"),
        "\
./src/two.rs  1 to fix
1 of 3  src/two.rs:1  format
  asks: The code is laid out as its language's own formatter writes it.
  saw: rustfmt would change src/two.rs
  cause: the code is not laid out as the pinned rustfmt writes it, or rustfmt cannot read it
  write: run `rustfmt --edition 2024 ./src/two.rs`
    -pub fn one()->u32{1}
    +pub fn one() -> u32 {
    +    1
    +}

"
    );
    assert_eq!(
        shown("tests run"),
        "\
nothing to fix in tests run yet: tests run, coverage and what was asked for start once format, lint and files are met
tests run, static: fail: rules of the first stage that did not pass: format, lint, files
tests run, smoke: does not apply: no package has a program or may go to a registry, and no tracked script starts with `#!`
tests run, contract: does not apply: no package has a program, no library may go to a registry, and no tracked script starts with `#!`
tests run, unit: not run: a stage before this one did not pass: format, lint, files
tests run, integration: not run: a stage before this one did not pass: format, lint, files
tests run, property: not run: a stage before this one did not pass: format, lint, files
tests run, end-to-end: not run: a stage before this one did not pass: format, lint, files
tests run, model: not run: a stage before this one did not pass: format, lint, files
tests run, fuzz: not run: a stage before this one did not pass: format, lint, files
"
    );
    assert_eq!(
        shown("agent guard"),
        "\
dod does not check agent guard yet
  asks: A guard refuses an agent's destructive commands, hook skips and reads of secret files.
"
    );
    let noted = shown("noted");
    assert!(whole.contains(&format!("\n{noted}\n")), "{noted}");
    assert_eq!(noted.matches("  ·   ").count(), 5, "{noted}");

    for unknown in ["0", "4", "nothing.rs", "1 2"] {
        assert_eq!(show(&sample, unknown).code, 2, "{unknown}");
    }
    let unknown = show(&sample, "4").out;
    assert!(unknown.contains("there is no 4"), "{unknown}");
}

#[test]
fn rpt_1_a_failed_test_is_opened_where_it_failed() {
    let failing = tested(&[("src/lib.rs", &DOUBLE.replace("(2), 4)", "(2), 5)"))]);
    let run = gate(&failing);
    let whole = without_times(&run.out);
    assert_eq!(run.code, 1, "{whole}");
    let title_of = title(&failing);
    assert_eq!(
        from(&whole, "tests run  "),
        format!(
            "\
tests run  1 to fix
1 of 1  src/lib.rs:9:9  tests::doubles_two
  asks: The rule file names at least one command for each test layer that the project needs: static, unit, \
integration, property, end-to-end, model and fuzz, and smoke and contract once it has a program, a \
script or a package for a registry.
  met when: in each layer the gate runs, each command ran at least one test that passed and none failed, each \
property test ran on 256 generated inputs or more, and each fuzz test on one or more. A library \
that a registry may take keeps main's contract, or raises its version as far as the break asks. An end-to-end or model layer that \
runs after the merge passed in its newest run on main.
  saw: tests::doubles_two failed
  cause: a layer passes when a test of it ran, every one passed, and none that main's command runs \
is left out
  write: mend the code or the test, then run `dod check` again
    assertion `left == right` failed
      left: 4
     right: 5

{title_of}\
✓ met      rule file, honest tests, fixes bring tests, format, lint, types, files, secrets, proven merge, exceptions, release
· noted    4 that refuse nothing: dod show noted
· waiting  integration, property, end-to-end, model and fuzz tests start once the unit tests pass
· waiting  coverage and what was asked for start once the unit tests pass

✗ tests run  1 to fix
   1  src/lib.rs:9:9  tests::doubles_two failed

not done  1 to fix, 11 of 14 rules met
{AGENT}refused
"
        )
    );
}

#[test]
fn rpt_1_one_missing_pin_is_one_line_for_every_rule_that_needs_it() {
    let main = [("Cargo.toml", MANIFEST), ("README.md", "# Sample\n")];
    let sample = Sample::unpinned(&main, &[("src/lib.rs", FORMATTED)]);
    let run = gate(&sample);
    let found = installed();
    let scanner = scanner();
    let notes = llvm_cov();
    let title = title(&sample);
    assert_eq!(run.code, 1, "{}", run.out);
    assert_eq!(
        from(&without_times(&run.out), "format  "),
        format!(
            "\
format  1 to fix
1 of 3  rust-toolchain.toml  also for lint and types
  asks: The code is laid out as its language's own formatter writes it.
  met when: the pinned formatter would change no tracked file.
  saw: no tracked pin file names an exact Rust version, found {found}
  cause: the format check counts only from the rustfmt of the Rust release that the project pins
  write: `channel = \"{found}\"` under `[toolchain]` in rust-toolchain.toml, and commit it

secrets  1 to fix
2 of 3  mise.toml
  asks: No password, key or token is in the project's files.
  met when: the pinned scanner finds no secret in the change. An `.env` file that Git does not \
ignore is listed, and not refused.
  saw: no tracked pin file names an exact betterleaks version, found {scanner}
  cause: the secrets check counts only from the betterleaks release that the project pins
  write: `betterleaks = \"{scanner}\"` under `[tools]` in mise.toml, and commit it

coverage  1 to fix
3 of 3  mise.toml
  asks: Tests run the lines that a change adds or edits.
  met when: the unit, integration and property tests ran at least 95% of the changed lines of \
code. A line that no run reached counts as untested, whatever mark it carries. An end-to-end, \
fuzz, smoke or contract test that the gate ran counts for its own lines and for no other.
  saw: no tracked pin file names an exact cargo-llvm-cov version, found {notes}
  cause: the coverage check counts only from the cargo-llvm-cov release that the project pins
  write: `\"aqua:taiki-e/cargo-llvm-cov\" = \"{notes}\"` under `[tools]` in mise.toml, and commit it

{title}\
✓ met      rule file, honest tests, fixes bring tests, files, proven merge, exceptions, release
· noted    5 that refuse nothing: dod show noted
· waiting  tests run and what was asked for start once format, lint, types and secrets are met

✗ format  1 to fix
   1  rust-toolchain.toml  Rust has no pinned version

✗ secrets  1 to fix
   2  mise.toml  betterleaks has no pinned version

✗ coverage  1 to fix
   3  mise.toml  cargo-llvm-cov has no pinned version

✗ lint  needs 1

✗ types  needs 1

not done  3 to fix, 7 of 14 rules met
{AGENT}refused
"
        )
    );
    // The rule that shares the line opens it too.
    let types = show(&sample, "types");
    assert!(
        types.out.contains("1 of 3  rust-toolchain.toml"),
        "{}",
        types.out
    );
}

#[test]
fn rpt_1_a_project_that_meets_every_rule_has_no_list() {
    let sample = tested(&[("docs/plan.md", "# Plan\n")]);
    let run = gate(&sample);
    let list = format!(
        "{}\
✓ met      rule file, tests run, honest tests, format, lint, types, files, secrets, proven merge, \
exceptions, what was asked for, release
· noted    4 that refuse nothing: dod show noted

done  12 of 12 rules met
",
        title(&sample)
    );
    assert_eq!(run.code, 0, "{}", run.out);
    let whole = without_times(&run.out);
    assert_eq!(from(&whole, "change "), format!("{list}pass\n"));
    let again = without_times(&show(&sample, "").out);
    assert_eq!(
        from(&format!("\n{again}"), "change "),
        format!(
            "{list}  dod show rules   names the 4 rules dod does not check yet and the 6 for agents\n"
        )
    );
}

#[test]
fn rpt_1_the_list_says_when_it_is_no_longer_true() {
    let sample = Sample::new(&[("docs/plan.md", "# Plan\n")]);
    let none = show(&sample, "");
    assert_eq!(none.code, 2, "{}", none.out);
    assert!(
        none.out
            .contains("there is no report of this working copy yet: run dod check first")
    );

    sample.check().ended(0);
    let first = |out: &str| out.lines().next().unwrap().to_string();
    assert!(first(&show(&sample, "").out).starts_with("change "));

    sample.write("docs/plan.md", "# Another plan\n");
    let changed = "files changed since this report: run dod check again";
    assert_eq!(first(&show(&sample, "").out), changed);
    sample.git(&["checkout", "--quiet", "docs/plan.md"]);
    // dod judges the files that Git knows, and knows a new one once it is staged.
    sample.write("docs/new.md", "# New\n");
    assert!(first(&show(&sample, "").out).starts_with("change "));
    sample.git(&["add", "docs/new.md"]);
    assert_eq!(first(&show(&sample, "noted").out), changed);

    let judged = sample.git(&["rev-parse", "HEAD"])[..7].to_string();
    sample.commit(&[]);
    let now = sample.git(&["rev-parse", "HEAD"])[..7].to_string();
    assert_eq!(
        first(&show(&sample, "").out),
        format!("this report judged {judged}, and {now} is checked out now: run dod check again")
    );
}

#[test]
fn rpt_1_the_kept_report_is_the_users_alone_and_outside_the_project() {
    let sample = Sample::new(&[("docs/plan.md", "# Plan\n")]);
    gate(&sample);
    gate(&sample);
    let folder = sample.root.with_extension("github").join("cache/dod");
    let files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    let mode =
        |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&folder), mode(&files[0])), (0o700, 0o600));

    let inside = sample.root.join("cache");
    let run = run(
        &sample.root,
        &["check"],
        &[("XDG_CACHE_HOME", inside.to_str().unwrap())],
    );
    let why = format!(
        "dod show cannot open this report, so all of it is above: {} is inside the project",
        inside.join("dod").display()
    );
    run.expect(1, &why);
    assert!(!inside.exists());
}

#[test]
fn rpt_1_a_release_opens_like_a_check() {
    let sample = Sample::new(&[("docs/plan.md", "# Plan\n")]);
    let judged = run(&sample.root, &["release", "v9"], &[]);
    let at = sample.git(&["rev-parse", "HEAD"])[..7].to_string();
    let list = format!(
        "\
release v9 at commit {at}, checked in

· noted    2 that refuse nothing: dod show noted

✗ release  1 to fix
   1  no tracked Cargo.toml, pyproject.toml or VERSION file gives a version

not done  1 to fix in the release v9
"
    );
    assert_eq!(judged.code, 1, "{}", judged.out);
    let whole = without_times(&judged.out);
    assert_eq!(
        from(&whole, "release v9 "),
        format!("{list}{AGENT}refused\n")
    );
    assert_eq!(
        without_times(&show(&sample, "").out),
        format!(
            "\
{list}  dod show 1          opens it, with its code and its fix
  dod show handover   tells a coding agent how to fix it all
"
        )
    );
    assert_eq!(
        show(&sample, "1").out,
        "\
1 of 1  release

  saw: no tracked Cargo.toml, pyproject.toml or VERSION file gives a version
  cause: v9 is the tag of a release, and a release has all its parts
  write: write the version in one of them
  asks: A new version tells its users what changed and how to go back.

  then: dod release v9
"
    );
}
