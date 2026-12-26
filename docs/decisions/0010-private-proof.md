# 0010 A private project is held by a stored proof

Status: accepted
Date: 2026-12-26

## Context

On a free plan GitHub refuses no merge in a private repository.
The owner answered, as question 16 in [idea.md](../idea.md), that a stored proof of each passed check and a guard on pushes hold such a project.
The first Swift project is private, so both start with Swift.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| A stored proof in the clone, and `dod guard` in Git's push hook | No paid plan and no job on the host | The host's own refusal. Five ways round it |
| GitHub Pro, about 4 USD a month | GitHub itself refuses the merge | A paid plan, and a run on the host for each change, on macOS for a Swift app |
| A proof committed to the project | It travels with a push to other computers | dod writes nothing that git tracks, and a commit cannot hold its own proof |

## Decision

The first. GitHub Pro can be added later without undoing it.

- A passed check of a commit with no uncommitted changes stores the proof in `dod/` in Git's common folder of the clone. Linked working copies share it. It is written whole or not at all, and section 7 of the [design](../ARCHITECTURE.md) lists what it holds.
- `dod guard`, run by Git's pre-push hook, refuses a branch whose newest commit has no proof of a passed check of that very commit. It passes deletes and release tags on to the project's own hook rules.
- The guard does not ask whether main moved since the check. Merges come hours later, and a push cannot see them.
- A commit on main counts as proven when a stored proof has the same tree. A squashed merge of a branch that held all of main keeps the tree.
- A rule file for cc-safety-net refuses an agent's `git push --no-verify`. Version 2.12.0 lets it through by default, and such a rule still misses `git -C <folder> push --no-verify` and a push that points Git at another hooks folder. So main is read afterwards too.

## Consequences

The proof is on one computer. A push from another computer needs a check there.
[What a pass leaves out](../pass-leaves-out.md#a-private-project) lists the five ways round.
Every push of a project that needs Xcode needs a passed check on a Mac.

## How we will check that it holds

R16 and R17 in the [design](../ARCHITECTURE.md), and samples that push with and without a proof.
