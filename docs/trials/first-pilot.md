# Trial: the pilot on roj begins

Done on Dec 31, 2026, for piece 26 of the [build plan](../BUILD-PLAN.md).
[roj](https://github.com/rojcarranza/roj) is the first project besides dod whose changes dod judges before they merge. It is a command-line program in Rust, with some Shell.
[The record of verdicts](../verdicts.md) holds each verdict on its changes from here on.

## What roj had to change

Each step was a pull request of roj's own:

| Pull request | What it did |
|---|---|
| [286](https://github.com/rojcarranza/roj/pull/286) | Three tests of the two scripts of roj's plan check |
| [291](https://github.com/rojcarranza/roj/pull/291) | Both scripts now fetch their text at one named commit, as [decision 0011](../decisions/0011-fetch-the-plan-check.md) has dod's do |
| [292](https://github.com/rojcarranza/roj/pull/292) | A command for each test layer, the layers that were missing, and `mise.toml` with the pinned tools |
| [294](https://github.com/rojcarranza/roj/pull/294) | [dod's workflow](../../standard/gate.yml) for Linux, and the block of the standard in its rule file |

roj had its unit, integration, end-to-end and model tests already, all but the model behind one command.
It got eight property tests, two fuzz tests and a smoke test. Its tests of the program's output became the contract layer.

## What the first runs found

dod 0.1.0 judged a copy of roj on a Mac with Apple silicon before roj's gate existed. That took 12 to 15 minutes.

| Found | Whose fault | What became of it |
|---|---|---|
| Three programs that roj's tests compile were not laid out by rustfmt, since no build reads them | roj | They are laid out |
| Four tests failed only in dod's run, and two more that run on Linux alone would have. Four of the six ask Git about the project's own repository, which dod's copy does not have. Two build a package of their own, and the build folder that dod names is the same for both | dod: the tests are sound | roj's tests no longer need either. dod's side is [issue 157](https://github.com/rojcarranza/dod/issues/157) |
| Only the tests of one Cargo workspace count, and `voice/` in roj is a second one | dod | Mended in dod 0.1.1: a layer now takes [a row for each workspace](../usage.md#several-workspaces) ([issue 163](https://github.com/rojcarranza/dod/issues/163)). The pilot began on 0.1.0, which refuses a change to the code in `voice/`, since it sees no test run it |

## The first verdict on GitHub

[Pull request 294](https://github.com/rojcarranza/roj/pull/294) is the first change to roj that dod judged there, and it brought the workflow itself.
It passed on Linux in 13 minutes: 12 of 12 rules met, with 839 tests. It touches no code, so the rules on tests for code and on coverage did not apply.

Then the rule on roj's main got dod's check, by the [guide](../usage.md):

| The rule on main | Before | After |
|---|---|---|
| Required checks | `plan-first`, and roj's own check on a Mac | The same two, and `gate` from GitHub Actions |
| The branch holds all of main | Not asked | Required |
| Deleting main, and a push that rewrites it | Blocked | Blocked |
| Who may go around it | Nobody | Nobody |

## The planted fault

GitHub refused [a planted fault](https://github.com/rojcarranza/roj/pull/295).
It shows a search score of four digits in thousands, and divides by a hundred, so 2000 reads as `20.00k`. Every test of roj passes with it.
Its commit names an issue whose acceptance lines all pass, so that the fault alone could refuse it.

| Check on the fault | Answer |
|---|---|
| `plan-first`, which main required before | Passed |
| roj's own check on a Mac, which main required before | Passed, with all 814 tests |
| roj's other checks on Linux and Windows | Passed |
| `dod on linux` | Refused, with 13 of 14 rules met. Coverage names `crates/roj-core/src/commands/search.rs`: "no test runs lines 210 to 212" |
| `gate` | Refused |
| The merge | Blocked, on a branch that held all of main |

So roj's checks of before would have let it through, and dod's alone held it.
The pull request was closed and never merged.

It is the second fault put there. dod refused [the first](https://github.com/rojcarranza/roj/actions/runs/52935898829) in the same way, a wrong limit on a time of day.
While that one waited for a Mac, roj's main got the right limit on those very lines, so it no longer fitted.

dod saw three lines that no unit, integration or property test ran. It did not see that the sum is wrong.
A test that runs them and never looks at the number would have been enough for a pass, as [the page on what a pass leaves out](../pass-leaves-out.md) says of any test that checks too little.

## What this does not show

- Whether dod's verdicts on real work are right. The [record of verdicts](../verdicts.md) counts those, and holds one so far.
- roj with no gap. [Section 7 of the requirements](../PRD.md#7-when-the-first-version-is-done) asks for that before dod 1.0.
- dod on another system than Linux. roj's own checks run its tests on Windows and a Mac.
- The tests in `voice/`. dod 0.1.1 runs them once roj names them in its table.
