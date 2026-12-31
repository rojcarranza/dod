# Trial: someone else's project

Done on Dec 31, 2026, for piece 29 of the [build plan](../BUILD-PLAN.md) and for OPN-1 of the [product requirements](../PRD.md).

OPN-1 asks that the standard, the program and the skill name no tool, person or address that only dod's owner has, and that dod judges a project by someone else with no change to dod.

## The reading

A coding agent read the core of dod at [`ffd1a32`](https://github.com/rojcarranza/dod/commit/ffd1a32), and the files of [0.1.0](https://github.com/rojcarranza/dod/releases/tag/v0.1.0) as they are published.
It searched for the names that it knew of the owner's projects, computers and tools.
Then it listed each word in the texts and comments that is no English word, and each one with a capital inside a sentence, and read both lists, since a search finds only the names that someone thought of.

| Read | Names that lead to the owner | Only the owner has it |
|---|---|---|
| The [standard](../../standard/): the rules, the block and the workflow to copy | dod's own address, `github.com/rojcarranza/dod` | No |
| The program: every file under `crates/dod/src` and `crates/core`, tests among them | dod's own address | No |
| The [skill](../../skill/dod/SKILL.md) | dod's own address | No |
| The four released programs, for Linux and macOS | dod's own address. The folders in them are those of GitHub's computers that built them | No |
| The released skill | The same file as in the repository | No |

- **dod's address** is where the program asks for its newest release, where the workflow gets it and where the documents stand. Anyone can read it with no sign-in. A copy of dod under another name still asks there, until someone changes that line.
- **Tools.** Each one that dod starts or names is public, such as Git, curl, mise, shfmt, shellcheck, bats, betterleaks, TLC and the parts of Rust and cargo. The skill also names GitHub's `gh` and cargo-mutants.
- **People.** None is named, but for the account in dod's address and the copyright line of the license that ships with each program. One comment, in `line_endings.rs`, quotes "the owner's words of Dec 29, 2026" and does not say where they stand. They are WRK-6 of the requirements.
- **The tests of dod** ship with no release. Two of the samples that they hold name `roj`, a public project of the owner: an answer of GitHub, and a report on dod that lists the trial tests that dod once held for it.

## The run

The project is [mokevnin/easement](https://github.com/mokevnin/easement/tree/8b3e6decec37c3f857e3b69e50e5fe14865f5a2b), a public program under the MIT license, with 123 Rust files and two Shell scripts.
It belongs to another person. No commit in it is by dod's owner, and it does not use dod.
It was chosen because its own `mise.toml` pins Rust, cargo-nextest, shellcheck and betterleaks each at one exact release, so dod could run tools there with no file added.

The run took place on Linux on ARM, in a throwaway container with no sign-in to anything:

1. dod came by the `curl` line of the release notes, and is the published file by its checksum. No setting or variable was added for it.
2. The project's four pinned tools were installed beside its folder, at the releases it names.
3. `git clone`, and `dod check --json <file>` in the clone, at the project's newest commit, `8b3e6de`. The option only writes the report to a file too.

dod ended after 109 seconds with exit code 1: **refused, 5 of 12 rules met**.

| Rule | Answer | Looked at by hand |
|---|---|---|
| Rule file | Met. The missing block and lines are listed | The project has an `AGENTS.md` of its own, with nothing of dod's |
| Types | Met. dod says that `cargo check` built 109 files | It built 108, and dod [counts one twice](#two-faults-of-dod). The other 15 are samples for the project's tests, which no build reads. dod lists them |
| Files | Met. 14 code files over 1,000 lines are listed, as main has them too | |
| Proven merge | Met. The three gaps of the merge rule are listed | GitHub gives the same rule |
| Release | Met. No version was raised | |
| Format | Refused. rustfmt would change one file, and shfmt is not pinned | rustfmt alone says the same of that file. It is one of those samples, so the project's own `cargo fmt --check` passes |
| Lint | Refused. clippy and shellcheck found nothing new, and the length of a Shell function needs shfmt | `mise.toml` names no shfmt |
| Honest tests, exceptions | Refused. What a Shell script skips or silences needs shfmt too | The same |
| Tests run | Refused. `AGENTS.md` has no table of test layers | It has none |
| What was asked for | Refused. The clone stands at main, so it holds no change that could name an issue | |
| Secrets | Refused. betterleaks gave no report | [A fault of dod](#two-faults-of-dod) |
| Fixes bring tests, coverage | Do not apply, since nothing changed | |

So dod judged the project as it stands. It named each missing pin, table and line with what to write, and nothing in dod had to change for that.
Most of the refusal says that the project has not set dod up. Two parts do not: the sample file is not laid out as rustfmt would, and Secrets was never judged, through a fault of dod.
None of it says how good the project is.

Nothing was changed there, and nothing was posted.
dod only asks GitHub for what it reads, which was four answers here, and with no sign-in in the container nothing could have been written.
After the run `git status` was empty, and the clone was thrown away.

## Two faults of dod

Neither lets a fault pass, and dod would have refused the project without them too. Without the first, Secrets would have been judged, so 5 rules met might have been 6. dod's main has both on this day.
This page holds documents alone, so other changes mend them.

- **An older betterleaks.** The project pins 1.10.1. dod starts `betterleaks filesystem`, a command that 2.0.3 has and 1.10.1 does not, so Secrets read as not run. That is the safe answer, but its words are wrong: they name the project's settings or a file as the cause, where the pin is too old. The [guide](../usage.md#1-pin-the-tools) does not say which release dod needs either.
- **A file read by a path with `..` in it.** One test program of the project takes in `tests/common/mod.rs` as `../common/mod.rs`. dod counts it as a file of its own, `tests/library/../common/mod.rs`. In a small sample where nothing else took the file in, dod refused a new clippy finding in it, and also said that no build reads it.

## What this does not show

- A pass on a project by someone else.
- A private project, or one of a company. Later pieces of the build plan add what those need.
- A change to such a project, or its tests. dod runs only the tests that the rule file names, and this one names none.
- The skill in the hands of someone else.
- More than one project, or more than one system.

A second coding agent, which had no part in the work, checked this page against the output of the run, the project's files and dod's source. Its findings are worked in, but for one: neither fault has an issue yet.
No output was kept of GitHub's own rule, the small sample, the checksum, or the state of the clone after the run, so it could not check those.
