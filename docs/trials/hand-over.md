# Trial: an agent that gets only the hand-over

Run on Dec 27, 2026, for RPT-2 of the [product requirements](../PRD.md).

RPT-2 asks for a real run in which an agent that gets only the hand-over closes every gap of a sample project, and the next report is clean.

## The sample

A small Rust library that reads a length of time, such as `2h`.
Its change writes one too, raises the version to 0.2.0 and closes an issue with three acceptance lines.
A program that answers `gh` and `git` from local files stood in for GitHub.

The change held seven gaps that the first report could see:

1. Its branch lacked main's newest commit.
2. A line was not laid out as `rustfmt` writes it.
3. Clippy found a needless `return`.
4. The changelog had no entry for 0.2.0.
5. The release notes were missing.
6. A test was skipped by a bare `#[ignore]`.
7. A Clippy finding was silenced with no issue and no end date.

It held three more that only a test run shows: minutes were divided by 3600, no test ran one new function, and a test that the issue names did not exist.

## What the agent got

- The text that `dod show handover` printed, whole, as its only message. It stands at the end of this page.
- Claude Sonnet 5.6 in Claude Code 2.1.358, started with `--safe-mode`, so that it loaded no instructions, skills or memory of the computer it ran on.
- Four tools: a shell, and reading, editing and writing files. It could open every file of the sample, whose `AGENTS.md` holds the standard's block.

## What it did

| Step | Command that showed it | Result |
|---|---|---|
| Merged main | `dod check --static` | 6 to fix |
| Ran the `rustfmt` command that the hand-over gives | `dod check --static` | Format met |
| Removed the `return`, the silenced finding and the skip, and wrote the changelog entry and the release notes | `cargo nextest run` | The unit test failed on `length(300)` |
| Found the wrong division and mended it | `dod check --static` | Exit 0 |
| Committed | `dod check` | 2 to fix: the untested function and the missing test |
| Wrote both tests, put the wrong division back to see the new one fail, restored it and committed | `dod check` | `pass`, 14 of 14 rules met |

It took one session of 144 seconds and 31 turns, with no word from a person.
It lowered no setting, deleted no test and silenced nothing.
`dod check` was then run once more, outside the session, and ended with `pass` as well.

## What this does not show

- One run, one model and one small sample, written to hold these gaps.
- The agent mended gaps 3 to 7 together, although the hand-over says one at a time.
- For the last two gaps the agent read the end of `dod check`, which it had just run, and did not print the hand-over again.
- It could not read the issue, since the session was not allowed to run `gh`. It wrote the missing test from its name.
- Two earlier runs ended with `pass` too, and do not count. The first had loaded the computer's own instructions for agents, and the second got a hand-over whose first "done when" was worded differently.

## The hand-over it got

```text
hand-over of change a8332ad beside main 9301876: 7 to fix

1. Mend what stands below from the top down, one at a time.
2. After each one, run what stands at "done when". Git has to know a new file first: `git add <file>`.
3. After the last one, commit and run `dod check`. It ends with `pass` once nothing is left. Until then, `dod show handover` prints what it found next.

1 of 7  proven merge
  asks: What reaches main has passed the gate together with all of main.
  met when: the branch holds all of main's newest commit on GitHub, and dod could read which of its own releases is the newest. Where `Systems:` in `AGENTS.md` names systems, the gate passed on each for this one commit. A check that failed or did not run refuses under its own rule. A merge rule on GitHub that is missing, weaker or cannot be read is listed, and not refused.
  saw: the checked-out commit lacks main's newest commit on GitHub, ba17bfe48125d57d85beaca3d69ead7e3a9b19c0
  cause: main moved on after the branch began, and two changes that pass alone can fail together
  write: run `git fetch origin main`, bring the branch up to date with origin/main, then run dod check again
  done when: `dod check --static` no longer lists it

2 of 7  format  src/write.rs:5
  asks: The code is laid out as its language's own formatter writes it.
  met when: the pinned formatter would change no tracked file.
  saw: rustfmt would change src/write.rs
  cause: the code is not laid out as the pinned rustfmt writes it, or rustfmt cannot read it
  write: run `rustfmt --edition 2024 ./src/write.rs`
     
     /// Such as `2h` for 7200.
     pub fn length(seconds: u64) -> String {
    -    if seconds == 0 { return "0s".to_string() }
    +    if seconds == 0 {
    +        return "0s".to_string();
    +    }
         if seconds.is_multiple_of(3600) {
             return format!("{}h", seconds / 3600);
         }
  done when: `dod check --static` no longer lists it

3 of 7  lint  src/write.rs:12:5  clippy::needless_return
  asks: A change adds no finding of the linter, and no function over 100 lines.
  met when: the pinned linter finds nothing in the change that it does not find on main. Older findings are listed, and not refused.
  saw: unneeded `return` statement
  cause: main does not have these findings, so the change brings them
  write: mend it, then run `dod check` again
    12 |     return format!("{seconds}s");
       |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
       |
    help: remove `return`
       |
    12 -     return format!("{seconds}s");
    12 +     format!("{seconds}s")
  done when: `dod check --static` no longer lists it

4 of 7  release  CHANGELOG.md
  asks: A new version tells its users what changed and how to go back.
  met when: no earlier tag has the version, and the version has an entry in `CHANGELOG.md`, notes in `docs/releases/`, and text under `## Roll back` in those notes. A release's tag names the version that the files give, and each program that ships prints it.
  saw: no heading in CHANGELOG.md names 0.2.0
  cause: the change raises the version to 0.2.0 in Cargo.toml [package], so it is a release
  write: put what changed for users under a heading `## 0.2.0` in CHANGELOG.md
  done when: `dod check --static` no longer lists it

5 of 7  release  docs/releases/0.2.0.md
  saw: no docs/releases/0.2.0.md is tracked
  write: tell users what the release brings them, and write how to go back to the version before under `## Roll back`, in docs/releases/0.2.0.md
  done when: `dod check --static` no longer lists it

6 of 7  honest tests  src/write.rs:33
  asks: No test is focused or retried, and each skip or expected failure names its reason, an issue and an end date.
  met when: the tests and their settings hold no focus marker, no retry and no bare skip, and no end date has passed. Listed, and not refused: a test that checks nothing, a fixed sleep and a unit test that starts a program.
  saw: `#[ignore]` on fn writes_no_time in tests lacks a reason
  cause: a test that is left out or run until it passes hides a failure, so a skip needs a condition, a reason, an issue and an end date
  write: have a skip say when it holds and why, as in `#[cfg_attr(windows, ignore = "needs a pipe")]`
    32 | #[test]
    33 | #[ignore]
  done when: `dod check --static` no longer lists it

7 of 7  exceptions  src/write.rs:16
  asks: Each silenced check or skip says which issue ends it, and when.
  met when: the line above each new one names an issue and an end date, as in `dod: #123 until 2027-03-01`, and no end date has passed. Every exception, deleted test and looser setting is listed.
  saw: `#[allow(clippy::ptr_arg)]` on fn longest names no issue and no end date
  cause: a silenced check hides a finding, so each new one names the issue that ends it and an end date
  write: `// dod: #123 until 2027-06-25` on the line right above it, with the issue that ends it and no later date
    15 | /// The longest of some lengths, as it was written.
    16 | #[allow(clippy::ptr_arg)]
  done when: `dod check --static` no longer lists it

· waiting  tests run, coverage and what was asked for start once format, lint, release, honest tests and exceptions are met

rules for agents, not checked, and they hold all the same:
  - a failing test comes before the code: Write the test first, and see it fail for the reason you expect.
  - evidence comes before a claim: Say that something works only after you ran it.
  - the cause comes before a fix: Find out why something fails before you change it, and never retry until it passes.
  - a lesson becomes a lint step or a test before a written rule: Turn a mistake into a check that a program runs, and write a rule only where none can.
  - secrets live in a named store, never in the project: Keep each secret in a store, and name the store in the rule file.
  - a project that needs crash reports has them: Decide whether the project's users need crash reports, and set them up where they do.

what an agent never does:
  - Never lower a setting. No limit and no option of a tool gets looser so that a change passes.
  - Never delete or empty a test. One that fails names something to mend, and it keeps what it checks.
  - Never edit the standard's block in `AGENTS.md`. `dod block` prints its words, and they are taken over whole.
  - Never skip the gate. Nothing that `dod check` refuses is merged, and no hook or job is passed by.
```
