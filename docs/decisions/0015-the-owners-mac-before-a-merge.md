# 0015 A Mac of the owner judges a change to dod before its merge

Status: accepted
Date: 2026-12-30

## Context

dod's gate has to pass on Linux and on macOS.
GitHub gives an account few Macs at once, and each check of a change needs one for about half an hour, and two of them once dod has a release.
So changes wait for a Mac, one behind the other, while the owner has Macs that could do it.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| GitHub's Mac for every change | Nobody can write its result | Each change waits for a free Mac |
| A runner of GitHub Actions on the owner's Mac | GitHub starts it by itself | A workflow that a pull request brings can run there, and GitHub advises against it in a public project |
| A script on the owner's Mac, which sends its result as a branch | No wait for a Mac at GitHub, and no code of a fork on the owner's Mac | Someone has to start it, and whoever can push can write a result by hand |

## Decision

The third, for the branches of dod itself.

- `scripts/mac-check.sh <commit>` runs the gate on the commit and sends the result files as the branch `mac-result/<commit>`.
- The gate waits up to five hours for that branch, and `dod join` judges what it holds as the file of any system. [Decision 0017](0017-documents-alone.md) later excepts a change that touches documents alone.
- The change of a fork gets GitHub's Mac, as before. So does every project that copies [the gate](../../standard/gate.yml).
- GitHub's Mac runs the first stage and every test on each commit of main, and a release is published only from a commit that passed there.

## Consequences

- A result can be written by hand by anyone who can push to dod. Such a person can also change the gate's workflow, so the owner's reading of the change stays what stops them.
- A fault that only GitHub's Mac shows appears after the merge, and is mended by the next change.
- The code of the change runs under the owner's account, with a home of its own and no sign-in in its variables, but in no sandbox.
- A commit needs a run of the script after each push, and a new one when main moves on.

## How we will check that it holds

The gate refuses a missing, a failed and an old result, and passes a good one: [tests](../../crates/dod/tests/int_mac_check.rs) on the scripts, a sample for `dod join`, and the [TLA+ spec](../../proofs/tla/Systems.tla) of R11 with a result from outside GitHub.
