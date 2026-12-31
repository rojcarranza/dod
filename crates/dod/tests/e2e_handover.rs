//! Piece 19 of the build plan: the hand-over, which tells a coding agent what to fix in which order,
//! how to see that each is done, and what it must never do (RPT-2, RPT-3). It is typed by hand
//! here with the rules that no program checks (SKL-2, OPN-3).

mod asks;
mod common;
mod gate;
mod tested;

use asks::asks;
use common::*;
use gate::gate;
use tested::{DOUBLE, pins, tested};

const LIB: &str = "\
pub mod two;

pub fn one() -> u32 {
    return 1;
}

pub fn both() -> u32 {
    return one() + two::one();
}
";

/// Where every hand-over ends.
const END: &str = "\
rules for agents, not checked, and they hold all the same:
  - a failing test comes before the code: Write the test first, and see it fail for the reason you \
expect.
  - evidence comes before a claim: Say that something works only after you ran it.
  - the cause comes before a fix: Find out why something fails before you change it, and never \
retry until it passes.
  - a lesson becomes a lint step or a test before a written rule: Turn a mistake into a check that \
a program runs, and write a rule only where none can.
  - secrets live in a named store, never in the project: Keep each secret in a store, and name the \
store in the rule file.
  - a project that needs crash reports has them: Decide whether the project's users need crash \
reports, and set them up where they do.

what an agent never does:
  - Never lower a setting. No limit and no option of a tool gets looser so that a change passes.
  - Never delete or empty a test. One that fails names something to mend, and it keeps what it \
checks.
  - Never edit the standard's block in `AGENTS.md`. `dod block` prints its words, and they are \
taken over whole.
  - Never skip the gate. Nothing that `dod check` refuses is merged, and no hook or job is passed \
by.
";

const MANY: &str = "\
1. Mend what stands below from the top down, one at a time.
2. After each one, run what stands at \"done when\". Git has to know a new file first: `git add \
<file>`.
3. After the last one, commit and run `dod check`. It ends with `pass` once nothing is left. Until \
then, `dod show handover` prints what it found next.

1 of 5  proven merge
  asks: What reaches main has passed the gate together with all of main.
  met when: the branch holds all of main's newest commit on GitHub, and dod could read which of \
its own releases is the newest. Where `Systems:` in `AGENTS.md` names systems, the gate passed on \
each for this one commit. A check that failed or did not run refuses under its own rule. A merge \
rule on GitHub that is missing, weaker or cannot be read is listed, and not refused. On another \
host the rule is never met, since dod cannot read there what a merge needs.
  saw: the checked-out commit lacks main's newest commit on GitHub, {main}
  cause: main moved on after the branch began, and two changes that pass alone can fail together
  write: run `git fetch origin main`, bring the branch up to date with origin/main, then run dod \
check again
  done when: `dod check --static` no longer lists it

2 of 5  format  src/two.rs:1
  asks: The code is laid out as its language's own formatter writes it.
  met when: the pinned formatter would change no tracked file.
  saw: rustfmt would change src/two.rs
  cause: the code is not laid out as the pinned rustfmt writes it, or rustfmt cannot read it
  write: run `rustfmt --edition 2024 ./src/two.rs`
    -pub fn one()->u32{1}
    +pub fn one() -> u32 {
    +    1
    +}
  done when: `dod check --static` no longer lists it

3 of 5  lint  src/lib.rs:4:5  clippy::needless_return
  asks: A change adds no finding of the linter, and no function over 100 lines.
  met when: the pinned linter finds nothing in the change that it does not find on main. Older \
findings are listed, and not refused.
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
  done when: `dod check --static` no longer lists it

4 of 5  lint  src/lib.rs:8:5  clippy::needless_return
  saw: unneeded `return` statement
  write: mend it, then run `dod check` again
    8 |     return one() + two::one();
      |     ^^^^^^^^^^^^^^^^^^^^^^^^^
      |
    help: remove `return`
      |
    8 -     return one() + two::one();
    8 +     one() + two::one()
  done when: `dod check --static` no longer lists it

5 of 5  files  report.rb
  asks: Code files stay small, and no built binary is kept in the project.
  met when: the change takes no code file over 1,000 lines and adds no binary. Listed, and not \
refused: a code file from 500 lines, and one that was over 1,000 before.
  saw: 1,001 lines, and the limit is 1,000
  cause: a change takes no code file over 1,000 lines, and main has none this long there
  write: split the file by what its parts are for, until each has at most 1,000 lines
  done when: `dod check --static` no longer lists it

· waiting  tests run, coverage and what was asked for start once format, lint and files are met

";

const JOINED: &str = "\
1. Mend what stands below from the top down, one at a time.
2. After each one, `dod check` shows what this system can judge. Git has to know a new file first: \
`git add <file>`.
3. After the last one, commit and push, so that the gate runs on every system again.

1 of 2  proven merge
  asks: What reaches main has passed the gate together with all of main.
  met when: the branch holds all of main's newest commit on GitHub, and dod could read which of \
its own releases is the newest. Where `Systems:` in `AGENTS.md` names systems, the gate passed on \
each for this one commit. A check that failed or did not run refuses under its own rule. A merge \
rule on GitHub that is missing, weaker or cannot be read is listed, and not refused. On another \
host the rule is never met, since dod cannot read there what a merge needs.
  saw: no result of the gate on macos was given to dod join
  cause: the gate has to pass on each system that `Systems:` names in AGENTS.md, on main or in the \
change. A job that was skipped or cancelled, or that ended before dod did, leaves no result
  write: open the job for macos. Run it again where it was cancelled, mend what ended it, and take \
out any condition that skips it
  done when: `dod join` no longer lists it, given what a new `dod check --json <file>` wrote on \
each system

2 of 2  what was asked for
  asks: A change names its issue, and each acceptance line in that issue names a test.
  met when: a commit names the issue, as in `Closes #123`, and each acceptance line ends with \
`Test: <name>` for a test that ran and passed.
  saw: issue #1 has no acceptance line
  cause: a change does what was asked once each acceptance line of its issue names a test that ran \
and passed
  write: give the issue a task-list line for each thing it asks, such as `- [ ] It doubles two. \
Test: doubles_two`, then run `dod check` again
  done when: `dod join` no longer lists it, given what a new `dod check --json <file>` wrote on \
each system

";

fn handover(sample: &Sample) -> String {
    let run = run(&sample.root, &["show", "handover"], &[]);
    run.ended(0);
    run.out
}

fn commit(sample: &Sample, name: &str) -> String {
    sample.git(&["rev-parse", name]).trim().into()
}

/// main has a commit that the branch lacks.
fn main_moves_on(sample: &Sample) {
    sample.git(&["switch", "--quiet", "main"]);
    sample.commit(&[("notes.md", "Words only.\n")]);
    sample.git(&["switch", "--quiet", "change"]);
}

/// How a hand-over beside main starts, where the change is seen beside the main it began from.
fn title(sample: &Sample, left: &str) -> String {
    let change = &commit(sample, "HEAD")[..7];
    let main = &sample.git(&["merge-base", "HEAD", "main"])[..7];
    format!("hand-over of change {change} beside main {main}: {left}\n\n")
}

#[test]
fn rpt_3_the_full_hand_over_typed_by_hand() {
    let sample = Sample::package(&[
        (".tool-versions", &pins()),
        ("src/lib.rs", LIB),
        ("src/two.rs", UNFORMATTED),
        ("src/three.rs", FORMATTED),
        ("report.rb", &"x = 1\n".repeat(1001)),
    ]);
    main_moves_on(&sample);
    gate(&sample).ended(1);
    let title = title(&sample, "5 to fix");
    let many = MANY.replace("{main}", &commit(&sample, "main"));
    assert_eq!(handover(&sample), format!("{title}{many}{END}"));
}

// SKL-2: the rules that no program checks hold in a project that passes too.
#[test]
fn rpt_2_a_project_with_nothing_to_fix_is_handed_the_rules_and_the_never_list() {
    let sample = tested(&[("docs/plan.md", "# Plan\n")]);
    gate(&sample).ended(0);
    let title = title(&sample, "nothing to fix");
    assert_eq!(handover(&sample), format!("{title}{END}"));
}

/// One gap of a hand-over: its rule and place, what was seen, and the command that shows it is done.
struct Gap {
    head: String,
    saw: String,
    done_when: Vec<String>,
}

fn gaps(handover: &str) -> Vec<Gap> {
    let parts = handover.split("\n\n");
    let gaps = parts.filter_map(|part| {
        let (number, head) = part.lines().next()?.split_once("  ")?;
        number.split_once(" of ")?.0.parse::<usize>().ok()?;
        let line = |start: &str| part.lines().find(|line| line.starts_with(start));
        let saw = line("  saw: ").expect("what was seen");
        let done = line("  done when: `dod ").expect("a command that shows it is done");
        let (command, says) = done["  done when: `dod ".len()..].split_once('`').unwrap();
        assert_eq!(says, " no longer lists it");
        Some(Gap {
            head: head.into(),
            saw: saw.into(),
            done_when: command.split(' ').map(String::from).collect(),
        })
    });
    gaps.collect()
}

/// The head of a gap, and what mends it.
type Mend<'a> = (&'a str, &'a dyn Fn());

/// Does what each hand-over says, round after round, and gives what the last command printed. Each
/// done-when command has to list its gap before the mend and not after it.
fn follow(sample: &Sample, rounds: &[&[Mend]]) -> Run {
    let mut done_when = vec!["check".to_string()];
    let mut last = gate(sample);
    for mends in rounds {
        let handed = gaps(&handover(sample));
        let heads: Vec<&str> = handed.iter().map(|gap| gap.head.as_str()).collect();
        let expected: Vec<&str> = mends.iter().map(|(head, _)| *head).collect();
        assert_eq!(heads, expected);
        for (at, (gap, (_, mend))) in handed.iter().zip(*mends).enumerate() {
            let show = || {
                let command: Vec<&str> = gap.done_when.iter().map(String::as_str).collect();
                run(&sample.root, &command, &[])
            };
            let lists = |run: &Run| run.out.lines().any(|line| line == gap.saw);
            // Nothing changed since the last command, so running the same one again shows nothing.
            if done_when != gap.done_when {
                last = show();
            }
            assert!(lists(&last), "{} is not in:\n{}", gap.head, last.out);
            mend();
            if at + 1 == mends.len() {
                sample.commit(&[]);
            }
            last = show();
            assert!(!lists(&last), "{} is still in:\n{}", gap.head, last.out);
            done_when.clone_from(&gap.done_when);
        }
    }
    last
}

// docs/trials/hand-over.md holds the same with an agent. Here each mend is written down.
#[test]
fn rpt_2_each_gap_of_the_first_stage_is_listed_until_it_is_mended() {
    let returns = "pub fn half(n: u32) -> u32 {\n    return n / 2;\n}\n";
    let sample = Sample::package(&[
        (".tool-versions", &pins()),
        ("src/lib.rs", "pub mod half;\n"),
        ("src/half.rs", "pub fn half(n: u32)->u32{ return n / 2; }\n"),
    ]);
    main_moves_on(&sample);
    follow(
        &sample,
        &[&[
            ("proven merge", &|| {
                sample.git(&["rebase", "--quiet", "main"]);
            }),
            ("format  src/half.rs:1", &|| {
                sample.write("src/half.rs", returns);
            }),
            ("lint  src/half.rs:1:27  clippy::needless_return", &|| {
                sample.write("src/half.rs", returns.replace("return n / 2;", "n / 2"));
            }),
        ]],
    );
    sample
        .check()
        .expect(0, "the first stage passes. The gate is `dod check`");
}

#[test]
fn rpt_2_each_gap_that_a_test_run_shows_is_listed_until_it_is_mended() {
    let half = "pub fn half(n: u32) -> u32 {\n    n / 2\n}\n";
    let with_tests = |names: &[&str]| {
        let test = |name: &&str| {
            format!(
                "    #[test]\n    fn {name}() {{\n        assert_eq!(super::half(4), 2);\n    }}\n"
            )
        };
        let tests: Vec<String> = names.iter().map(test).collect();
        let tests = tests.join("\n");
        format!("{half}\n#[cfg(test)]\nmod tests {{\n{tests}}}\n")
    };
    let lib = format!("pub mod half;\n\n{DOUBLE}");
    let sample = tested(&[
        ("src/lib.rs", &lib.replace("* 2", "* 3")),
        ("src/half.rs", half),
    ]);
    asks(&sample, "- [ ] It halves four. Test: `halves_four`\n");
    let last = follow(
        &sample,
        &[
            &[("tests run  src/lib.rs:11:9  tests::doubles_two", &|| {
                sample.write("src/lib.rs", &lib);
            })],
            &[
                ("coverage  src/half.rs:1", &|| {
                    sample.write("src/half.rs", with_tests(&["halves"]));
                }),
                ("what was asked for  halves_four", &|| {
                    sample.write("src/half.rs", with_tests(&["halves", "halves_four"]));
                }),
            ],
        ],
    );
    last.expect(0, "pass");
}

#[test]
fn rpt_2_a_release_is_handed_over_with_its_own_command() {
    let sample = Sample::new(&[("docs/plan.md", "# Plan\n")]);
    run(&sample.root, &["release", "v9"], &[]).ended(1);
    let at = &commit(&sample, "HEAD")[..7];
    let expected = format!(
        "\
hand-over of release v9 at commit {at}: 1 to fix

1. Mend what stands below from the top down, one at a time.
2. After each one, run what stands at \"done when\". Git has to know a new file first: `git add \
<file>`.
3. After the last one, commit and run `dod release v9`. It ends with `pass` once nothing is left. \
Until then, `dod show handover` prints what it found next.

1 of 1  release
  asks: A new version tells its users what changed and how to go back.
  met when: no earlier tag has the version, and the version has an entry in `CHANGELOG.md`, notes \
in `docs/releases/`, and text under `## Roll back` in those notes. A release's tag names the \
version that the files give, and each program that ships prints it.
  saw: no tracked Cargo.toml, pyproject.toml or VERSION file gives a version
  cause: v9 is the tag of a release, and a release has all its parts
  write: write the version in one of them
  done when: `dod release v9` no longer lists it

{END}"
    );
    assert_eq!(handover(&sample), expected);
}

// One system cannot show that a gap of several is closed, so no command of one is named for it.
#[test]
fn rpt_2_a_joined_report_is_handed_over_with_what_each_system_has_to_write() {
    let rules = LAYERS.replace(
        "## Test layers\n",
        "## Test layers\n\nSystems: linux, macos\n",
    );
    let sample = Sample::beside(&[("AGENTS.md", &rules)], &[("notes.md", "# Notes\n")]);
    asks(&sample, "Notes on the sample.\n");
    let result = github(&sample.root).join("result.json");
    let result = result.to_str().unwrap();
    run(&sample.root, &["check", "--json", result], &[]).ended(1);
    let text = std::fs::read_to_string(result).unwrap();
    let mut linux: serde_json::Value = serde_json::from_str(&text).unwrap();
    linux["system"] = "linux-aarch64".into();
    std::fs::write(result, linux.to_string()).unwrap();
    run(&sample.root, &["join", result], &[]).ended(1);
    let title = title(&sample, "2 to fix");
    assert_eq!(handover(&sample), format!("{title}{JOINED}{END}"));
}

#[test]
fn rpt_2_an_agent_with_no_cache_folder_gets_the_hand_over_with_the_report() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    let inside = sample.root.join("cache");
    let cache = [("XDG_CACHE_HOME", inside.to_str().unwrap())];
    let run = run(&sample.root, &["check", "--static"], &cache);
    run.ended(1);
    let title = title(&sample, "1 to fix");
    assert!(run.out.starts_with(&title), "{}", run.out);
    assert!(run.out.contains(&format!("\n{END}\n")), "{}", run.out);
    assert!(
        !run.out
            .contains("dod show handover` prints what to fix in order")
    );
}
