# 0013 Bitbucket is read with plain Git

Status: accepted
Date: 2026-12-29

## Context

The owner's work projects are on Bitbucket, and dod reads facts from GitHub alone.
Bitbucket Cloud and Data Center answer through different APIs, and each API needs a token for a private project.
Cloud's own issue tracker is gone.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| Plain Git for main, and nothing else from the host | No token and no new sign-in, and one way for Cloud and Data Center | dod does not know the merge rule and reads no issue |
| Each host's API, with a token | The merge rule and the builds | Two adapters, a token on each computer, and facts that only some plans hold |

## Decision

The first.

- For each project whose `origin` is not on github.com, `git ls-remote --symref origin HEAD` gives the default branch and its newest commit, with the user's own Git sign-in. It asks nothing on the terminal. With no answer, Proven merge reads as not run, and the other checks take main from this computer.
- The merge rule is listed as not known.
- Proven merge refuses a branch that lacks main's newest commit. A branch that holds it reads as not run, because nothing that dod can read stops a merge. It never reads as a pass.
- What was asked for reads as not run and says why.
- A `dod:` mark may name an issue key, such as `ABC-123`, because there is no GitHub issue to number.
- dod's own newest release still comes from GitHub, from the address of its page ([decision 0008](0008-curl-asks-the-host.md)).
- Plain Git reads main of a project on GitHub too, since GitHub's API has a limit of questions an hour and Git's own protocol does not count among them. There it asks the project's address on github.com and not `origin`, with none of this computer's or the project's settings of Git. Else `url.<address>.insteadOf` could name a folder as GitHub. `GH_TOKEN` gives it the sign-in for a private project.
- R10 names GitHub's merge rule, so it claims nothing on another host. Its replay, that dod refuses a branch that lacks part of main, holds there too.

## Consequences

A project on Bitbucket cannot read as done, because two rules read as not run there.
That is accepted while such a project only reports ([decision 0014](0014-report-first-and-wsl.md)).
A stored proof and a push guard, as for a private project on GitHub, could let both pass later, and no piece plans them.
Plain Git was tried on two public Cloud projects with no token. No Data Center server was tried.

## How we will check that it holds

Samples with recorded answers, one real read of a public Bitbucket project outside the gate, and R1, R10 and R12 in the [design](../ARCHITECTURE.md).
