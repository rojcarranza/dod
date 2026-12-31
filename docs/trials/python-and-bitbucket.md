# Trial: an attack on dod's Python and Bitbucket support

Run on Dec 31, 2026, for TST-3 and TST-5 of the [product requirements](../PRD.md), before the release that brings both.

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

## What this round did not try

- A function of Python over 100 lines, and the Files rule.
- macOS. The gate of the pull request runs there.
