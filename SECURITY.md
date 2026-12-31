# Security

Report a vulnerability in dod [in private, through GitHub](https://github.com/rojcarranza/dod/security/advisories/new).
Only you and the maintainer see it.
Do not open an issue for it, because anyone can read that.

Say what an attacker could do, and give the steps or a small project that show it.

A fix comes with a new release. Older ones get none, since a dod older than the newest release judges nothing.

Judging a project runs its build scripts, macros and tests, so code in a project you check can do what you can do.
That is by design, and [what a pass leaves out](docs/pass-leaves-out.md) lists it with every other thing dod trusts.
A change that dod passes and should refuse is a bug like any other: open an [issue](https://github.com/rojcarranza/dod/issues).
