# Trial: the first release

Done on Dec 30, 2026, for piece 25 of the [build plan](../BUILD-PLAN.md) and for RUN-3, REL-1 and OPN-2 of the [product requirements](../PRD.md).

[dod 0.1.0](https://github.com/rojcarranza/dod/releases/tag/v0.1.0) came out that day.
A coding agent pushed the tag, with the owner's yes, once GitHub's Mac had [passed every test](https://github.com/rojcarranza/dod/actions/runs/52833895268) on the commit.
[The workflow](https://github.com/rojcarranza/dod/actions/runs/52841597263) made the files, had the new dod judge the release, and published it.

## Installing it

Each line ran on Linux on x86-64, in an empty folder and with an empty home folder.

| Tried | Result |
|---|---|
| `sha256sum -c SHA256SUMS` | The five archives have the checksums it names |
| The `curl` line of the notes | `dod --version` prints `dod 0.1.0` |
| `mise install github:rojcarranza/dod@0.1.0`, then `mise use` of the same in a project | `mise exec -- dod --version` prints `dod 0.1.0` |
| `mise use --global github:rojcarranza/dod`, the line that the notes gave | Refused. mise 2026.12.22 hides a release for its first 24 hours |
| `mise use --global "github:rojcarranza/dod[minimum_release_age=0s]"` | `dod 0.1.0`, with mise 2026.7.0, 2026.10.1 and 2026.12.22 |

The fourth line would fail again on the first day of each later release, and on that day an older dod judges nothing.
So the README now gives the fifth. It turns the wait off for dod alone.
No test could find this before, because mise sees a release only once it is out. [Releasing dod](../releasing.md#make-one) now has a step for it.
