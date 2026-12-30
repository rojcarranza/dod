# 0016 A project moves its code to another layout in a change of its own

Status: accepted
Date: 2026-12-30

## Context

Format asked for code that main's formatter settings and the change's both pass.
A layout of two spaces never passes under settings that ask for four.
So a change with new settings was refused, with the code laid out anew and without it, and no order of changes moved a project to another layout.
Coverage would have refused such a change next, for each old line that no test runs.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| A file that equals what the pinned formatter makes of main's, under the change's settings, holds only main's code. Those settings alone judge its layout | No list to keep, and one rule for every formatter. Code of the change's own never gains by its settings | A move to another layout is a change of its own |
| The settings that are not on a list of looser ones count as the change sets them | A change may move the layout and do other work | A list for each formatter and release, where one missing key lets a change loosen its own verdict. A wider line stays out of reach, and Coverage still refuses old code |
| The rule stays, and the owner merges a new layout past dod | No new code | A merge past the gate, in every project that wants another layout |

## Decision

The first. [design/checks.md](../design/checks.md#another-layout) says how dod decides it.

## Consequences

- Rule R2 of the [design](../ARCHITECTURE.md#101-rules-to-prove) names this one exception.
- A change can move the code to a looser layout, such as a wider line. The looser setting then stands in every report, as before.
- A change that only names the settings which main's code already follows passes too.

## How we will check that it holds

The proof of R2, and samples in Rust and Shell on both sides: a change that only moves the layout passes with old untested code in it, and one line of its own in such a file refuses.
