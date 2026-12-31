# Trial: the first release

Done on Dec 30 and 31, 2026, for piece 25 of the [build plan](../BUILD-PLAN.md) and for RUN-3, REL-1 and OPN-2 of the [product requirements](../PRD.md).

[dod 0.1.0](https://github.com/rojcarranza/dod/releases/tag/v0.1.0) came out on Dec 30.
A coding agent pushed the tag, with the owner's yes, once GitHub's Mac had [passed every test](https://github.com/rojcarranza/dod/actions/runs/52833895268) on the commit.
[The workflow](https://github.com/rojcarranza/dod/actions/runs/52841597263) made the files, had the new dod judge the release, and published it.

## Installing it

Each line ran on Linux on x86-64, in an empty folder and with an empty home folder.

| Tried | Result |
|---|---|
| `sha256sum -c SHA256SUMS` | The five archives have the checksums it names |
| The `curl` line of the notes | `dod --version` prints `dod 0.1.0` |
| `mise install github:rojcarranza/dod@0.1.0`, then `mise use` of the same in a project | `mise exec -- dod --version` prints `dod 0.1.0` |
| `mise use --global github:rojcarranza/dod`, the line that the notes gave at first | Refused. mise 2026.12.22 hides a release for its first 24 hours |
| `mise use --global "github:rojcarranza/dod[minimum_release_age=0s]"` | `dod 0.1.0`, with mise 2026.7.0, 2026.10.1 and 2026.12.22 |

The fourth line would fail again on the first day of each later release, and on that day an older dod judges nothing.
So the README and the notes now give the fifth. It turns the wait off for dod alone.
No test could find this before, because mise sees a release only once it is out. [Releasing dod](../releasing.md#make-one) now has a step for it.

## Four computers

Each judged one commit, [`2cec7ee`](https://github.com/rojcarranza/dod/commit/2cec7ee60c8b8d06f1fd85504190af865fa043c4), with the same main, and wrote its report with `dod check --json`.
The commit changes documents alone, so 12 of the 14 rules apply. Every test of dod ran all the same.

| Computer | Which dod | Rules met | Differs from the first report in |
|---|---|---|---|
| Linux on x86-64, of GitHub | 0.1.0 as released | 12 of 12 | |
| Linux on x86-64, of the owner | 0.1.0 as released | 12 of 12 | When each check started and how long it took |
| A Mac with Apple silicon, of the owner | The build of the commit, whose code is that of 0.1.0 | 12 of 12 | The same, and the name of the system |
| A second Mac with Apple silicon, of the owner | 0.1.0 as released | 12 of 12 | The same, and the name of the system |

No other field differed. That includes the verdict, each check's result and words, the version of each tool, the checksum of each answer of GitHub, and what is listed and refuses nothing.
No check failed in these four, so none holds a log.
The first Mac counts by the build of the commit, because [GitHub's limit](#two-verdicts-on-one-change) left the released dod there without two answers.

## Two verdicts on one change

[The pull request that holds this page](https://github.com/rojcarranza/dod/pull/144) is the first change that both the change's own build and dod's last release judged.
On its first commit they disagreed:

| Judge | Linux | macOS |
|---|---|---|
| The change's own build | 12 of 12 | 12 of 12 |
| 0.1.0 | 12 of 12 | 10 of 12: GitHub's limit of requests was used up, so two rules had no answer |

A rule with no answer is not met, so the gate refused the commit, and its comment named the judge, the system and the cause.
Later both passed the same commit on the second Mac.
A merge needs both to pass. So this page is on main only because both passed a later commit.

## What this does not show

- A report of a change to code. It also counts how many lines of the whole project the tests ran. On dod itself, two runs of one commit gave 20,370 and 20,384 of 23,746, because some lines ran only when a test reached its time limit on a busy computer. The number decides nothing, and since piece 85 of the [build plan](../BUILD-PLAN.md) the runs of one commit agree on it.
- Linux on ARM and a Mac with an Intel processor. The release workflow only started the new dod there, with `--version`.
