# 0008 curl asks the host

Status: accepted
Date: 2026-12-26

## Context

dod reads its newest release, the merge rule on main and the issues that a change names from GitHub over HTTPS.
Plain Git reads main's newest commit, there and on other hosts ([decision 0013](0013-bitbucket.md)).
The design wants one program file, with no runtime beside it.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| Run the computer's `curl` | No new package in dod, and the computer's own proxy and certificates apply. macOS and GitHub's runners have it | One more program that has to be there, beside Git |
| Build an HTTP and TLS client into dod | Nothing else to have | Some tens of packages, which every release of dod would have to keep safe |
| Run `gh` | GitHub's own sign-in | A public project could not be read without a sign-in |

## Decision

`curl`, without the settings of whoever runs it.
A token goes to it on its input, because other programs can read an argument.
What went wrong is told from curl's exit code and not in its words, which may hold a proxy's password.
A missing `curl` leaves what it would have read unknown, and the gate refuses.

GitHub answers 60 questions an hour to its API from one address without a sign-in, and every computer of an office may share that address.
So `curl` asks the API only for what no page or plain Git gives: the issues first, since a verdict needs them, and then the merge rule, which refuses nothing.
dod's newest release comes from the address that GitHub sends `releases/latest` on to. That page does not count among the 60, and it gets no token.
Once GitHub refuses, dod asks for nothing more that counts, and starts no test for a change that cannot pass.

No option or variable points dod at another address, since that would be a way past the gate.
dod's own tests put a stand-in for `curl` first on the search path, with recorded answers.

## Consequences

`curl` joins what dod trusts, on the page of [what a pass leaves out](../pass-leaves-out.md).

## How we will check that it holds

The samples in `crates/dod/tests/e2e_host.rs`.
