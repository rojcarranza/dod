# dod

A definition of done for software projects, proven by a program instead of claimed.

dod checks your project against one written standard and tells you, or your coding agent, what is left to fix.

## Why

Coding agents write more and more of the code, and "all checks pass" is easy to say.
Four things go wrong, and none of them shows in the change itself:

- **A check never ran**, and the change is still called done.
- **A limit was loosened** by the same change that needed it loosened.
- **Two changes clash.** Each passes alone, and together they break main.
- **Tools differ.** A change passes on one computer and fails on the next.

dod refuses a change until every check that applies has run and passed, with the tool versions your project pins, on a branch that holds all of main.
It calls no AI model and changes none of your files.

## Install

You need Git, curl and [mise](https://mise.jdx.dev), on Linux or macOS.

```sh
mise use --global "github:rojcarranza/dod[minimum_release_age=0s]"
```

Without mise, take [a release](https://github.com/rojcarranza/dod/releases/latest).

## Quick start

In a project on GitHub ([or elsewhere](docs/usage.md#a-project-on-bitbucket-or-another-host)):

```sh
cd your-project
dod check
```

It builds the project and runs its tests, so use it only on code you trust.
The first run usually refuses and lists what to fix, as in this excerpt.
The arrow keys move through the list:

```text
✗ format  1 to fix
   1  src/lib.rs:1  rustfmt would lay this out differently

not done  1 to fix, 10 of 14 rules met
```

[Set up a project](docs/usage.md) takes you from there to a pass.

## Commands

| Command | What it does |
|---|---|
| `dod check` | Judges the project and refuses when something is left |
| `dod check --static` | Checks without the tests, not enough to merge |
| `dod join <folder>` | Answers for every system together |
| `dod report` | Prints the same report and never refuses |
| `dod release <tag>` | Judges the checked-out commit as that tag's release |
| `dod show [<part>]` | Opens the last report, or one part |
| `dod prop [--bytes] <file or folder>...` | Runs Shell property or fuzz tests, each on 256 generated inputs |
| `dod block` | Prints the standard's text for your `AGENTS.md` |
| `dod --version` | Prints dod's version |

## What a pass means

A pass means that the project met every rule dod checked, and the report names the rules it did not check.
It does not mean that the project is safe to ship or free of bugs.
[What a pass leaves out](docs/pass-leaves-out.md) lists what dod trusts and which faults it can miss.

## Documentation

- [Set up a project](docs/usage.md)
- [The rules of the standard](standard/rules.md)
- [All documents](docs/README.md), from the vision to the build plan

## Contributing

Report a bug or ask a question in the [issues](https://github.com/rojcarranza/dod/issues).
Before you change dod, read [AGENTS.md](AGENTS.md).

## License

[MIT](LICENSE)
