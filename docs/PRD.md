# dod: product requirements

Status: approved 2026-12-25

This document says what dod must do, what it must not do, and how each requirement is shown to hold.
[VISION.md](../VISION.md) says why it exists, [idea.md](idea.md) holds the owner's decisions, and [standard.md](standard.md) holds every control.
How the program is built belongs to the design, in `ARCHITECTURE.md`.
With the design, proofs of dod's own core rules joined it as TST-7, and RUN-3 and RUN-4 changed to cover what dod reads from the host. The owner approves those by merging the pull request that holds them.
The design, in [ARCHITECTURE.md](ARCHITECTURE.md), answers section 11 and each `[NEEDS CLARIFICATION]` marker below.
What is built so far is in the State column of section 6.

The first draft was written on Dec 16, 2026.
Since then the owner required all six test layers, changed the pilot and the name, answered question 20 and approved the vision.
On Dec 22, 2026 the owner answered the twelve questions of section 12, asked for a whole pre-production list of tests, and approved this document.
On Dec 25, 2026 seven parts of Rattle's checking process and fourteen ideas from blood joined it, and section 13 lists them.
They came after that approval, so they needed a second one, and the owner gave it by merging the pull request that added them.
The owner later dropped one of those parts, the scan for the owner's own names ([decision 0007](decisions/0007-drop-the-scan-for-the-owners-names.md)).
On Dec 25, 2026 the owner settled which tests count for coverage and when Python joins if dod is written in it, and approved the wording of RUN-3, SET-5 and section 11.
On Dec 26, 2026 the owner moved the start of Swift and of private projects forward to the roj pilot, and section 12 says what changed. The owner approves it by merging the pull request that holds it.
On Dec 29, 2026 the owner added work support: Java, Python and Go, projects on Bitbucket, and Windows through WSL. Section 12 says what changed, and the owner approves it by merging the pull request that holds it.
A `[NEEDS CLARIFICATION]` marker in this document now names a point the design settles, and section 11 lists each one.

## 1. The problem

An owner of several projects lets coding agents write most of the changes.
Four things go wrong, and none of them shows in the change itself.

| What goes wrong | What it looks like |
|---|---|
| An agent's claim proves nothing. | "All checks pass" can mean that a check never ran. |
| A check is loosened unseen. | A change lowers a limit and brings the code that needs it, in one merge. |
| Two changes pass alone and break main together. | Each was tested without the other. |
| Computers disagree. | The same change passes with one version of a tool and fails with the next. |

The gaps are real in good projects too.
In a trial, 8 of 10 merged changes of [roj](https://github.com/rojcarranza/roj) had under 95% of their changed lines run by a test, and nothing said so.
Section 9 has the numbers.

## 2. Who it is for

| Who | What they need |
|---|---|
| The owner of several projects | One standard for all of them, and a result they can trust without reading every line. |
| A coding agent: Claude Code, Copilot or Codex | An ordered list of fixes, with a check for each that says when it is done. |
| Anyone who adopts dod | A core that asks for nobody else's tools, names or habits. |

The first two come first.
The third is why the core stays free of the owner's own tools.

## 3. How it works

dod is three things: one written standard, a program that checks a project against it, and a skill that lets an agent close the gaps.
The program only checks. The agent writes every file. The owner approves one pull request.
dod owns one thing: the verdict on whether a project is done.
Done means technically ready to ship to production and built well, and every rule in the standard is there for one of those two reasons.

```mermaid
flowchart LR
  main[main's settings] --> program
  change[The change] --> program
  tools[Pinned tools] --> program
  program[dod checks] --> report[Report]
  program --> handover[Hand-over]
  handover --> agent[The agent fixes]
  agent --> change
  report --> owner[The owner approves the pull request]
```

One change, from the first check to the merge:

```mermaid
sequenceDiagram
  participant C as dod
  participant A as Agent
  participant H as Host, such as GitHub
  participant O as Owner
  A->>C: check my change
  C-->>A: report and ordered fixes
  Note over A: fixes one gap at a time
  A->>C: check again
  C-->>A: no gap left
  A->>H: push and open a pull request
  Note over H: runs dod on a branch that holds all of main
  H-->>O: the report, in the pull request
  O->>H: approve and merge
  Note over H: refuses the merge when the check failed or main moved on
```

Every check gives one of five results, and a gate treats them differently:

```mermaid
flowchart LR
  check[One check] --> pass[pass]
  check --> fail[fail]
  check --> na[does not apply, on proof]
  check --> notrun[not run]
  check --> stated[stated: only an agent's line says so]
  pass --> go[The gate lets it through]
  na --> go
  fail --> stop[The gate refuses]
  notrun --> stop
  stated --> listed[Listed, and never counted as met]
```

## 4. What it must not do

- It calls no model and asks no questions.
- It writes none of the project's files, and it never commits, pushes or opens a pull request.
- It has no command that lets a change past a refusing gate, not for an urgent fix and not on the owner's word.
- It downloads and installs no tool. A tool manager does that.
- It has no linter, formatter, type checker or scanner of its own. It keeps a small check only where no tool exists, such as a line count.
- It keeps no report in the project.
- It does not ask a project for a nightly run, an AI review, a `.no-mistakes.yaml`, backpass, a product document, an architecture file or a policy engine. Contract tests left this list on Dec 22, 2026: section 5 asks for one where a project publishes an interface.
- It does not replace today's baseline yet. Moving projects across is later work.

## 5. The first version

Fourteen rules come first.
Twelve are among the 16 rules the standard holds today, and the table below shows them.
"Refuses" means the change cannot merge. "Lists" means the report names it and the merge can go on.

| Rule | Refuses | Lists |
|---|---|---|
| Rule file | A broken marker around the standard's block | A second rule file, one over its cap in bytes, a path that does not exist, a `file:line` reference, a changed standard's block, and a missing setup, gate or single-file command |
| Tests run | A test that fails in a layer the gate runs, a property test that ran fewer than 256 cases, and a missing layer: one of the six with no command, or with no test that ran and passed | Unit tests over 60 seconds, and tests that a command builds with `--release` or another profile |
| Honest tests | A focus marker, a retry setting, a skip with no condition or reason, a skip that main lacks and that names no issue or no end date, and any skip whose end date has passed. An expected failure counts like a skip | Each other skip, a test that checks nothing, a test of main that now passes when it panics, a fixed sleep, a unit test that starts a program |
| Fixes bring tests | nothing | A change to code that changes no test |
| Coverage | Under 95% of the changed lines run by a test | Each changed line no test ran, and the whole project's figure |
| Format | Anything the formatter would change | nothing |
| Lint | A finding that main lacks, function length included | The number of older findings |
| Types | A type error or a failed build, where the language has them | nothing |
| Files | A change that takes a code file over 1,000 lines, or adds a built binary | A code file from 500 lines, and one already over 1,000 |
| Secrets | A secret the scanner finds in the change | An `.env` file that git does not ignore |
| Proven merge | A failed check, a job in scope that was skipped, or a branch that lacks part of main | A host merge rule that is missing or weaker |
| Exceptions | A silenced check that main lacks and that names no issue or no end date, and any whose end date has passed | Skips, expected failures, silenced checks, deleted tests, looser settings and stated claims |

The other two are rules the owner added to done on Dec 21, 2026, and both joined the first version on the owner's answer of Dec 22, 2026.
One is what was asked for: each change names its issue, and each acceptance line in that issue names a test that exists and passed. CHG-6 holds it.
The other is the release: a version and a tag, a changelog entry, release notes, a written way to roll back, and crash reports where the project needs them. REL-1 holds it.
The standard does not hold their controls yet, so what each of the two refuses and what it lists is left to the design.

The first version serves Rust, Shell and the language dod itself is written in.
Swift and private projects are no part of it.
Their pieces start once the roj pilot has begun, as the owner chose on Dec 26, 2026, and PraiseLineup, a private Swift app, is the first project of both.
Before that choice, Swift waited until the first version was done.
dod runs on macOS and Linux, and a Swift project that needs Xcode is judged on macOS alone.
On Windows it runs in WSL, which is Linux to dod.

Work support is no part of the first version either, and it comes after the first release.
It is Python first, then Java with Maven or Gradle, then Go, and projects whose host is Bitbucket.
A work project starts with `dod report`, which refuses nothing.
It adds two files, `mise.toml` and `AGENTS.md`, and no gate, push hook or job on the host.
WRK-1 to WRK-7 hold it.

| Check | Rust | Shell | Swift |
|---|---|---|---|
| Format | rustfmt | shfmt | swift-format, from the toolchain |
| Lint | clippy | shellcheck | SwiftLint |
| Types and build | the compiler | does not apply: Shell has none | the compiler |
| Tests | cargo-nextest | bats | `swift test` and `xcodebuild` |
| Coverage | cargo-llvm-cov | kcov or bashcov, the design picks | llvm-cov and Xcode's coverage |
| Function length | clippy | dod's own count | dod's own count |

| Check | Java | Python | Go |
|---|---|---|---|
| Format | The formatter the project's Spotless setup names, else google-java-format | Black where the project names it, else ruff | gofmt |
| Lint | PMD | ruff | golangci-lint and `go vet` |
| Types and build | the compiler | mypy | the compiler |
| Tests | JUnit, run by Maven or Gradle | pytest | `go test` |
| Coverage | JaCoCo | coverage.py | `go test`'s cover profile |
| Function length | Checkstyle | dod's own count | golangci-lint |

The table names the tools that [research.md](research.md) found for each check, and the design confirms each pick.
No tool was found that measures the length of a Shell function.
The owner answered on Dec 22, 2026 that dod then counts it itself, as it already counts a file's lines, so a missing tool never makes a check read as not applying.
The Swift column joined on Dec 26, 2026. SwiftLint's own rule for function length passes over computed properties, so dod counts Swift functions too ([decision 0009](decisions/0009-swift-tools.md)).
The Java, Python and Go columns joined on Dec 29, 2026 ([decision 0012](decisions/0012-work-languages.md)).

All six test layers are required since Dec 19, 2026, and this table predates that.
`[NEEDS CLARIFICATION: the property tool for each first language, and how the model checker is pinned. The standard cites proptest for Rust and names no tool for Shell]`

On Dec 22, 2026 the owner asked for every kind of test on a pre-production list of 20 kinds, and [standard.md](standard.md) places each of them.
Nine were required already, and acceptance tests are the rule for what was asked for.
Of the other ten, three join the first version and seven come later, as section 8 says.

| Kind | Required where | Before Dec 22, 2026 |
|---|---|---|
| Fuzz tests | A project reads outside input | A command inside the property layer, and none was required |
| Smoke tests | A project ships an app or a package | Covered only when the end-to-end test started the built product |
| Contract tests | A project publishes an interface | Optional, inside the integration layer |

SET-7 holds the three.
`[NEEDS CLARIFICATION: the tool for each of the three kinds in each first language, and what each check refuses]`

dod's own language gets the same checks once the design has picked it.

## 6. Requirements

Each requirement is shown to hold in one or more of five ways:

| Way | What it is |
|---|---|
| Sample | A small sample project with one planted fault, beside the same project without it. The expected report is typed by hand. TST-1 to TST-3 say more. |
| Real run | A recorded run on a pull request of dod or of a project it is piloted on, or the recorded run that the requirement names. |
| Host trial | A pull request on GitHub that GitHub must refuse to merge. |
| Model | The [TLA+ model](prototype/model/README.md) of the gate, the fix loop and the settings. |
| Reading | Someone reads the text against the requirement. |

In the From column, a question with no place named is one of the decisions in [idea.md](idea.md), and "in section 12" names a row of section 12 here.

Each requirement starts as "not built".
The pull request that builds one changes its state here and links the proof.
A state of "built" says what is built for Rust and Shell. The pieces for Swift, private projects and work support add to it.

### The program

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| RUN-1 | Every check reads as pass, fail, does not apply, not run or stated. A check passes, or is set aside as not applying, only on proof dod can verify. Each rule names the condition under which it does not apply, and dod tests that condition itself on the project's tracked files. A rule that names no condition always applies. A line the project writes about itself is never proof, and neither is a missing tool. A project with no code of its own is judged on the rules that still apply, such as secrets. | Sample: one for each result, a rule set aside on its condition, and a project that holds only documents. | Idea, vision, question 8 in section 12 | built: [samples](../crates/dod/tests/e2e_slice.rs), [samples](../crates/dod/tests/e2e_report.rs), [a stated line](../crates/dod/tests/e2e_release.rs) and [the test layers](../crates/dod/tests/e2e_layers.rs) |
| RUN-2 | A gate refuses when a check it holds reads fail or not run. Stated never counts as met. | Sample: a missing tool, a failing check, a stated claim. | Idea | built: [samples](../crates/dod/tests/e2e_slice.rs), [samples](../crates/dod/tests/e2e_report.rs), [a stated claim](../crates/dod/tests/e2e_release.rs) and the test layers in [Rust](../crates/dod/tests/e2e_layers.rs) and [Shell](../crates/dod/tests/e2e_shell_layers.rs), and [after the merge](../crates/dod/tests/e2e_after_merge.rs) |
| RUN-3 | The same commit, tools, system, version of the standard and answers from the host give the same report on any computer. One commit gets one verdict: every system the project names must pass on the host, and a fail on any of them refuses the change. One exception, in dod's own gate alone: a change that touches documents alone needs no result of the owner's Mac. An agent's run before a push covers only the system it runs on. In a private project, Proven merge also reads the clone's push hook and stored proofs, so it can differ between computers. | Sample: two computers with macOS and two with Linux. Each pair's reports differ only in times. Host trial: a change that passes on one named system and fails on another. | Idea, question 12, question 10 in section 12 | partly built: [the exception](../crates/dod/tests/int_mac_check.rs), [two checkouts of one commit on one computer](../crates/dod/tests/e2e_report.rs), [the checksum of what dod read in each answer from the host](../crates/dod/tests/e2e_host.rs) and [of the text of an issue](../crates/dod/tests/e2e_report.rs), [the reports of four computers](trials/first-release.md#four-computers) on one commit, [a sample](../crates/dod/tests/e2e_files.rs) of a filter that rewrites a file on one computer, and samples of a shell's own settings for [the tests](../crates/dod/tests/e2e_shell_layers.rs) and for [their coverage](../crates/dod/tests/e2e_shell_coverage.rs), [a sample](../crates/dod/tests/int_hidden_lines.rs) that has each run of dod's own tests reach the same lines, [samples](../crates/dod/tests/e2e_shell_layers.rs) of the inputs of `dod prop`, [samples](../crates/dod/tests/int_line_endings.rs) of the line endings that a computer's Git writes, and of a change that passes on one system and fails on another, in [samples](../crates/dod/tests/e2e_join.rs) and [on GitHub](https://github.com/rojcarranza/dod-gate-trial/pull/7) |
| RUN-4 | It calls no model and asks no question. It judges with no typed input, and reads keys only after the verdict, on a terminal, to move through the list of issues. | Sample: with the network off and no input, only the checks that read the host read as not run. Sample: the keys on a terminal of its own, where the exit code is that of the verdict. | Idea, and the owner's answer of Dec 26, 2026 on the keys | partly built: [samples](../crates/dod/tests/e2e_slice.rs), [samples](../crates/dod/tests/e2e_host.rs) and [samples](../crates/dod/tests/e2e_asked.rs) with the network off, and [the keys](../crates/dod/tests/e2e_terminal.rs) |
| RUN-5 | It leaves the project's files as they were. | Sample: git reports the same state before and after. | Question 14 | built: [samples](../crates/dod/tests/e2e_slice.rs), and [samples](../crates/dod/tests/e2e_lint.rs) of a link out of the project and of the temporary folder |
| RUN-6 | A tool that is missing or differs from its pin reads as not run, with both versions named. | Sample: a tool one version off. | Question 12 | built: [samples](../crates/dod/tests/e2e_pins.rs), and samples of the [Shell tools](../crates/dod/tests/e2e_shell.rs), [cargo-nextest](../crates/dod/tests/e2e_layers.rs), [bats](../crates/dod/tests/e2e_shell_layers.rs), [cargo-llvm-cov](../crates/dod/tests/e2e_coverage.rs), [bashcov](../crates/dod/tests/e2e_shell_coverage.rs), [TLC](../crates/dod/tests/e2e_after_merge.rs) and [cargo-semver-checks](../crates/dod/tests/e2e_kinds.rs) |
| RUN-7 | The cheapest checks run first: static checks, then small tests, then medium tests. All faults of a stage are listed, and the later stages read as not run. | Sample: a format fault and a lint fault together, with tests that would fail. | [Standard](standard.md), proposal 9 in section 12 | built: samples in [Rust](../crates/dod/tests/e2e_layers.rs) and [Shell](../crates/dod/tests/e2e_shell_layers.rs) |
| RUN-8 | No command or option lets a change past a refusing gate, not for an urgent fix and not on the owner's word. | Sample: every command and option, run on a failing sample, still refuses. Reading: the program's own help text. | Vision | built: [samples](../crates/dod/tests/contract_program.rs) of every command and option on a failing change, and [samples of up to three words after `dod check`](../crates/dod/tests/prop_options.rs) |

### The project's settings

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| SET-1 | Every project answers to the latest version of the standard, and none stays behind on an old one. The report names the version its verdict holds for. | Sample: a report names its version, and a newer version of the standard changes the verdict on an unchanged project. `[NEEDS CLARIFICATION: how every computer and the host agree on which version is the latest. The model shows that the fix loop never ends with a version per computer, and it was not run again for this answer]` | Vision. Before Dec 21, 2026: each project named its version | built: [samples](../crates/dod/tests/e2e_host.rs) and [R12](../proofs/tla/R12.cfg) |
| SET-2 | Each project pins the exact version of every tool, in the tool manager's files or the language's own lock file. dod reads them and never runs the tool manager. | Sample: each kind of pin file. | Question 12 | partly built: [samples](../crates/dod/tests/e2e_pins.rs) of the Rust toolchain's pins, [samples](../crates/dod/tests/e2e_shell.rs) of the Shell tools' pins and the tool manager's stand-ins, [samples](../crates/dod/tests/e2e_files.rs) of betterleaks' pins, [samples](../crates/dod/tests/e2e_layers.rs) of cargo-nextest's pin and of proptest's in a `Cargo.lock`, [samples](../crates/dod/tests/e2e_shell_layers.rs) of bats' pin, [samples](../crates/dod/tests/e2e_coverage.rs) of cargo-llvm-cov's pin, [samples](../crates/dod/tests/e2e_shell_coverage.rs) of bashcov's pin, [samples](../crates/dod/tests/e2e_after_merge.rs) of those of TLC and Java, [samples](../crates/dod/tests/e2e_kinds.rs) of cargo-semver-checks' pin and of bolero's in a `Cargo.lock`, and [samples](../crates/dod/tests/java_settings/mod.rs) of the pins for Java, Maven's and Gradle's wrappers among them |
| SET-3 | Where main and the change set a check differently, the stricter setting counts. One exception: a file that the change only lays out anew, with the pinned formatter, answers to the change's own formatter settings. | Sample: a change that lowers a limit and needs it, and one that raises a limit and fails it. Both are refused. A change that only moves the code to another layout passes, and one with a line of its own in such a file is refused. Model: both promises hold. | Model, and Dec 30, 2026 in section 12 | partly built, without the exception: [samples](../crates/dod/tests/e2e_lint.rs) of clippy, `[lints]`, cargo's flags and rustfmt, [samples](../crates/dod/tests/e2e_shell.rs) of shellcheck and shfmt, [samples](../crates/dod/tests/int_settings_names.rs) of their files under another spelling, [samples](../crates/dod/tests/e2e_files.rs) of betterleaks, [samples](../crates/dod/tests/e2e_exceptions.rs) of an exception's mark, samples of a layer's command in [Rust](../crates/dod/tests/e2e_layers.rs) and [Shell](../crates/dod/tests/e2e_shell_layers.rs), [samples](../crates/dod/tests/e2e_after_merge.rs) of a layer that main runs in the gate, and [samples](../crates/dod/tests/e2e_kinds.rs) of a library that main publishes and of cargo-semver-checks |
| SET-4 | Every setting looser than the standard is listed in every report, until it is back. The coverage floor is no such setting: 95% is fixed, and no setting lowers it. | Sample: a lint rule turned off on main, which every report lists. A change at 94% is refused whatever the project's settings say. Model: a clean report is true only this way. | Model, question 12 in section 12 | built: [samples](../crates/dod/tests/e2e_lint.rs) of clippy, `[lints]`, cargo's flags and rustfmt, [samples](../crates/dod/tests/e2e_shell.rs) of shellcheck and shfmt, [samples](../crates/dod/tests/int_settings_names.rs) of their files under another spelling, [samples](../crates/dod/tests/e2e_files.rs) of betterleaks, [samples](../crates/dod/tests/e2e_layers.rs) of cargo-nextest, [samples](../crates/dod/tests/int_runner_settings.rs) of its settings behind a link and of a build for release, samples of a change at 94% in [Rust](../crates/dod/tests/e2e_coverage.rs) and [Shell](../crates/dod/tests/e2e_shell_coverage.rs), and [samples](../crates/dod/tests/e2e_exceptions.rs) of the count that Exceptions gives |
| SET-5 | The standard's block in the rule file matches word for word. A changed block is listed, with the right text beside it. A marker shows where the block starts and another where it ends. When one of the two is missing, doubled or out of order, dod cannot tell the standard's text from the project's, so the run stops: every check reads as not run, and the gate refuses. | Sample: one word changed, one line cut to save words, and each kind of broken marker. Model: the fix loop ends only this way. Those runs name a version of the standard in each project, which SET-1 replaced, and they were not run again. `[NEEDS CLARIFICATION: the form of the markers, and what a rule file with neither marker reads as, such as on a project's first run]` | Model, blood 2 in section 13 | built: [samples](../crates/dod/tests/e2e_block.rs) and [R8](../proofs/Rules/R8.lean) |
| SET-6 | Each project names all six test layers in the rule file, with at least one command each, and each command has at least one test that ran and passed. A missing layer is a fail. So is a layer with a command that runs no test, and a property test that ran no case. The gate runs four: the static checks and the unit, integration and property layers. The project's owner decides where and when the end-to-end tests and the model run. | Sample: a layer with no command, a layer whose command runs no test, and a property test that ran no case. All three are refused. `[NEEDS CLARIFICATION: how a project declares where its end-to-end and model layers run, and what the gate prints for a layer that runs after the merge]` | Question 11, vision, blood 3 in section 13 | built: samples of the unit, integration and property layers in [Rust](../crates/dod/tests/e2e_layers.rs) and [Shell](../crates/dod/tests/e2e_shell_layers.rs), and of a row with no command, a [sample](../crates/dod/tests/int_runner_settings.rs) of property tests that tried fewer than 256 inputs, [samples](../crates/dod/tests/int_workspaces.rs) of a layer with several commands, and [samples](../crates/dod/tests/e2e_after_merge.rs) of the end-to-end and model layers, in the gate and after the merge |
| SET-7 | A project that reads outside input has a fuzz test. One that ships an app or a package has a smoke test, which starts what ships. One that publishes an interface has a contract test. Each kind is set aside only where dod proves on the tracked files that the project has no such input, product or interface. | Sample: for each kind, a project that needs the test and lacks it, and one where the kind does not apply. `[NEEDS CLARIFICATION: the tool for each kind in each first language, what each check refuses, and how dod proves each condition]` | The owner's ask of Dec 22, 2026, in section 12 | built: [samples](../crates/dod/tests/e2e_kinds.rs) of each kind that a project needs and lacks, of the condition that sets it aside, and of what each refuses |

### The change

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| CHG-1 | The gate judges the change. An older gap is listed and never refuses, with two exceptions: tests, types and format judge the whole project, and a skip or a silenced check refuses once its end date has passed, as CHG-7 says. A lint finding is new when main lacks it, on whichever line it stands. One that main has too is an older gap, even when its line moved. | Sample: an old lint finding and an old long file beside a clean change, an old finding on a line that the change moved, and a new finding on a line that the change did not touch. `[NEEDS CLARIFICATION: how a finding is matched with main's when its line or its file moved]` | Question 14, proposal 2 in section 12, blood 6 in section 13 | built: [samples](../crates/dod/tests/e2e_lint.rs) of Rust lint, types and format, [samples](../crates/dod/tests/e2e_shell.rs) of Shell lint and format, [samples](../crates/dod/tests/e2e_files.rs) of long files, built files and secrets, [samples](../crates/dod/tests/int_unread_faults.rs) of a long file behind a link, [samples](../crates/dod/tests/e2e_layers.rs) of the tests, and [samples](../crates/dod/tests/e2e_exceptions.rs) of skips and silenced checks |
| CHG-2 | Under 95% of the changed lines run by a test refuses the change. The tests that count are those of the layers the gate runs: unit, integration and property. Coverage is judged after all three. An end-to-end, fuzz, smoke or contract test that the gate ran counts for its own changed lines and for no other. A file that the change only lays out anew has no changed line. The report prints 100% as the target and names each line no test ran. Where a project names more than one system, the lines are judged once, on the coverage of every system's run together. | Sample: a change just under, one at 95% and one at 100%, in each language, a change with lines that only one system builds, and a change that adds an end-to-end, fuzz, smoke or contract test. Real run. | Question 2, question 10 in section 12 | partly built: samples in [Rust](../crates/dod/tests/e2e_coverage.rs) and [Shell](../crates/dod/tests/e2e_shell_coverage.rs), of [several systems together](../crates/dod/tests/e2e_join.rs), of [lines in hidden places](../crates/dod/tests/int_hidden_lines.rs) and of [files with Windows line endings](../crates/dod/tests/int_line_endings.rs), [R4](../proofs/Rules/R4.lean), and [dod's own gate](https://github.com/rojcarranza/dod/pull/63) as the real run |
| CHG-3 | A change can never say that one of its own lines needs no test. dod reads no such mark. A changed line of code still counts as untested when it carries the coverage tool's own exclusion mark, when it is in the ordinary build but left out of the coverage build, as Rust code under `#[cfg(not(coverage))]` is, and when no build that dod runs holds it: code for a system dod does not run on, such as Windows, or code behind a build option that is off. Up to 5% of the changed lines may stay untested, and that is the only allowance. | Sample: an untested line that carries the coverage tool's own exclusion mark, in each language whose tool has one, a Rust line under `#[cfg(not(coverage))]`, a Rust line under `#[cfg(windows)]`, and a line behind a build option that is off. Each line is named and counts as untested. | Question 20, question 11 in section 12 | built: samples in [Rust](../crates/dod/tests/e2e_coverage.rs) and [Shell](../crates/dod/tests/e2e_shell_coverage.rs), of [several systems together](../crates/dod/tests/e2e_join.rs) and of [lines in hidden places](../crates/dod/tests/int_hidden_lines.rs), and [R3](../proofs/Rules/R3.lean) |
| CHG-4 | A focus marker, a skip with no condition or reason, and a retry setting refuse the change. An expected failure counts like a skip. | Sample: one of each, in each language whose test runner has it. | Question 8, controls T2 and T3 | built: [samples](../crates/dod/tests/e2e_exceptions.rs) and [samples](../crates/dod/tests/int_hidden_marks.rs) for cargo-nextest and bats. Neither has a mark for an expected failure |
| CHG-5 | A change to code with no change to a test is listed. So is each deleted test and each silenced check. | Sample: one of each. | Controls T12 and L4, proposal 3 in section 12 | built: [samples](../crates/dod/tests/e2e_exceptions.rs), [samples](../crates/dod/tests/int_hidden_marks.rs), [samples](../crates/dod/tests/int_shell_language.rs) |
| CHG-6 | Each change names its issue, and each acceptance line in that issue names a test. dod checks that each named test exists and passed. | Sample: a change that names no issue, an acceptance line that names no test, and a named test that failed. `[NEEDS CLARIFICATION: how dod reads an issue on each host, what the check reads with the network off, where RUN-4's sample expects only the host's merge rule to read as not run, and what the rule refuses and what it lists]` | Vision, question 5 in section 12 | built: [samples](../crates/dod/tests/e2e_asked.rs) and [R14](../proofs/Rules/R14.lean) |
| CHG-7 | Each skip, expected failure and silenced check names an issue and an end date, and the report lists each with both. One that main lacks refuses the change when either is missing. Any of them refuses once its end date has passed. An older one that names neither is listed, as CHG-1 says. The end date is compared with the commit date, in UTC, of the merge base, which is the newest commit of main that the branch holds. It is never compared with today, so one commit keeps one verdict, as RUN-3 asks. | Sample: one with no issue, one with no end date, one whose end date is the merge base's own date, one whose end date is the day before it, and an older one with neither. The same commit judged on two days gives the same report. `[NEEDS CLARIFICATION: how each language writes an issue and an end date beside a skip and beside a silenced check, how far ahead an end date may lie, and what the report says when a change moves one later]` | Blood 11 in section 13 | built: [samples](../crates/dod/tests/e2e_exceptions.rs), [samples](../crates/dod/tests/int_hidden_marks.rs), [samples](../crates/dod/tests/int_shell_language.rs), [R7](../proofs/Rules/R7.lean) and [R15](../proofs/Rules/R15.lean) |

### The merge

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| MRG-1 | One command is the gate. The agent runs it before a push, and on a public project the host runs the same one on the pull request, on each system the project names. A private project has no run on the host, and MRG-4 to MRG-6 hold it. The host requires one check, which covers the gate's job on each of those systems. A skipped job in that scope fails the check, because [GitHub reports a skipped job as a success](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-jobs-with-conditions). | Host trial: a pull request whose gate was skipped on one named system. Real run: the agent's report and the host's report for the same system show the same results. Coverage is the one exception where a project names more than one system, because the host judges it on every system's run together, as CHG-2 says. | Control W1, question 10 in section 12, blood 9 in section 13 | built: [samples](../crates/dod/tests/e2e_join.rs), [the workflow](../standard/gate.yml), and trials on GitHub of a system [with no job](https://github.com/rojcarranza/dod-gate-trial/pull/8), of [a job that skipped the gate](https://github.com/rojcarranza/dod-gate-trial/pull/9) and of [a cancelled run](https://github.com/rojcarranza/dod-gate-trial/pull/10). dod's own pull requests run it from [the first](https://github.com/rojcarranza/dod/pull/63) on, where the report of a run on Linux and GitHub's for the same commit gave the same results |
| MRG-2 | On a public project the host refuses to merge a change that failed, or a branch that lacks part of main. | Host trial: a failing change, a branch behind main, and two changes that pass alone and fail together. Model: main always passes. | Model, question 14, proposal 1 in section 12 | built: trials on GitHub of [a failing change](https://github.com/rojcarranza/dod-gate-trial/pull/6), of [a branch behind the one it goes to](https://github.com/rojcarranza/dod-gate-trial/pull/11) and of [two changes that fail only together](https://github.com/rojcarranza/dod-gate-trial/pull/12), and [the model](prototype/model/README.md). GitHub refused a planted fault [on dod itself](https://github.com/rojcarranza/dod/pull/64) and [on roj](trials/first-pilot.md#the-planted-fault) |
| MRG-3 | The report reads the host's merge rule and lists what is missing from it. On a public GitHub project it reads a ruleset with no sign-in. Classic branch protection, GitHub's older kind of merge rule, needs a sign-in. | Sample: recorded answers with a ruleset, with classic branch protection and with no rule. Real run. `[NEEDS CLARIFICATION: what the report shows for classic branch protection when it has no sign-in]` | Control X5, section 9 | built: [samples](../crates/dod/tests/e2e_host.rs), and a real run on dod in piece 13's pull request |
| MRG-4 | In a private project, a passed check of a commit with no uncommitted changes stores its proof on the computer: the commit, its tree, the main commit it was judged against, dod's version, each result and the logs' checksums. The proof is written whole or not at all, and no tracked file changes. A layer that runs after the merge stores a proof of its own, which dod reads there instead of a job on the host. A system the project names that did not run reads as not run, so no passing proof is stored, and such a project names one system for now. | Sample: a passed check, a failed one, one with an uncommitted change, one in a linked working copy, and a layer after the merge with and without its proof. | Question 16, and the plan the owner approved on Dec 26, 2026 | not built |
| MRG-5 | In a private project, `dod guard`, run by git's pre-push hook, refuses a push of a branch whose newest commit has no stored proof of a passed check of that very commit. A proof that is missing, partial, unreadable, of another commit, or holds a result that failed or did not run refuses. A push that deletes a branch, or sends a release tag, passes to the project's own hook rules, which keep working. The guard does not ask whether main moved. A rule for the agent guard refuses an agent's `git push --no-verify`, though not every way round the hook. | Sample: a push with no proof, of the proven commit, of the commit after it, with a partial proof, a delete, a release tag, and a project with a hook of its own. Proof: [R16 and R17](ARCHITECTURE.md#101-rules-to-prove). | Question 16, and the plan the owner approved on Dec 26, 2026 | not built |
| MRG-6 | A private project's report lists the five ways round its proof: a merge on the website, a push from another computer, a push with the hook turned off, two changes that only fail together, and a proof written by hand. It also names each commit on main whose tree no stored proof on this computer holds, which shows the first four when they put an unchecked tree on main. A proof written by hand does not show. Proven merge passes there only with the guard set up. dod reads the project's issue and main with a token from the computer, reads not run without one, and posts nothing. | Sample: main with a squashed merge of a proven tree, and with a commit no proof holds, a project with and without the guard, and recorded answers with and without a token. Reading: the page of RPT-9. | Question 16, and the plan the owner approved on Dec 26, 2026 | not built |

### The release

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| REL-1 | A release has a version and a tag, a changelog entry, release notes, a written way to roll back, and crash reports where the project needs them. A program can check five things: the tag names the version that the project's own files give, no earlier tag names it, a program that ships prints that version, the changelog and the release notes have an entry for it, and the way to roll back is written down. | Sample: a release that lacks each part in turn, a tag that differs from the version in the files, and a version that was released before. `[NEEDS CLARIFICATION: when dod checks a release, since the gate runs on a change and not at a release, what the rule refuses and what it lists, and what a program can prove of crash reports, and of a way to roll back beyond that it is written down. A part no program can check stays a rule for agents, outside the verdict, as the owner answered on Dec 21, 2026]` | Vision, question 5 in section 12, blood 14 in section 13 | built: [the rule and `dod release`](../crates/dod/tests/e2e_release.rs), and [samples](../crates/dod/tests/int_unread_faults.rs) of a version that only the changelog's title names. The [design](design/checks.md#release) answers the open question. dod's own [release workflow](releasing.md) runs it on each tag, and [the first release](trials/first-release.md) came out of it |

### The report and the hand-over

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| RPT-1 | The report shows each of the 14 rules with its results, and for each check the tool, its version, what it read and how long it took. It names the four rules it does not check yet, and it shows the rules for agents in a section of their own, as SKL-2 says. It lists each thing to fix once, with a number, its place and the tool's words, grouped by rule. On a terminal the list comes first, and `dod show` opens the rest. Anywhere else the whole report prints. | Sample: the full report, the list and each form of `dod show`, typed by hand. | Idea, and the owner's answers of Dec 26, 2026 on the output | partly built: [the list and `dod show`](../crates/dod/tests/e2e_show.rs), [the terminal](../crates/dod/tests/e2e_terminal.rs), [the rule file, format, lint, types, files and secrets, proven merge, the release, what was asked for, the unchecked rules and the rules for agents](../crates/dod/tests/e2e_report.rs), [the test layers](../crates/dod/tests/e2e_layers.rs), [fuzz, smoke and contract tests](../crates/dod/tests/e2e_kinds.rs), and [the report over several systems](../crates/dod/tests/e2e_join.rs) |
| RPT-2 | The hand-over lists the fixes in order, each with a command that shows it is done, and ends with what the agent must never do. | Real run: an agent that gets only the hand-over closes every gap of a sample project, and the next report is clean. | Idea | built: [samples](../crates/dod/tests/e2e_handover.rs) and [a recorded run](trials/hand-over.md) |
| RPT-3 | The never list forbids lowering a setting, deleting or emptying a test, editing the standard's block, and skipping the gate. | Sample: the full hand-over, typed by hand. | Question 8, model | built: [the sample](../crates/dod/tests/e2e_handover.rs) |
| RPT-4 | A result that rests only on an agent's line prints as stated, with the line. | Sample: a result that only a line in the rule file supports. `[NEEDS CLARIFICATION: which result of the first version that is. The first draft's sample was the line that says where secrets live, and control S3 is a rule for agents since Dec 22, 2026]` | Idea | built: [a line about crash reports](../crates/dod/tests/e2e_release.rs) |
| RPT-5 | The report lives in the pull request and gives a score: the number of rules met, out of the rules that were checked. A rule that does not apply is left out of both numbers, and the report names it beside the score: a project that meets 13 rules, where the fourteenth does not apply, reads 13 of 13. The project keeps nothing of the report but a badge its owner may add. The badge shows the verdict only, as passing or failing, and reads it from the gate's status on the host. The comment there is written for a person who has not used dod: it says whether the change passed, what to fix, what to do next and why a system gave no result, also in the mail that the host sends of it, and links to the whole report on the page of the run. No name in a change mentions a person there or leads anywhere. | Real run: the report and its score are readable from the pull request, and the badge follows the gate's status. Sample: a project where one rule does not apply. `[NEEDS CLARIFICATION: whether an item that is only listed leaves its rule unmet. The badge reads the gate's status, and that status is the verdict only if a listed item does not]` | Question 18, vision, question 7 in section 12 | built: [the score](../crates/dod/tests/e2e_report.rs), [the comment](../crates/dod/src/comment/tests.rs) on four real runs and [over several systems](../crates/dod/tests/e2e_join.rs), and [the summary and the comment](../standard/gate.yml) that [the workflow writes](../crates/dod/tests/int_comment_step.rs), as on [a trial](https://github.com/rojcarranza/dod-gate-trial/pull/4) whose project shows the badge |
| RPT-6 | The report names each language in the project that dod cannot judge yet, and what that leaves unchecked. Such a project can still read as done: the verdict then says done for the languages checked, and names each unjudged language and its share of the code. | Sample: a Rust project with a Ruby file reads as done for Rust and names Ruby. | Question 3, question 6 in section 12 | built: [samples](../crates/dod/tests/e2e_report.rs) |
| RPT-7 | The report gives the verdict: the project is done, or exactly what is left. A project is done when it meets every rule that applies to it and that a program can check. One that joined with older gaps is done once every change since then passed the gate, and the report lists the older gaps. While the first version checks 14 rules, the verdict says done when the project meets each of them that applies, and the verdict's own line names no unchecked rule. | Sample: a project with no gap, one with a gap, and one with older gaps only. `[NEEDS CLARIFICATION: how the report tells an older gap from a new one for a tool that keeps no list]` | Vision, question 6 in section 12 | built: [samples](../crates/dod/tests/e2e_report.rs), and [samples](../crates/dod/tests/e2e_lint.rs) with older findings |
| RPT-8 | Each refusal states its fix in three parts: what dod saw, the cause, and what to write. The words come from the rule's own text and the tool's output, because dod calls no model. | Sample: one refusal for each rule that refuses, typed by hand, with all three parts. | Rattle 4 in section 13 | partly built: [the format rule](../crates/dod/tests/e2e_report.rs), [the rule file](../crates/dod/tests/e2e_block.rs), [lint and types](../crates/dod/tests/e2e_lint.rs), [Shell format and lint](../crates/dod/tests/e2e_shell.rs), [files and secrets](../crates/dod/tests/e2e_files.rs), [proven merge](../crates/dod/tests/e2e_host.rs), [the release](../crates/dod/tests/e2e_release.rs), [coverage](../crates/dod/tests/e2e_shell_coverage.rs), [what was asked for](../crates/dod/tests/e2e_asked.rs), [fuzz, smoke and contract tests](../crates/dod/tests/e2e_kinds.rs), [the results of several systems](../crates/dod/tests/e2e_join.rs) and the test layers in [Rust](../crates/dod/tests/e2e_layers.rs) and [Shell](../crates/dod/tests/e2e_shell_layers.rs) |
| RPT-9 | One page says what a pass leaves out, and every report links to it. It names the tools and the host that dod trusts, the rules it does not check, the rules for agents, what a covered line does not prove, and each wrong pass that dod does not refuse yet. | Reading. Sample: the full report holds the link. | Rattle 1 in section 13 | partly built: [the page](pass-leaves-out.md), linked from every report |

### The skill

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| SKL-1 | One skill, `/dod`, takes an agent from the first report to one pull request the owner can approve. It is a numbered loop with the exact command at each step. It gives a reading budget: what to read once, and what only to search. It says honestly how many rounds to expect. Its rules, its commands and its never list are the same as dod's own. | Real run: one session each in Claude Code, Copilot and Codex closes a planted gap, and the rounds the skill tells an agent to expect come from these runs. Sample: a test of dod's own fails when a rule, a command or an item of the never list is in the skill and not in dod, or in dod and not in the skill. | Idea, Rattle 5 and blood 8 in section 13 | built: [the test](../crates/dod/tests/int_skill.rs) and [recorded sessions](trials/skill.md) |
| SKL-2 | It carries the rules no program can check, as rules the agent must follow and never as advice. The first four: a failing test before the code, evidence before a claim, the cause before the fix, and a lesson becomes a lint step or a test before a written rule. A fifth joined on Dec 22, 2026: secrets live in a named store, never in the project. They are no part of the verdict, and done does not wait on them. The report and the hand-over each show them in a section of their own, marked as not checked. | Reading. Sample: the full report and the full hand-over each hold that section. | Controls A1 to A4 and S3, vision, questions 8 and 9 in section 12 | built: the section in [the report](../crates/dod/tests/e2e_report.rs) and in [the hand-over](../crates/dod/tests/e2e_handover.rs), and [the skill's rules](../skill/dod/SKILL.md#rules-you-follow) |
| SKL-3 | It runs mutation testing on the changed code when asked. In the first version it never refuses a change. A pass or fail of its own comes later, as section 8 says. | Real run: one Rust change. | Question 7, the owner's ask of Dec 22, 2026 | built: [the steps](../skill/dod/SKILL.md#test-the-tests-by-mutation) and [a recorded run](trials/skill.md#mutation-testing) |
| SKL-4 | For a test that fails at random, the skill says to replay the seed that failed and find the cause, and never to add a retry or a sleep. It is the rule that the cause comes before the fix, and CHG-4 already refuses a retry setting. | Reading. | Blood 4 in section 13 | built: [the steps](../skill/dod/SKILL.md#a-test-that-fails-at-random) |

### The core

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| OPN-1 | The standard, the program and the skill name no tool, person or address that only the owner has. A personal, a private and a work project answer to the same core. | Reading: someone reads dod's core for names that only the owner has. Real run: a project by someone else is checked with no change to dod. | Question 1, vision | built, for a public project: [the reading, and the released dod in one by another person](trials/someone-elses-project.md) |
| OPN-2 | dod passes its own standard before it judges another project: its gate passes the 14 rules it checks, and a person reads dod against the other four. From dod's first release on, the last release and the new build both judge each change to dod, so no build is the only judge of itself. | Real run: dod's main, and a change to dod with both verdicts in its pull request. Reading: a dated reading of dod against the rules for documents, dependencies, workflow files and the agent guard. `[NEEDS CLARIFICATION: what happens to a change that only the last release refuses, such as one that mends a wrong refusal, since no command lets a change past a refusing gate]` | Question 14, vision, question 6 in section 12, blood 7 in section 13 | built: [dod's own gate](https://github.com/rojcarranza/dod/pull/63), [the reading](trials/own-standard.md) of the other four rules, [two judges](../crates/dod/tests/int_two_judges.rs) in dod's gate, and [both verdicts on one change](trials/first-release.md#two-verdicts-on-one-change) |
| OPN-3 | Each rule says in plain words what it checks and how to show it is met, for both of its readers: a person and a coding agent. | Reading: each rule's text in the standard, the report and the hand-over. | Vision | built: [the standard](../standard/rules.md), [the report](../crates/dod/tests/e2e_report.rs) and [the hand-over](../crates/dod/tests/e2e_handover.rs) |

### How dod itself is tested

These rows bind dod's own repository.
None of them is a rule that a project answers to, so the first version still has 14 rules.

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| TST-1 | dod is tested on both sides of each limit, in throwaway Git repositories with a main, a branch and commits of their own. | Sample: for each limit in section 5, one project just inside it and one just past it. | Blood 1 in section 13 | partly built: [samples](../crates/dod/tests/e2e_slice.rs), [samples](../crates/dod/tests/e2e_host.rs) of a branch behind main and of dod's version, and samples of a function's 100 lines for Rust, by [clippy's count](../crates/dod/tests/e2e_lint.rs) and by [dod's own](../crates/dod/tests/int_function_length.rs), and for [Shell](../crates/dod/tests/e2e_shell.rs), of [the rule file's 8,192 bytes](../crates/dod/tests/e2e_block.rs), of [a file's 500 and 1,000 lines](../crates/dod/tests/e2e_files.rs), of 95% of the changed lines in [Rust](../crates/dod/tests/e2e_coverage.rs) and [Shell](../crates/dod/tests/e2e_shell_coverage.rs), of the unit layer's 60 seconds in [Rust](../crates/dod/tests/e2e_layers.rs) and [Shell](../crates/dod/tests/e2e_shell_layers.rs), of [an exception's end date and its 180 days](../crates/dod/tests/e2e_exceptions.rs), of [95% over two systems](../crates/dod/tests/e2e_join.rs), and of [how far a version has to rise](../crates/dod/tests/e2e_kinds.rs) when a library breaks its contract |
| TST-2 | Each sample names the rule and the result it expects. It fails when dod gives another result, or the same result for another reason. | Sample: one whose fault breaks another rule than the one it names. It must fail. | Blood 5 in section 13 | partly built: [samples](../crates/dod/tests/e2e_slice.rs), [samples](../crates/dod/tests/e2e_block.rs), [samples](../crates/dod/tests/e2e_shell.rs), [samples](../crates/dod/tests/e2e_release.rs), [samples](../crates/dod/tests/e2e_layers.rs), [samples](../crates/dod/tests/e2e_shell_layers.rs), [samples](../crates/dod/tests/e2e_coverage.rs), [samples](../crates/dod/tests/e2e_shell_coverage.rs), [samples](../crates/dod/tests/e2e_after_merge.rs), [samples](../crates/dod/tests/e2e_exceptions.rs), [samples](../crates/dod/tests/e2e_asked.rs), [samples](../crates/dod/tests/e2e_kinds.rs) and [samples](../crates/dod/tests/e2e_join.rs) |
| TST-3 | The easiest cheat for each rule is kept as a sample. One that dod does not refuse yet is named on the page of RPT-9. | Sample: one for each of the 14 rules. | Rattle 3 in section 13 | partly built: [samples](../crates/dod/tests/e2e_slice.rs), [samples](../crates/dod/tests/e2e_block.rs), [samples](../crates/dod/tests/e2e_lint.rs), [samples](../crates/dod/tests/e2e_shell.rs), [samples](../crates/dod/tests/e2e_files.rs), [samples](../crates/dod/tests/e2e_host.rs), [samples](../crates/dod/tests/e2e_release.rs), [samples](../crates/dod/tests/e2e_layers.rs), [samples](../crates/dod/tests/e2e_shell_layers.rs), [samples](../crates/dod/tests/e2e_coverage.rs), [samples](../crates/dod/tests/e2e_shell_coverage.rs), [samples](../crates/dod/tests/e2e_after_merge.rs), [samples](../crates/dod/tests/e2e_exceptions.rs), [samples](../crates/dod/tests/e2e_asked.rs), [samples](../crates/dod/tests/e2e_kinds.rs), [samples](../crates/dod/tests/e2e_join.rs) and [samples](../crates/dod/tests/int_function_length.rs). [One for each of the 14 rules](trials/attack.md#the-easiest-cheat-for-each-rule) |
| TST-4 | A record holds every wrong pass, one row each: the rule, what passed, how it was found, and the sample that now refuses it. | Sample: the one each row names. dod refuses it. Reading: no row lacks its sample, or the page of RPT-9 names it. | Rattle 2 in section 13 | partly built: [the record](wrong-passes.md), which each round of TST-5 adds to |
| TST-5 | Before each release, agents try to get a faulty change past the gate. They run on a different model from the one that wrote the code. A wrong pass counts once a sample shows it, and it then joins the record of TST-4. The agents are no part of the program, which calls no model. | Real run: one round, with the model that wrote, the model that attacked, what was tried and what passed. | Rattle 6 in section 13 | partly built: [the round before the first release](trials/attack.md), and [the round before 0.1.1](trials/python-and-bitbucket.md) |
| TST-6 | For each release, faults are planted in dod's own code, and a record says how many were planted and how many dod's tests caught. The number refuses nothing. | Real run: the record of the first release. | Rattle 7 in section 13 | partly built: [the count for the first release](trials/attack.md#planted-faults), and [the sample before 0.1.1](trials/python-and-bitbucket.md#planted-faults) |
| TST-7 | Each rule in section 10.1 of the [design](ARCHITECTURE.md) has a proof that passes on every pull request: TLA+ for a state machine and Lean 4 for core logic, each tied to the shipped program. A piece that names a rule is not done without it. | Real run: the proof check on dod's main. Sample: a finished piece whose proof is missing is refused. | The owner's ask of Dec 25, 2026: no claim of success without a formal proof | partly built: [R1 to R9 and R13 to R15](../proofs/Rules/), and [R10 to R12](../proofs/tla/) |

### Work projects

A work project here is one on Bitbucket, or in Java, Python or Go. It answers to the same 14 rules.

| ID | Requirement | Shown by | From | State |
|---|---|---|---|---|
| WRK-1 | dod judges Java, with Maven or Gradle, Python and Go by the same rules as Rust and Shell. Each language is named as unjudged until it is built. | Sample: for each language and rule, a project with a planted fault beside one without it, with the real tools. | The owner's choice of Dec 29, 2026 | partly built: Java, with its [format, lint, types and function length](../crates/dod/tests/int_java.rs), and Python, with its [format, lint, types and function length](../crates/dod/tests/int_python.rs), [tests](../crates/dod/tests/int_python_layers.rs), [skips and silenced checks](../crates/dod/tests/e2e_python_exceptions.rs), [coverage](../crates/dod/tests/int_python_coverage.rs) and [version](../crates/dod/tests/int_python_kinds.rs) |
| WRK-2 | The team's own formatter counts where the project pins it: the one its Spotless setup names for Java, and Black for Python where the project's own files name it. Without one, google-java-format and `ruff format` judge the layout, and gofmt judges Go. Where the build sets up a formatter plugin other than Spotless, or a Python project names another formatter, such as yapf or autopep8, Format reads as not run. | Sample: a project with each pinned formatter, whose layout the default would change, and one with none. | The owner's choice of Dec 29, 2026 | partly built: [Java](../crates/dod/tests/java_settings/mod.rs) and [Python](../crates/dod/tests/int_python.rs) |
| WRK-3 | Each tool's version comes from a tracked file that names it exactly: the tool manager's files, and the files of Maven, Gradle, Python and Go that [checks](design/checks.md#pins) lists. A file that states a range or a minimum pins nothing. | Sample: each kind of pin file, and a range in one. | SET-2 | partly built: [Java](../crates/dod/tests/java_settings/mod.rs) and [Python](../crates/dod/tests/int_python.rs) |
| WRK-4 | For a project whose `origin` is not on github.com, dod reads main's name and newest commit with `git ls-remote`, with no token and no prompt. With no answer, Proven merge reads as not run and the other checks take main from this computer. It lists the merge rule as not known. | Sample: recorded answers, with and without one. Real run: a public project on Bitbucket. | The owner's choice of Dec 29, 2026 | built: [samples](../crates/dod/tests/e2e_bitbucket.rs), [samples](../crates/dod/tests/int_bitbucket.rs) of each answer of a host, and a [real read](trials/bitbucket.md) of a public project |
| WRK-5 | With no push guard, Proven merge there refuses a branch that lacks main's newest commit, and else reads as not run. What was asked for reads as not run and says why. Neither ever reads as a pass, so the project cannot read as done. A rule that reads as not run there is no gap that the hand-over asks an agent to close. The refusal of a branch behind main states its fix, which is to take in main. A `dod:` mark there may name an issue key, such as `ABC-123`, and dod does not ask whether the issue exists. | Sample: a branch behind main, one that holds it, and the hand-over of each. An exception that names an issue key and one that names none. | RUN-1, and the owner's choice of Dec 29, 2026 | built: [samples](../crates/dod/tests/e2e_bitbucket.rs), [samples](../crates/dod/tests/int_bitbucket.rs) of a mark that names an issue key and of the comment, and [a test of the skill](../crates/dod/tests/int_skill.rs) |
| WRK-6 | On Windows, dod runs in WSL, on a checkout in WSL or on the Windows drive. A file that differs from Git's own copy in its line endings alone is no edited file. | Sample: both sides of line endings. Real run: a Windows test computer. | The owner's choice of Dec 29, 2026 | partly built: [samples](../crates/dod/tests/int_line_endings.rs) of line endings |
| WRK-7 | A work project starts with `dod report`, which refuses nothing, and two files, `mise.toml` and `AGENTS.md`. The two files are enough to start the report, with no change to its build files, its merge rule or its hooks. Where only the project's own files can name a version, as for pytest and coverage.py, or a Maven plugin that an outside parent sets, the checks that need it read as not run until they do. | Real run: a public project, from a terminal and from a coding agent. | The owner's choice of Dec 29, 2026 | not built |

## 7. When the first version is done

1. Every requirement in section 6 has its proof linked. MRG-4 to MRG-6, WRK-1 to WRK-7, and what the other rows ask for Swift, Java, Python and Go, are no part of the first version.
2. dod's main passes all 14 rules, and a person has read dod against the standard's other four rules and found each one met.
3. dod is then piloted on a real project and judged on whether it helps that project get ready to ship. roj is the first pilot, as the owner chose on Dec 22, 2026, and PraiseLineup follows with Swift once the pieces for Swift and private projects are released, which no longer waits for the first version. A rule does not leave the standard because a pilot found no fault with it.
4. dod's repository and the pilot have the host's merge rule, and the host refused a planted fault in each. Both are public projects on GitHub, where the rule can be set. A private pilot waits for the stored proof and the push guard, which are no part of the first version.
5. 30 real changes in a row got a right verdict.
6. The pilot has no gap at all: every change since it joined passed the gate, and its older gaps are closed too.
7. The project's owner says so.

Conditions 5 and 6 are the owner's answer to question 21, given on Dec 22, 2026. These meanings came with it:

- A real change is a pull request on dod or on a pilot that changes code and goes through the gate before it merges. dod's own pull requests for Swift and private projects count too.
- A reviewer checks each verdict against the change. A wrong verdict is a pass that should have refused, or a refusal that should have passed.
- After a wrong verdict, dod is fixed, a sample with that fault is added, and the count starts again. A wrong pass also gets its row in the record of TST-4.
- After 30 right verdicts in a row, at most about 1 verdict in 10 is wrong, at 95% confidence. roj merged 31 changes in the 9 days to Dec 20, 2026, so 30 changes take about 10 days at that pace.
- Condition 6 is stricter than RPT-7, which lets a project read as done while the report lists its older gaps. The pilot closes those too.
- A missing layer is no older gap, because SET-6 makes it a fail at every change. On Dec 18, 2026 roj had no integration layer of its own, no property test and no model, as [research.md](research.md) records, so roj gets those before its first change can pass.

Condition 2 holds a rule the first version does not build: the agent guard.
dod's own repository cannot pass that rule until it has a guard, so it gets one before the first pilot, and the design settles how.

## 8. What comes later

| What | What starts it |
|---|---|
| Four rules: documents (a decision log among them), dependencies, workflow files, and the agent guard | The first version is done. A person reads dod itself against them before the first pilot, as OPN-2 says |
| A change's new or changed tests run against main's code, control T15 | After the first version, because it adds a job to the program |
| Packs: an owner's own tools, which may bring plug-ins | After the first version |
| Java, Python, Go, then other languages | Java, Python and Go join with work support, after the first release. Each other language joins with the first project that uses it |
| Windows itself, without WSL | A project whose computer may not run WSL |
| Seven more kinds of test from the pre-production list: a pass or fail for mutation tests, benchmark tests, performance tests, UI/UX tests, threat modeling, usability tests and penetration tests | After the first version |
| Agents attack dod's own gate as a repeating job, and not only before a release, as TST-5 says | The first version is done |
| Projects move over from today's baseline | The owner, once the first version is done |

Private projects and Swift left this table on Dec 26, 2026, because their pieces start with the roj pilot. MRG-4 to MRG-6 hold the private ones, and MRG-6 lists five ways round the proof, two more than proposal 2 in [idea.md](idea.md) named.

The idea proposes four limits for a plug-in, as its proposal 3, and the owner has not answered them:

1. It only adds checks, and never loosens one of the core.
2. The project pins its exact version with a checksum.
3. One that fails to load reads as not run, so the gate refuses.
4. Its results print under the pack's name.

The owner answered on Dec 21, 2026 that a plug-in calls no model.

The seven kinds of test come from the owner's ask of Dec 22, 2026, and [standard.md](standard.md) says how each was held before.

- Mutation tests get a pass or fail of their own. In the first version they run on demand and refuse nothing, as SKL-3 says.
- Benchmark and performance tests need a limit: each project states one, or dod proves that none applies.
- UI/UX tests check the screen itself, where a project has one.
- Threat modeling leaves a document. dod can check that it exists and is current, and no program can check that its threats are the right ones.
- Usability tests and penetration tests need people. They join as rules outside the verdict, and done does not wait on them.

Each kind names the condition under which it does not apply, as RUN-1 asks of every rule.

## 9. What the trials showed

The first two trials ran on Dec 16, 2026, and a third, small one on Dec 21, 2026. [The coverage trial](prototype/coverage/README.md) has every number.

**The 95% gate would have refused 8 of roj's 10 merged code changes.**
Every test of every change passed.
Tests ran 87.7% of the 13,193 changed lines.
The eight refused changes were 972 tested lines short of the floor between them.
Two of the eight are refactors that moved old untested code, so moved code counts as changed.

**Most untested lines could have had a test.**
One reader sorted 40 of the 647 untested places, picked at random.
An ordinary test could reach 30 of them. About 6 had a good reason to stay untested, such as undoing a failed write.

**Shell coverage works on both systems.**
bashcov on macOS and kcov on Linux gave the same answer for each line of one of roj's scripts.

**GitHub shows a public project's ruleset to anyone, and not its classic branch protection.**
GitHub answers a read of the rulesets on roj's main with no sign-in.
It refuses a read of classic branch protection, its older kind of merge rule, without one.
On Dec 16, 2026, roj had no active rule and no required check on main, as [research.md](research.md) records.

**Two systems' coverage files disagree, and diff-cover's own join hides an untested line.**
The third trial gave diff-cover 12.0.0 one made-up change and a made-up coverage file for each of two systems.
One file gave 33% and a refusal, and the other 100% and a pass.
With both files, a line that never ran on the one system that built it read as covered.
A change whose lines no coverage file held passed the 95% floor.

## 10. Risks

| Risk | What limits it |
|---|---|
| A covered line is not a checked line. One study found weak checks or none in [80.2% of agents' test changes](https://arxiv.org/abs/2606.18168). | Tests that check nothing are listed, and mutation testing runs on demand. |
| In a change under 20 lines, one untested line is enough to refuse it, even a line with a good reason. | Nothing. The owner chose this in question 20. A pass then never rests on a line that a change excused for itself, as CHG-3 says. 13 of baseline's 47 code changes added fewer than 20 lines. |
| A refactor that moves untested code is refused. | The agent adds the tests first, in a change of their own. |
| A change that is mostly code for a system dod does not run on is refused, because such a line counts as untested. | Nothing, until dod runs on that system. The owner chose this on Dec 22, 2026. In WSL dod runs as on Linux, so code for Windows itself counts as untested. |
| A project on Bitbucket cannot read as done, and nothing holds a merge to its report. | The report says which two rules it could not read. The owner chose to start with the report alone on Dec 29, 2026. |
| The tool manager rests on one main author. | dod only reads its files, so another can replace it. |
| The gate itself can be wrong. | A planted fault for every rule, and a clean twin beside it. The easiest cheat for each rule, a round of attack before each release, and a record of every wrong pass. |
| One end date that passes refuses every change to the project, an urgent fix among them. | The report lists each end date before it passes, and the refusal says what to write. |
| Done reads as the whole standard while the first version checks 14 of its rules. | The report names the four rules it does not check, as RPT-1 says. The owner chose the plain word on Dec 22, 2026. |
| An owner can merge past the host's rule. | Nothing in dod. The report shows when the rule itself is missing. |

## 11. Left to the design

- The program's language and shape.
- How a language is added, and how a plug-in is loaded.
- The report's machine form, and how the host puts the report in the pull request. The form follows the fields of [blood's receipt](https://github.com/anomalyco/blood/blob/6698ea2baf022c3af5f9df4c945ed8de66fdfd9e/apps/bdev/release/receipt.blood): the commit, the check, its result, how many passed and failed, when it ran and for how long, where it ran, and the log with its checksum. RUN-3 lets two reports differ only in times, so where it ran can name the system and not the computer.
- How main's copy of a linter's own settings file is read.
- Where slow tests run, how a project declares where its end-to-end tests and its model run, and what the gate prints for a layer that runs after the merge.
- How main is repaired when main itself fails the gate.
- kcov or bashcov for Shell, and betterleaks or gitleaks for secrets.
- The property tool for each first language, whether dod checks that a property layer's tests are property tests, and how the model checker is pinned.
- Whether six program jobs are still enough with six layers.
- The folder of the decision log: `docs/adr`, as proposal 4 in [idea.md](idea.md) says, or another.
- How a coverage tool's own exclusion mark, code the coverage build leaves out, or code that no build holds is kept from taking a line out of the count. diff_cover's method, which control C2 names, skips a line that is missing from the coverage file.
- How a project names its systems, and how the coverage of each system's run is joined. In the trial of Dec 21, 2026, diff_cover's own join read a line as covered that never ran.
- The controls for the two rules that joined on Dec 22, 2026: what each refuses and what it lists, how dod reads an issue on each host and with the network off, when a release is checked, and what a program can prove of crash reports, and of a way to roll back beyond that it is written down.
- The tool for fuzz, smoke and contract tests in each first language, what each check refuses, and how dod proves that a project reads no outside input, ships nothing or publishes no interface.
- The condition under which each rule does not apply, and what counts as a project's own code.
- How dod counts the lines of a Shell function. shfmt prints a script's syntax tree, and the count was not tried.
- Which result of the first version can rest only on an agent's line, for RPT-4's sample.
- How the verdict words done for the languages checked, and how it measures an unjudged language's share of the code.
- How dod's own repository gets an agent guard before the first pilot, while the program's own guard comes later.
- What the report shows for classic branch protection on GitHub when it has no sign-in.
- How every computer and the host agree on the latest version of the standard.
- How the report tells an older gap from a new one, for a tool that keeps no list, and how a lint finding is matched with main's when its line or its file moved.
- How each language writes an issue and an end date beside a skip and beside a silenced check, how far ahead an end date may lie, and what the report says when a change moves one later.
- The form of the markers around the standard's block, and what a rule file with neither marker reads as.
- What happens to a change to dod that only dod's last release refuses.
- The tool that plants faults in dod's own code, once its language is picked.
- Whether an item that is only listed leaves its rule unmet, and so whether the gate's status and the verdict can differ. The badge reads the gate's status.
- The rule file's cap in bytes. Until Dec 25, 2026 this document listed a file over 1,500 words. The standard names no number, the article it follows gives 5,000 tokens as an example, and blood holds its own rule file to 8,192 bytes.
- How the vision skill is installed, how projects move from baseline, Windows and Git Bash, backpass inside this repository, and when a private project's branch takes in main.

The TLA+ model is extended there whenever the design changes the gate, the loop or the settings.

## 12. What the owner answered

The owner answered every question below on Dec 22, 2026, and approved this document with those answers.
Nothing in this section is open.

### What changed on Dec 26, 2026

The owner approved a plan for Swift and private projects, and chose when its pieces start. Merging the pull request that holds this approves it here.

| Before | Now | What it gives up |
|---|---|---|
| Question 3: Swift joins after the first version. | Its pieces start once the roj pilot has begun. It is still no part of what makes the first version done. | Swift is built on a dod that has not yet shown its 30 right verdicts, and may still change under it. |
| Question 16 in [idea.md](idea.md): the stored proof comes after the first version. | It starts with the roj pilot, because the first Swift project is private. | The same. |

### What changed on Dec 29, 2026

The owner asked to use dod on the code they write at work, and approved a plan for it. Merging the pull request that holds this approves it here.

| Before | Now | What it gives up |
|---|---|---|
| Question 3: each other language joins with the first project that needs it, and Python follows Swift. | Java, Python and Go join with work support, in that order, after the first release. None waits for Swift. | Work support and Swift change some of the same files, so they can wait for each other's merges. |
| The host is GitHub. | A project on Bitbucket is read with plain Git ([decision 0013](decisions/0013-bitbucket.md)). | Its merge rule is not known, its issues are not read, and it cannot read as done. |
| Windows joins with the first project that needs it. | It joins through WSL ([decision 0014](decisions/0014-report-first-and-wsl.md)). | dod does not run on Windows itself. |
| Each project gets a gate. | A work project starts with `dod report`, which refuses nothing. | A failing change can still go out. |

### What changed on Dec 30, 2026

A project could not move its code to another layout, since no layout passes under two settings that ask for different ones. Merging the pull request that holds this approves the answer ([decision 0016](decisions/0016-another-layout.md)).

| Before | Now | What it gives up |
|---|---|---|
| SET-3: main's formatter settings and the change's both judge every file. | A file that is exactly what the pinned formatter makes of main's answers to the change's settings alone, and none of its lines counts as changed. | A change can move main's code to a looser layout. The looser setting stands in every report. |

The owner asked to use dod on work projects in Python and Shell, and chose Python before Java. Merging the pull request that holds this approves it here.

| Before | Now | What it gives up |
|---|---|---|
| Java, Python and Go join with work support, in that order. | Python joins first, then Java, then Go. | Java joins in the second release of work support, and no longer in the first. |

### What changed on Jan 1, 2027

Each change to dod waited for a Mac of the owner, also one that only corrects a document. Merging the pull request that holds this approves the answer ([decision 0017](decisions/0017-documents-alone.md)).

| Before | Now | What it gives up |
|---|---|---|
| RUN-3 and question 10: every system the project names must pass before a merge. | In dod's own gate, a change that touches documents alone merges once Linux passed it. Every other change and every other project stay as they were. | A fault that only a Mac shows in such a change appears on main, where GitHub's Mac tests it. |

### The twelve questions

| # | Question | Answer | What it gives up |
|---|---|---|---|
| 1 | **Question 21.** What must have passed through dod before its first version counts as done? | 30 real changes in a row get a right verdict, and the pilot has no gap at all: its older gaps are closed too. Section 7 holds both conditions and their meanings. | About a week more than 10 changes take. The first version also waits until the pilot's older gaps are closed. |
| 2 | **The vision's coverage sentence.** Does it change to match the answer to question 20? | Yes. [VISION.md](../VISION.md) now says that no line is marked as needing no test, and that up to 5% untested is the only allowance. | Nothing beyond what question 20 gave up. |
| 3 | **Swift.** Does it join the first version? | No. Swift joins after the first version, with PraiseLineup as its first project. | The first version cannot judge a Swift app. |
| 4 | **The first pilot.** Which project is first, and what holds its gate? | roj is first, held by GitHub's merge rule, and PraiseLineup follows with Swift. This reverses the choice of Dec 20, 2026. | The first version judges roj, and the owner's app only later. |
| 5 | **The rules added on Dec 21, 2026.** Do what was asked for and the release join the first version? | Both join, and the first version has 14 rules. | The standard owes both rules' controls before the first version can be built. The gate runs on a change and not at a release, and no program check is known for a way to roll back or for crash reports. |
| 6 | **The first version's verdict.** What does the report say while it checks part of the standard, what must dod itself pass, and can a project with an unjudged language read as done? | The report says done when every checked rule is met. dod itself passes all of the standard before it judges another project: its gate passes the 14 rules, and a person reads dod against the other four. That is 18 rules: the standard's 16 and the two that row 5 adds. A project with a language dod cannot judge reads as done for the languages checked, and the verdict names each unjudged one. | Done reads as the whole standard while four rules are unchecked. dod's own repository needs a person's reading, and it cannot pass the agent guard rule until it has a guard. Done no longer means that dod read every line. |
| 7 | **The score and the badge.** How does the score count a rule that does not apply, and where does a badge read from? | Such a rule is left out of both numbers. The answer's own example was 11 of 11, from the 12 rules of the draft: with 14 rules, one that does not apply gives 13 of 13. The badge shows the verdict only, from the gate's status on GitHub. | Totals differ from project to project, and the badge shows no number. |
| 8 | **Proof that a rule does not apply.** What counts as proof, and what becomes of a project with no code, of a check no tool does, and of control S3? | Each rule names its condition, dod tests it on the tracked files, a rule with no condition always applies, and a line the project writes about itself is never proof. A project with no code of its own is judged on the rules that still apply, such as secrets. Where no tool does a check for a language, such as function length in Shell, dod counts it itself. Control S3 becomes a rule for agents, outside the verdict. | A project of documents can read as done with no test at all. dod builds one small check of its own. dod never proves where secrets live. |
| 9 | **Rules for agents.** How do the report and the hand-over show a rule no program can check? | In a section of their own in both, marked as not checked. | Unchecked rules appear in the same report as checked ones, under their own heading. |
| 10 | **One verdict across systems.** Must macOS and Linux agree for one commit? | Yes. Every system the project names must pass on the host. | One more host run for each system, and dod joins their coverage itself. An agent's run before a push covers one system only. |
| 11 | **Code that no build holds.** How does such a changed line count? | As untested, inside the 5% allowance. | A change that is mostly code for a system dod does not run on is refused until dod runs there. |
| 12 | **A lowered coverage floor.** May a project lower the 95% floor in main's settings? | No. 95% is fixed, and no setting lowers it. | A project joins only when each of its changes can reach 95%. |

### The pre-production list

On Dec 22, 2026 the owner also asked to add every kind of test on a pre-production list of 20 kinds, and said when the ten kinds that dod did not require join.
Fuzz, smoke and contract tests join the first version, and section 5 holds them.
The other seven come later, and section 8 holds them.
This changes two earlier answers in [idea.md](idea.md): its question 7 kept mutation tests on demand with no pass or fail, and its question 11 kept contract tests optional.
It gives up a smaller first version: three more checks are built and tried before the first pilot, and each can give a wrong verdict.

### The ten proposals

The first six went to the owner with the first draft on Dec 16, 2026.
The other four are points where that draft settles something the idea leaves open, or differs from the standard without saying so.
The owner was asked on Dec 22, 2026 which of the ten to refuse, and refused none, so all ten stand.
The list below is as it was put to the owner. Where it says what the standard says, it means the standard before Dec 22, 2026, and [standard.md](standard.md) now carries a dated note at each of those places.

1. On a public project the gate refuses the merge, not the push, as MRG-2 says. The first version has no guard on the owner's computer, and the agent runs the same check before it pushes.
2. The gate refuses only what a change adds and lists older gaps, as CHG-1 says. Tests, types and format still judge the whole project, because their tools cannot judge one line.
3. Every change to code with no changed test is listed, not only a fix, as CHG-5 says. The program cannot tell a fix from a feature.
4. A test that checks nothing is listed and not refused, and so is a fixed sleep. This loosens control T4 for the first version, because no Rust or Shell tool that finds them is known.
5. macOS and Linux come first, and Windows joins with the first project that needs it.
6. This document shows which requirements are built, in the State column of section 6.
7. Whole-project coverage is printed and compared with nothing. Control C3 says it may not fall, and the standard cut the program's job of comparing it with main.
8. A unit test that starts a program is listed and not refused, as the Honest tests rule in section 5 says. It is the third part of control T4, and proposal 4 named only the other two.
9. The gate finishes the stage that fails and lists all of that stage's faults, as RUN-7 says. The standard says the gate stops at the first failure.
10. An `.env` file that git does not ignore is listed and not refused, as the Secrets rule in section 5 says. Control S1 holds both the scanner and the ignored `.env` files in the gate, so this loosens it for the first version. The first draft gave no reason.

## 13. What joined on Dec 25, 2026

The owner picked seven parts of the checking process of [Rattle](https://github.com/anthropics/rattle), a language whose programs are proven, and fourteen ideas from [blood](https://github.com/anomalyco/blood), a programming language.
[Issue 14](https://github.com/rojcarranza/dod/issues/14) holds the pick, and each item is written here in dod's own words.
No file and no text of either project was copied.
Pages of both were read on Dec 25, 2026: Rattle at commit [3237c14](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56), and blood at commit [6698ea2](https://github.com/anomalyco/blood/tree/6698ea2baf022c3af5f9df4c945ed8de66fdfd9e).

### From Rattle

| # | Part | Where it is |
|---|---|---|
| 1 | A page on what a pass leaves out, linked from the report | RPT-9 |
| 2 | A record of every wrong pass, with the sample that now refuses it | TST-4, section 7 |
| 3 | The easiest cheat for each rule, kept as a sample | TST-3 |
| 4 | Refusals that state the fix: what was seen, the cause and what to write | RPT-8 |
| 5 | The skill as a numbered loop with exact commands, a reading budget and an honest line on effort | SKL-1 |
| 6 | Agents that attack the gate before each release, on a different model from the author's, and later as a repeating job | TST-5, section 8 |
| 7 | A count, for each release, of the planted faults that dod's own tests catch | TST-6 |

### From blood

| # | Idea | Where it is |
|---|---|---|
| 1 | Tests on both sides of each limit, in throwaway Git repositories | TST-1 |
| 2 | A broken marker around the standard's block stops the run | SET-5, section 5 |
| 3 | A layer or a property test that runs nothing is a fail | SET-6, section 5 |
| 4 | Replay a flaky seed and find its cause, and never retry or sleep | SKL-4 |
| 5 | Each sample names the rule and the result it expects, and fails for any other reason | TST-2 |
| 6 | A lint finding is new when main lacks it, not when its line moved | CHG-1, section 5 |
| 7 | dod's last release and the new build both judge each change to dod | OPN-2 |
| 8 | Tests hold the skill to dod's rules, commands and never list | SKL-1 |
| 9 | One required check, in which a skipped job in scope fails | MRG-1, section 5 |
| 10 | The rule file names no `file:line`, and its cap is in bytes | Section 5 lists both, and section 11 leaves the number to the design |
| 11 | Each skip or silenced check names an issue and an end date, and refuses after it | CHG-7, section 5 |
| 12 | The report's machine form follows the fields of blood's receipt | Section 11, for the design |
| 13 | A scan for the owner's own names, with the list outside the core | Dropped by the owner on Dec 25, 2026 ([decision 0007](decisions/0007-drop-the-scan-for-the-owners-names.md)) |
| 14 | Release checks that a program can run | REL-1, because the release joined the first version on Dec 22, 2026 |

### What this changes in earlier answers

| Before | Now | What it gives up |
|---|---|---|
| Question 8 in [idea.md](idea.md): a skip with a condition and a reason is counted and never refuses. | It also names an issue and an end date, and it refuses once that date has passed. | A test that can only run on one system needs its end date moved on for as long as it lives. One passed date refuses every change to the project. |
| Silenced checks were only listed. | They follow the same rule as a skip. | Each marker that silences a linter on one line now needs an issue and an end date. |
| Lint refused a new finding on a changed line. | It refuses a finding that main lacks, on any line. | The linter judges main's code too. A change can be refused for a finding on a line it did not touch, when the change caused it. |
| The rule file refused nothing. | A broken marker around the standard's block stops the run. | A slip in one marker hides every other result until it is mended. |
| A rule file over 1,500 words was listed. | Its cap is in bytes. | The number is open until the design picks it. |

The first version is done later than it was: section 7 asks for a proof of every requirement, and these rows are among them.

### Not picked

Two parts were considered and not picked: generated projects as tests, and a second program that rechecks the verdict.
Proofs of dod's own code were not picked on that day either, and joined afterwards as TST-7.
