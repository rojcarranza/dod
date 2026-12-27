# 0011 The plan check scripts are fetched, not copied

Status: accepted
Date: 2026-12-27

## Context

`scripts/plan-first.sh` and `scripts/proofs.sh` were copied from the `new-project` skill of [rojcarranza/skills](https://github.com/rojcarranza/skills), where their tests are.
A later version of them has to get past two checks in dod.
dod's gate wants tests to run 95% of the changed lines.
The plan check refuses any other file beside a change to itself, so the pull request that changes the scripts cannot bring those tests.
Tests in an earlier pull request would fail on the old scripts, where they test what only the new ones do.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| Two short scripts that fetch the skill's scripts at one named commit | An update changes a few lines, which three tests on main already run | The scripts' text is no longer read in dod, and a run may need the network |
| Copy the skill's tests along with the scripts | The text and its tests stay in dod | The skill's plan check would have to accept its own tests first, and every change to dod would run them |
| Lift the gate for each update | Nothing to build | A yes from the owner each time, and new lines that nothing in dod tests |
| A Git submodule | Git names the commit | A new worktree leaves it empty |

## Decision

The first.
dod no longer copies the two scripts.
It holds two short scripts under the same names, which fetch the skill's scripts at one named commit, check the SHA-256 hashes of both on every run, and run them or refuse.
Nobody copies the full scripts back in.

An update is one pull request with nothing else in it.
It changes the commit and the two hashes in both short scripts, and `.github/workflows/plan-first.yml` when the skill changed that file.
dod's copy of the workflow keeps naming its checkout action by commit.

[Piece 44 of the build plan](../BUILD-PLAN.md#pieces) puts the tests on main first, because the switch may bring no other file.

## Consequences

- A change to the scripts is read in the skills repository. dod's pull request shows the commit and the hashes.
- Each computer needs the network once for each version, and a fresh runner on GitHub needs it on every run. Without the files and without the network, the check refuses.
- The skills repository has to stay public.

## How we will check that it holds

The tests of piece 44, and the hash check in the short scripts on every run.
