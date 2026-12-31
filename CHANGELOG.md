# Changelog

What each release of dod changes for the projects that use it.
The [notes of each release](docs/releases/) say how to install it and how to go back.

## 0.2.0

- dod judges Python: its format with ruff or Black, its lint and function length, its types with mypy, its tests with pytest, and the lines they ran with coverage.py.
- dod reads a project on Bitbucket or another host than GitHub with plain Git. `dod report` is the command to run there, and `dod check` never passes such a project.
- A test layer may name more than one command, as for more than one Cargo workspace. The standard's block says so, and `dod block` prints the new words.
- dod refuses more faulty changes: a Shell file under any name that a script runs it by, a directive that keeps shellcheck from a script, build settings that hide a failing test, and a second address of `origin` that names another main.

## 0.1.0

The first release.

- `dod check` judges a change by [the 14 rules of the standard](standard/rules.md) and refuses it until each check that applies has run and passed. It judges Rust and Shell, in projects on GitHub.
- `dod show` opens each issue with its place, its cause and what to write. A coding agent gets the same as one list of orders.
- `dod join` gives one answer for every system that a project names, and `dod release` judges a tag.
- `dod prop` runs property and fuzz tests for Shell, each on 256 generated inputs.
- dod installs as one program on Linux and macOS, on x86-64 and ARM. It no longer has to be built from a commit.
- A dod that was built from an earlier commit calls itself 0.0.0. It judges nothing once this release is out, so install this one in its place.
