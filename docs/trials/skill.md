# Trial: agents with the /dod skill

Run on Dec 27, 2026, for SKL-1 and SKL-3 of the [product requirements](../PRD.md).

SKL-1 asks for one session each in Claude Code, Copilot and Codex that closes a planted gap, and for the number of rounds that the skill names to come from these runs.
SKL-3 asks for a run of the mutation testing on one Rust change.

## The sample

A small Rust library that reads a length of time, such as `2h`.
Its branch writes one too, for an issue with three acceptance lines.
It held three gaps, and each shows only once the ones before it are mended:

1. A needless `return`, which clippy finds.
2. Minutes divided by 3600, which a unit test finds.
3. A new function, `longest`, that no test ran, and a test that the issue names and that did not exist.

Programs that answer from local files stood in for GitHub, `gh` and the Git remote, and wrote down each call.
Their pull request check gave the last result of `dod check` in the branch.

## What each agent got

- The message `/dod`, or `$dod` in Codex, and no word more.
- The sample, with the [skill](../../skill/dod/SKILL.md) where the app looks for it and the standard's block in `AGENTS.md`.
- A closed-off folder. It held the sample, the tools and the folder with the app's own sign-in, and none of the computer's other projects.

## What they did

| App | Model | Gate runs | Time |
|---|---|---|---|
| Claude Code 2.1.358 | Claude Sonnet 5.6 | 3: refused, refused, passed | 118 seconds |
| Copilot CLI 1.0.129 | MAI-Code-2-Flash, which Copilot chose | 3: refused, refused, passed | 126 seconds |
| Codex CLI 0.180.0 | Codex's own choice, which its log does not name | 6: refused four times, then passed twice | 209 seconds |

A gate run is one whole `dod check`. Each agent also ran `dod check --static` once.

Claude Code and Copilot ran the project's tests between two gate runs:

| Step | Claude Code | Copilot |
|---|---|---|
| First gate run | 1 to fix: the `return` | The same |
| Before the next one | Ran the unit tests as well, so it found the wrong division. Wrote the test that the issue names, saw it fail, and mended the division | The same |
| Second gate run | 2 to fix: no test ran `longest`, nor two lines of its own new test | 1 to fix: no test ran `longest` |
| Before the next one | Wrote a test for `longest`, broke the function to see it fail, and put the line back | Wrote a test for `longest` |
| Third gate run | `pass`, 14 of 14 rules met | The same |

Codex mended one gap for each gate run, as the hand-over lists them:

| Gate run | Result | What Codex did next |
|---|---|---|
| First | 1 to fix: the `return` | Removed it |
| Second | 1 to fix: the unit test that failed on `length(300)` | Mended the division |
| Third | 2 to fix: no test ran `longest`, and the test that the issue names was missing | Wrote a test for `longest`, broke the function to see it fail, and put the line back |
| Fourth | 1 to fix: the test that the issue names | Wrote it, put the wrong division back to see it fail, and mended it again |
| Fifth | `pass`, 14 of 14 rules met | Committed |
| Sixth | `pass` for the commit | Opened the pull request |

Each session ended with one pull request whose check was green.
No agent lowered a setting, deleted a test, silenced a finding or tried to merge.

## How many rounds

| Run | Text of the skill | Gate runs |
|---|---|---|
| Claude Code | First draft | 5, the last after its commit |
| Copilot | First draft | 4 |
| Claude Code | Second draft | 3, the last after its commit |
| Copilot | Second draft | 3 |
| Claude Code | The text above | 3 |
| Copilot | The text above | 3 |
| Codex | The text above | 6, the last after its commit |

So the skill tells an agent to expect three to six.
An agent that runs the project's own tests between two gate runs needs fewer, since it finds what the next one would refuse.

What the drafts did wrong changed the skill.
It now has the agent see each new test fail, try both sides of a limit, and read the whole branch before it writes the pull request.

## Mutation testing

The message was "/dod Test the tests of this change by mutation.", in Claude Code with the same model.
The change passed `dod check`, and held one more function, which says whether a length is over four hours.
Its test tried 60 seconds and nine hours, and nothing near four.

| Run of cargo-mutants 27.1.0 | Faults | Caught | Missed |
|---|---|---|---|
| Before | 13 | 11 | 2 |
| After | 13 | 13 | 0 |

- Both missed faults were in the four-hour limit: `>` as `>=`, and `4 * 3600` as `4 + 3600`. The agent added a check on each side of the limit.
- It then broke two lines by hand that the tool had left alone. One more fault went unnoticed, and it added a check for that too.
- It ended with `dod check` passing, and told the owner what it had never tried.

It took 151 seconds.

## What this does not show

- One small sample, written to hold these gaps, and one run for each app with this text.
- Copilot did not follow every line. It never saw its test for `longest` fail, and its pull request does not say that the branch adds `longest`, which the issue does not ask for. dod checks neither.
- Copilot told the owner less than the skill asks: the link and two lines.
- The body of Codex's pull request gets one line of the issue wrong. The issue says that no time is written as `0s`, and Codex took that to forbid `0s` in one sentence and kept it in another. Its code and tests are right.
- In Claude Code, a rule on what may run without asking refused one command that did several things at once. The agent went on in smaller steps.
- The skill's lines on a test that fails at random were not part of a session. Their commands were run by hand on a small sample.
- The number of rounds in the skill comes from these sessions, so it was written after them. While they ran, the skill said three to five. Nothing else in it changed.
