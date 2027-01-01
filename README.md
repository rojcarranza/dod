<div align="center">

# dod

**Your coding agent says "done". dod checks.**

[Install](#install) · [Quick start](#quick-start) · [Agents](#with-a-coding-agent) · [Documents](docs/README.md)

[![Tests on main](https://github.com/rojcarranza/dod/actions/workflows/main.yml/badge.svg)](https://github.com/rojcarranza/dod/actions/workflows/main.yml)

</div>

A definition of done for software projects, proven by a program instead of claimed.
dod judges each change to a Rust, Shell or Python project by [14 rules](standard/rules.md), and tells you or your agent what is left to fix.

![7 tests pass and 1 is skipped. dod refuses the change and opens the skipped test.](docs/images/check.gif)

*The tests pass, and dod refuses: the skipped one hid an overflow. A [real run](docs/images/README.md), waiting cut.*

## Why

"All checks pass" is easy to say, and can hide four things:

- **A check never ran**, and the change is still called done.
- **A limit was loosened** by the same change that needed it loosened.
- **Two changes clash.** Each passes alone, and together they break main.
- **Tools differ.** A change passes on one computer and fails on the next.

dod refuses a change until every check that applies has run and passed, with the tools your project pins, on a branch that holds all of main.
It calls no AI model and changes none of your files.

## Install

On Linux, macOS or [Windows with WSL](docs/usage.md#use-dod-on-windows), with [mise](https://mise.jdx.dev):

```sh
mise use --global "github:rojcarranza/dod[minimum_release_age=0s]"
```

Without mise, this puts `dod` in the current folder:

```sh
curl -fsSL "https://github.com/rojcarranza/dod/releases/latest/download/dod-$(uname -s)-$(uname -m).tar.gz" | tar -xz dod
```

## Quick start

In a project on GitHub ([or elsewhere](docs/usage.md#a-project-on-bitbucket-or-another-host)):

```sh
cd your-project
dod check
```

It builds the project and runs its tests, so use it only on code you trust.
The first run usually refuses, and each issue says what to write:

![One issue: what dod saw, why it matters and what to write.](docs/images/issue.png)

[Set up a project](docs/usage.md) takes you from there to a pass.

## With a coding agent

```sh
npx skills add rojcarranza/dod
```

Type `/dod` in Claude Code or Copilot, or `$dod` in Codex.
The agent mends what dod refuses and opens one pull request for you to merge.
In [recorded sessions](docs/trials/skill.md), all three took a small change from planted faults to a pass in under four minutes.

## On every pull request

[One workflow to copy](docs/usage.md#8-put-the-gate-on-github) lets GitHub block what dod refuses, and leaves a comment:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/pull-request-dark.png">
  <img alt="dod's comment on a pull request: passed, all 14 rules." src="docs/images/pull-request.png">
</picture>

## Commands

| Command | What it does |
|---|---|
| `dod check` | Judges the project and refuses when something is left |
| `dod check --static` | Checks without the tests, not enough to merge |
| `dod show [<part>]` | Opens the last report, or one part |

[All commands](docs/usage.md#commands)

## What a pass means

The project met every rule dod checked, and the report names those it did not check.
It can still have bugs: read [what a pass leaves out](docs/pass-leaves-out.md).

## Contributing

Bugs and questions go in the [issues](https://github.com/rojcarranza/dod/issues).
Before you change dod, read [AGENTS.md](AGENTS.md).

[MIT](LICENSE) license
