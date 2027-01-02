# 0017 A change to dod's documents alone merges without the owner's Mac

Status: accepted
Date: 2027-01-01

## Context

A change to dod from a branch of its own waits for a result from a Mac of the owner ([decision 0015](0015-the-owners-mac-before-a-merge.md)).
Someone has to start that run for every push, and again each time main moves on.
A change that only corrects a document waits as long as one to the program, though no document runs on a Mac.
Rule R11 allowed no exception, so the gate could not tell the two apart.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| The Mac's result for every change, as before | R11 with no exception | Each correction of a document waits for a Mac |
| `dod join` lets any project leave a system out for documents | One rule for every project | A looser verdict for projects that did not ask for it, and dod's last release would still refuse |
| dod's own gate takes the results of Linux alone for documents | No wait for the Mac, and no change to what dod says of any other project | A fault that only a Mac shows in such a change appears after the merge |

## Decision

The third.

- **What counts as documents.** Each path that the change adds, edits, deletes or moves, under its old name and its new one, is `README.md`, `CHANGELOG.md`, `VISION.md`, `SECURITY.md` or a file under `docs/` that ends in `.md`. It is a plain file on both sides, and no link or program.
- **What does not.** `AGENTS.md` and `CLAUDE.md` are read by the gate and by agents, `standard/` is built into the program, `skill/` is part of a release, and a test reads the Markdown files under `crates/`. A change to one of them needs the Mac, and so does one that holds any other file beside its documents.
- **What is compared.** The head commit and main's newest one, which the head has to hold. Where the two cannot be compared, the change counts as any other.
- **Who judges.** The change's own build and dod's last release both run the whole gate on Linux, and both have to pass. A result that leaves changed lines to `dod join` is not enough by itself, so that change waits for the Mac too.
- **Where the comment says so.** It names Linux as the one system that judged the change, and says why.
- **A fork's change** still gets GitHub's Mac, which nobody has to start.

## Consequences

- Rule R11 of the [design](../ARCHITECTURE.md#101-rules-to-prove) names this one exception.
- GitHub's Mac runs the first stage and every test on main after the merge, as for every change. When it fails there, main is mended before the next change, and no release comes from that commit.
- No other project gains by it: `dod join` and [the gate to copy](../../standard/gate.yml) stay as they are.

## How we will check that it holds

The TLA+ spec of R11 gains changes of documents alone, and a setting that leaves the Mac out for any change, which has to break the rule.
Tests run the gate's own script on both sides of the line: documents alone, a document beside one other file, a file that moves into or out of `docs/`, a link and a commit that lacks main's newest.
