# 0004 The host says what the newest version is

Status: accepted
Date: 2026-12-25

## Context

Every project answers to the latest version of the standard.
The model showed that fixing never ends when two computers each write their own version's block.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| Ask GitHub for dod's newest release, and refuse with an older one | One version everywhere, with nothing to edit in a project | Every release reaches every project at once, and can refuse a change that passed the day before |
| Each project pins dod | A verdict that changes only when the project moves | Projects stay behind, which the owner refused |

## Decision

Ask GitHub. An older dod refuses and says to update.
With no network it runs, says that the version was not checked and lists no change to the block.
The host job always installs the newest release, so its answer is the one that counts.

The same need for facts from the host holds for an issue and for a layer that runs after the merge.
So one commit can get another verdict when the host's answer changes. The report records a checksum of what dod read in each answer.

## Consequences

The requirements change in two places: RUN-3 names the host's answers, and RUN-4's sample expects each check that reads the host to read as not run.

## How we will check that it holds

R12 in `proofs/tla/`, and a sample with an older dod.
