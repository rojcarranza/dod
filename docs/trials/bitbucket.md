# Trial: a public project on Bitbucket

Done on Dec 31, 2026, for piece 61 of the [build plan](../BUILD-PLAN.md) and for WRK-4 and WRK-5 of the [product requirements](../PRD.md).

The build of the change that holds this page judged a clone of [SnakeYAML](https://bitbucket.org/snakeyaml/snakeyaml), a Java library on Bitbucket Cloud, on Linux.
No token was set, and nobody was asked for anything.

| Tried | Proven merge |
|---|---|
| A branch at `e65c7f0`, the newest commit of `master` that day | Not run: the commit holds main's newest commit on its host, and nothing that dod can read there stops a merge |
| The commit before it | Fail: the commit lacks `e65c7f0`. The hand-over gives `git fetch origin master` and has the branch take in `origin/master`, and names no `gh` command |
| `origin` at the address of a project that does not exist, for which Bitbucket wants a sign-in | Not run: Git could not read origin with no question |

- `git ls-remote --symref origin HEAD` named `master` as the default branch. dod read it and its own newest release from GitHub in under a second.
- What was asked for read as not run each time, and the merge rule was listed as not known.
- `dod report` found nothing to say of the Java code, since dod does not judge Java yet. It asked for the pins and the table of tests that a project adds to start.

## What this does not show

- A private project, where Git has a sign-in to use.
- A Data Center server, or a host that is neither GitHub nor Bitbucket.
- Windows, where a sign-in helper of Windows may answer Git in WSL.
