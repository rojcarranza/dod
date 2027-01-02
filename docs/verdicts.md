# Verdicts on real changes

The changes that dod judged before they merged, one row each, and whether a reviewer found the verdict right.
[Section 7 of the product requirements](PRD.md#7-when-the-first-version-is-done) asks for 30 right ones in a row before dod 1.0, and says what counts:

- A real change is a pull request on dod or on a project it is piloted on. It changes code, and goes through the gate before it merges.
- A verdict is wrong when a change passed that should have been refused, or was refused and should have passed.
- After a wrong one dod is mended, a sample with that fault joins its tests, and the count starts again. A wrong pass also gets a row in [the record of wrong passes](wrong-passes.md).

## How a verdict is reviewed

The reviewer did not write the change.
They read its diff, its issue and dod's report of the last commit before the merge, and the report of each earlier commit that was refused.

- **A pass.** They look for what a rule of [the standard](../standard/rules.md) should have refused, such as a changed line that no test ran, a test that checks nothing, or an acceptance line whose test does not show it.
- **A refusal.** They look at each thing dod named, and whether it is so in the change.
- **No answer.** A run that ended without a verdict, such as one where GitHub did not answer, is none. The row says so, and the next run counts.

A change goes into the table in the order in which it merged, whether its verdict was right or wrong, so that no row can be picked.

## The record

It starts with the changes that merged after GitHub began to require dod's check on [roj](https://github.com/rojcarranza/roj), on Dec 31, 2026.
[The pilot's own trial](trials/first-pilot.md) holds the runs before that, and the planted fault. They count for nothing here.

Right verdicts in a row: **1 of 30**.

| # | Merged | Change | dod's verdict | Review | In a row |
|---|---|---|---|---|---|
| 1 | Dec 31, 2026 | [roj 297](https://github.com/rojcarranza/roj/pull/297): refuse a time of day that no clock shows | Passed on its one commit, 14 of 14 rules, 72 of 72 changed lines run | Right. One test tries every time of day and every offset of two digits against limits it states itself, and a property tries odd texts against a second reading of the rule. Each of the issue's three lines names a test that shows it. No test was taken out or made weaker | 1 |

A change that merged later than the last row and has none yet still waits for its review.
