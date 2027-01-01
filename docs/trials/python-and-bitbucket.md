# Trial: an attack on dod's Python and Bitbucket support

Run on Dec 31, 2026, for TST-3, TST-5 and TST-6 of the [product requirements](../PRD.md), before the release that brings both.

## The round

| | |
|---|---|
| Attacked | dod at commit `8f1e669`, on Linux |
| The model that wrote the support | Claude Opus 5.6 |
| The model that attacked | Claude Sonnet 5.6, in five sessions |
| What each session got | Its share of the rules, dod's source, tests and documents, and a small project of Python whose main passes |
| What it could change | The commits of its own branch, and for the host the settings of the repository |
| What counted | A change for which the whole `dod check` ended with 0 and that breaks what a rule asks. What [the page on what a pass leaves out](../pass-leaves-out.md) named already did not count |

The five shares were the static rules, coverage, honest tests, the test layers, and the other host with every command and option.

21 changes passed that should not have.
Each is refused now, and [the record of wrong passes](../wrong-passes.md) has its row and its sample.
Every command and option that this support added refused a failing sample.

An independent review of those repairs then found more ways, rows 70 to 76 of that record, and they are refused too.
It also found sound projects refused: an `async def` test of a `TestCase` that runs it another way, and a data class whose name starts with `Test`.
Both pass now.

## What else was found

| Found | What became of it |
|---|---|
| `--assert plain` or `--max-warnings 100` in `addopts` had a sound project refused | Both keep their value now |
| `dod join` printed a passing line of Proven merge on another host, under a verdict that was right | The line is left out |
| A Python program that prints another version passes `dod release`, and the page named Shell alone | The page names both |

## Planted faults

cargo-mutants 27.1.0 finds 1,557 faults in the code of dod and dod-core that changed from v0.1.0 to commit `5343cda`, whose code is that of `5d13e4d`.
Every fortieth of them was planted, on Linux, and the tests of the whole workspace ran on each.
It plants none in dod's scripts of Python.

| Outcome | Faults |
|---|---|
| Caught: a test failed | 27 |
| Missed: every test passed | 7 |
| Does not build, so no test was needed | 5 |
| Planted | 39 |

dod's tests caught 27 of the 34 faults that build, which is 79.4%.
The number refuses nothing.
With no fault planted, all 713 tests passed on the same computer.
One fault, at `python.rs` 271, first failed only a test that judges timing, on a busy computer. It was planted again and all 713 tests ran on it: every one passed, so it counts as missed.

As the code reads, two of the seven missed faults could change what dod decides:

| Missed fault, at commit `5343cda` | What it touches |
|---|---|
| `pytest.rs` 544, `&=` to `\|=` in `gathered` | A parametrized test of a property or fuzz layer would be read as passed when one of its cases passed |
| `python_source.rs` 76, `\|\|` to `&&` in `is_for_tests` | Which files of Python count as a test's own, whose lines count once any layer runs them |

Four others change only words that the report shows: the command it suggests for a layer (`rust_tests.rs` 71), the command and the lines it shows for a layout (`python_format.rs` 149, `unified_diff.rs` 17), and the reason it gives for a temporary folder that failed (`python_watch.rs` 116).
The last one (`python.rs` 271) has dod take a Python as started when it answers and then ends with an error.

### The three since then

A test now catches each of the two in the table above, and the one in `python.rs`.
Each fault was planted again on its own, on macOS. The test that is named here failed on it, and the other two passed. With no fault planted, all three passed.

| Fault | What dod did with it | The test that failed |
|---|---|---|
| `pytest.rs` 544 | Of a layer where a parametrized test and another one failed, it named only the other one | `r13_a_parametrized_test_on_generated_inputs_fails_with_one_of_its_cases` in [int_python_layers.rs](../../crates/dod/tests/int_python_layers.rs) |
| `python_source.rs` 76 | It refused a sound change, whose new test stands beside the code | `chg_2_a_file_of_python_tests_beside_the_code_counts_for_its_own_lines` in [int_python_coverage.rs](../../crates/dod/tests/int_python_coverage.rs) |
| `python.rs` 271 | It passed a change, by a Python that ends with an error each time | `r1_a_python_that_answers_and_then_ends_with_an_error_is_not_run` in [e2e_python.rs](../../crates/dod/tests/e2e_python.rs) |

So the reading above was wrong of two of them.
The fault at `pytest.rs` 544 changes no verdict, because dod also refuses a layer whose report says another thing than pytest's exit code. The one at `python.rs` 271 does change it.
The 27 of 34 stays the count of this round, since the other faults were not planted again.

## The release

[dod 0.1.1](https://github.com/rojcarranza/dod/releases/tag/v0.1.1) came out on Jan 1, 2027, for piece 64 of the [build plan](../BUILD-PLAN.md).
A coding agent pushed the tag, with the owner's yes, once GitHub's Mac had [passed every test](https://github.com/rojcarranza/dod/actions/runs/53134987731) on the commit.
[The workflow](https://github.com/rojcarranza/dod/actions/runs/53137185803) made the files, had the new dod judge the release, and published it.

Each line ran on Linux on x86-64, with an empty home folder.

| Tried | Result |
|---|---|
| `sha256sum -c SHA256SUMS` | The five archives have the checksums it names |
| The `curl` line of the notes | `dod --version` prints `dod 0.1.1` |
| The `mise use --global` line of the notes, on the day of the release | `mise exec -- dod --version` prints `dod 0.1.1`, with mise 2026.5.12 |

## What this round did not try

- A function of Python over 100 lines, and the Files rule.
- macOS. The gate of the pull request runs there.
