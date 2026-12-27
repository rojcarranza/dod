# dod: build plan

Status: approved 2026-12-25

This plan cuts [the design](ARCHITECTURE.md) into pieces.
Each piece is one pull request, and it starts once the pieces under Needs are merged.
The order is that of the numbers wherever two pieces could run either way.

## What every piece does

- It adds the samples that show what it builds, on both sides of each limit, each naming the rule and result it expects (TST-1, TST-2).
- It adds the easiest cheat for each rule it builds as a sample (TST-3).
- It passes its Check, and `sh scripts/plan-first.sh guard origin/main`.
- For each rule under Rules it adds or extends the proof, the cases and, for TLA+, the replay, until `sh scripts/proofs.sh` accepts it.
- It marks its row `[x]` and updates the State column of the [requirements](PRD.md) it changes. A requirement built in several pieces reads as built at the last of them.

A rule is named in each piece whose code could break it.
Its proof runs on every pull request from the first of those pieces on.
Until the piece that builds a rule, the report lists it as unchecked and leaves it out of the verdict and the score.
The cases for a Lean rule call the shipped functions in `crates/core/`, through an example program that is no command of dod.

## Pieces

A Check is run from the root of the repository.
`e2e <name>` stands for `cargo nextest run -p dod --test e2e_<name>`, which runs the samples in `crates/dod/tests/e2e_<name>.rs`.
`proofs` stands for `sh scripts/proofs.sh`.

| Done | # | Piece | Needs | Rules | Check | Review | Done when |
|---|---|---|---|---|---|---|---|
| [x] | 1 | Thin slice: `dod check` runs rustfmt on a throwaway repository and passes or refuses | - | R1, R9 | `e2e slice`, `proofs` | normal | The two crates of the design exist, with Lean set up in `proofs/`. A formatted sample exits 0, an unformatted one exits 1, a missing rustfmt reads as not run, and a sample with no Rust file reads as does not apply. The project is left as it was. dod's tests run on Linux and macOS on each pull request |
| [x] | 2 | Pinned tools | 1 | R1 | `e2e pins`, `proofs` | normal | dod reads each kind of pin file, a tool one version off reads as not run with both versions named, and dod installs nothing and asks nothing |
| [x] | 3 | Report and verdict | 2 | R1, R6, R9 | `e2e report`, `proofs` | normal | `dod check` and `dod report` write JSON and text from the same data, with pass, fail, does not apply and not run, the score, the verdict, the unchecked rules, the rules for agents, each unjudged language and a three-part fix for each refusal. A project of documents only is judged on what applies. The page on what a pass leaves out exists |
| [x] | 4 | Main beside the change: Rust lint, types and function length | 3 | R2, R5, R9 | `e2e lint`, `proofs` | normal | A lowered limit used by the same change is refused, and so is a raised limit it fails. A finding that main lacks refuses, an older one that only moved is listed, and every looser setting is listed |
| [x] | 5 | Shell format, lint and function length | 4 | R2, R5, R9 | `e2e shell`, `proofs` | normal | shfmt, shellcheck and dod's line count judge a Shell project as piece 4 judges a Rust one |
| [x] | 6 | Files and secrets | 4 | R2, R9 | `e2e files`, `proofs` | independent | A change that takes a code file past 1,000 lines or adds a binary is refused, one from 500 is listed, and a planted secret refuses without being printed |
| [x] | 7 | The rule file and the standard's words | 3 | R8 | `e2e block`, `proofs` | normal | `standard/` holds each rule's words, `dod block` prints the block, each broken marker stops the run, and a changed block, the 8,192-byte cap and the other listed faults show |
| [x] | 8 | Rust test layers: unit, integration and property | 4, 7 | R1, R2, R9, R13 | `e2e layers`, `proofs` | normal | The layer table is read, `dod check --static` runs the first stage, unit tests over 60 seconds are listed, stages run cheapest first, a layer with no command or no passed test fails, and a property test that ran no case fails. This piece tries proptest's output first |
| [x] | 9 | Shell test layers: bats and `dod prop` | 5, 8 | R9, R13 | `e2e shell_layers`, `proofs` | normal | The same holds for Shell, and `dod prop` counts the cases it runs from a fixed seed |
| [x] | 10 | Skips, honest tests and exceptions | 9 | R2, R7, R9, R15 | `e2e exceptions`, `proofs` | normal | Focus, retries and bare skips refuse. Tests that check nothing, fixed sleeps and unit tests that start a program are listed, the last also by a second unit run with no program on the search path. Issue and end date are checked against main's commit date. Skips, silenced checks, deleted tests and code changed with no test are listed |
| [x] | 11 | Coverage of changed lines: Rust | 8 | R3, R4, R9 | `e2e coverage`, `proofs` | normal | 94% refuses and 95% passes, and an excluded line, a `cfg(windows)` line and a line behind an unused feature each count as untested |
| [x] | 12 | Coverage of changed lines: Shell | 9, 11 | R3, R4, R9 | `e2e shell_coverage`, `proofs` | normal | bashcov's hits are judged the same way, on Linux and on macOS |
| [x] | 13 | Facts from GitHub: newest release, merge rule, behind main | 4, 7 | R1, R10, R12 | `e2e host`, `proofs` | independent | Against recorded answers: an older dod refuses, an offline one says so and lists no block change, a branch behind main refuses, and a weak or unreadable merge rule is listed. With no release yet, none counts as newer |
| [x] | 14 | What was asked for | 8, 9, 13 | R9, R14 | `e2e asked`, `proofs` | normal | A change with no issue, an acceptance line with no test, and a named test that did not pass each refuse. With no network the check reads as not run |
| [x] | 15 | The release rule and `dod release` | 4, 7 | R6, R9 | `e2e release`, `proofs` | normal | Each missing part of a release refuses, a line about crash reports prints as stated, and `dod release <tag>` refuses a tag that differs from the files or a program that prints another version |
| [x] | 16 | The gate on GitHub, on several systems | 10, 12, 13 | R1, R2, R3, R4, R6, R10, R11 | `e2e join`, `proofs`, and a pull request on a trial repository | independent | A workflow a project can copy, which builds dod from a named commit until there is a release, lists a changed gate workflow and runs the gate on each named system, `dod join` judges coverage once and refuses a missing, skipped or cancelled job, the report and score show in the pull request, and GitHub refuses the merge of a failing change, of a branch behind main and of two changes that fail only together |
| [x] | 17 | End-to-end and model layers, before or after the merge | 9, 13 | R1, R2, R9, R13 | `e2e after_merge`, `proofs` | independent | TLC runs from its pin, each config gives its declared verdict and one must fail. A layer set to run after the merge is read from main's newest run, and runs in the gate when that run failed or is missing |
| [x] | 18 | Fuzz, smoke and contract tests | 9 | R2, R9, R13 | `e2e kinds`, `proofs` | normal | Each kind is required where the design says and set aside only on its condition. This piece tries bolero on stable Rust first |
| [x] | 19 | The hand-over | 6, 10, 12, 14, 15, 16, 17, 18 | none | `e2e handover` | normal | Each gap has a fix in order with a done-when command, the never list ends it, and a recorded run shows an agent with only the hand-over closing every gap of a sample |
| [x] | 20 | The `/dod` skill | 19 | none | `cargo nextest run -p dod --test int_skill` | normal | The skill's rules, commands and never list are held to dod's by a test, it covers random failures and mutation testing on demand, and one recorded session each in Claude Code, Copilot and Codex closes a planted gap |
| [x] | 21 | The scan for the owner's names, removed by piece 28 | 1 | none | none | independent | Nothing: the owner dropped the scan ([decision 0007](decisions/0007-drop-the-scan-for-the-owners-names.md)) |
| [ ] | 22 | dod passes its own gate | 19, 20, 39, 40 | R10, R11 | `cargo run -p dod -- check`, `proofs` | independent | dod's repository holds the block and all six layers, its gate passes the 14 rules on both systems, GitHub requires it and has refused a planted fault, cc-safety-net guards agents, and a dated reading of the other four rules finds each met |
| [ ] | 23 | Attack dod before its first release | 22 | none | `cargo nextest run --workspace` | independent | Each rule has its cheat sample, every command and option still refuses a failing sample, agents on another model have tried to pass a faulty change, the record of wrong passes and the page on what a pass leaves out are current, and the count of planted faults caught is written |
| [ ] | 24 | The release workflow, and the last release's second verdict | 23 | R10, R12 | `proofs`, and the release workflow's dry run on the pull request | independent | The dry run gives the binaries, checksums and skill, the workflow a project copies installs the newest release, and a job judges each change to dod with the last release and the new build, saying so where there is no release yet |
| [ ] | 25 | The first release | 24 | none | `mise install` of the tag in an empty project | normal | The tag is published, mise installs it, the reports of two macOS and two Linux computers differ only in times, system and logs, a change to dod shows both verdicts, and the record of all this is in dod's documents |
| [ ] | 26 | The roj pilot begins | 25 | none | `dod check` in a clone of roj | normal | roj has its six layers, its gate runs dod, GitHub requires it and has refused a planted fault, and dod holds the record where each verdict is reviewed |
| [x] | 27 | The names scan answers no fork, removed by piece 28 | 21 | none | none | independent | Nothing: the owner dropped the scan ([decision 0007](decisions/0007-drop-the-scan-for-the-owners-names.md)) |
| [x] | 28 | Drop the scan for the owner's names | 27 | none | `cargo nextest run --workspace --locked`, and `git grep DOD_NAMES -- . ':!docs'` finds nothing | normal | No workflow, script or sample of the scan is left, and the requirements, design and README no longer ask for it |
| [ ] | 29 | Someone else's project | 25 | none | `dod check` of the released dod in a clone of a public project by another person | independent | A dated reading of the standard, the program and the skill finds no tool, person or address that only the owner has. The released dod judges a Rust or Shell project by another person with no change to dod, whether it passes or refuses. dod's documents hold the record of both |
| [x] | 38 | The issue list: readable output, the arrow keys and `dod show` | 9 | none | `e2e show`, `e2e terminal`, `e2e report` | normal | On a terminal, `dod check` opens every issue in a full-screen list that the arrow keys move through, leaves a numbered list grouped by rule behind, and names the check that runs while it works. `dod show` opens an issue, a rule, a file or the whole of the last report. Anywhere else the whole report prints, with nothing cut or colored. No sample's result, score or exit code changes, and no secret is in the list, in `dod show` or in the kept report |
| [x] | 39 | An end-to-end test counts for its own changed lines | 11, 12, 17 | R3, R4, R9, R13 | `e2e coverage`, `e2e shell_coverage`, `e2e after_merge`, `proofs` | normal | A change that adds an end-to-end test in Rust or in bats passes Coverage once the gate ran that test. A line of the product that only an end-to-end test reaches still counts as untested, also where the product keeps its code in a folder of tests. A layer set to run after the merge runs in the gate for a change to its tests that no other layer runs |
| [x] | 40 | A fuzz, smoke or contract test counts for its own changed lines | 18, 39 | R3, R4, R9, R13 | `e2e coverage`, `e2e shell_coverage`, `e2e after_merge`, `proofs` | normal | A change that adds a fuzz, smoke or contract test in Rust or in Shell passes Coverage once the gate ran that test. A line of the product that only such a test reaches still counts as untested. An end-to-end layer set to run after the merge still waits when the change edits only tests that other layers run |
| [x] | 41 | A sample takes no folder that an earlier run left | 1 | none | `e2e slice` | normal | A test run that is killed leaves its sample folders behind, and a later run may get its process id. A sample made where such a folder or its GitHub answers stand takes another name, so it neither fails nor reads the old answers |
| [x] | 43 | The editor opens at the line when its path has a space | 38 | none | `e2e terminal` | normal | `EDITOR` and `VISUAL` hold a command that a shell reads, so a path with a space in it stands in quotes there. With such a path, `o` in the issue list opens the file at its line, as it does with any other path |

Before piece 22, one pull request that is no piece formats `scripts/plan-first.sh` and `scripts/proofs.sh` as shfmt writes them.
dod judges the format of a whole project, and shfmt would change both today.
It changes those two files alone, because the check refuses a change to itself beside any other file, and it marks no row.
Their behavior stays the same, and they then differ in layout from the copies in the skill they came from.

Piece 26 changes roj in pull requests of roj's own.
dod's pull request for it holds the record.
Piece 29 changes nothing in the other person's project and posts nothing there.
The pull requests of pieces 25, 26 and 29 hold documents alone, because what they show exists only after a release or a merge.
A fault found on the way is a new piece here, added with documents alone before it is fixed.

## Order

```mermaid
flowchart TB
  p1[1 Thin slice] --> p2[2 Pins] --> p3[3 Report]
  p3 --> p4[4 Main and change]
  p3 --> p7[7 Rule file]
  p4 --> p5[5 Shell static]
  p4 --> p6[6 Files and secrets]
  p4 --> p8[8 Rust layers]
  p7 --> p8
  p5 --> p9[9 Shell layers]
  p8 --> p9
  p9 --> p10[10 Exceptions]
  p8 --> p11[11 Rust coverage]
  p9 --> p12[12 Shell coverage]
  p11 --> p12
  p4 --> p13[13 GitHub facts]
  p7 --> p13
  p8 --> p14[14 Asked for]
  p9 --> p14
  p13 --> p14
  p4 --> p15[15 Release rule]
  p7 --> p15
  p10 --> p16[16 Gate on GitHub]
  p12 --> p16
  p13 --> p16
  p9 --> p17[17 E2E and model]
  p13 --> p17
  p9 --> p18[18 Fuzz, smoke, contract]
  p10 --> p19[19 Hand-over]
  p12 --> p19
  p14 --> p19
  p15 --> p19
  p16 --> p19
  p17 --> p19
  p18 --> p19
  p19 --> p20[20 Skill]
  p6 --> p19
  p19 --> p22[22 dod passes dod]
  p20 --> p22
  p22 --> p23[23 Attack] --> p24[24 Release workflow] --> p25[25 First release] --> p26[26 roj pilot]
  p25 --> p29[29 Someone else's project]
  p9 --> p38[38 Issue list]
  p11 --> p39[39 End-to-end tests' own lines]
  p12 --> p39
  p17 --> p39 --> p22
  p18 --> p40[40 Fuzz, smoke, contract tests' own lines]
  p39 --> p40 --> p22
```

## Where each requirement is built

| Requirements | Pieces |
|---|---|
| RUN-1 | 1, 3, 15 |
| RUN-2 | 1, 3 |
| RUN-3 | 3, 16, 25 |
| RUN-4 | 1, 2, 13, 14, 17, 38 |
| RUN-5 | 1, 2 |
| RUN-6 | 2 |
| RUN-7 | 8 |
| RUN-8 | 1, 23 |
| SET-1 | 13 |
| SET-2 | 2 |
| SET-3, SET-4 | 4, 5, 6, 10 |
| SET-5 | 7 |
| SET-6 | 8, 9, 17 |
| SET-7 | 18 |
| CHG-1 | 4, 5, 6, 10 |
| CHG-2 | 11, 12, 16, 39, 40 |
| CHG-3 | 11, 12, 16 |
| CHG-4, CHG-5, CHG-7 | 10 |
| CHG-6 | 14 |
| MRG-1, MRG-2 | 16, 22 |
| MRG-3 | 13 |
| REL-1 | 15, 24 |
| RPT-1, RPT-8 | 3, 38, then each rule's piece, finished at 18 |
| RPT-4 | 3, 15 |
| RPT-6 | 3 |
| RPT-7 | 3, 4 |
| RPT-2, RPT-3 | 19 |
| RPT-5 | 3, 16 |
| RPT-9 | 3, 23 |
| SKL-1 to SKL-4 | 20 |
| OPN-1 | 29 |
| OPN-2 | 22, 24, 25 |
| OPN-3 | 7 |
| TST-1, TST-2 | 1, then every piece |
| TST-3 | Every piece, checked whole in 23 |
| TST-4, TST-5, TST-6 | 23, then before each release |
| TST-7 | 1, then every piece that names a rule |

## Milestones

| Milestone | For | Reached when |
|---|---|---|
| Alpha | The owner, on dod itself | Piece 22 is done: dod's own gate holds its main |
| Beta | The owner, on roj | Pieces 25 and 26 are done |
| 1.0, the first version | Anyone | Every condition of section 7 of the [requirements](PRD.md) holds: each requirement's proof is linked, 30 real changes in a row got a right verdict, the roj pilot has no gap left and the owner says so |

## Steps only the owner can do

| Step | When |
|---|---|
| Merge each piece's pull request | Every piece |
| Allow a public trial repository on their account, or name one | Piece 16 |
| Sign in to Claude Code, Copilot and Codex for the three skill sessions | Piece 20 |
| Allow the required check on dod's main, and the planted fault | Piece 22 |
| Allow the first release to be published | Piece 25 |
| Allow the required check on roj's main | Piece 26 |
| Merge past GitHub's rule, only where [decision 0005](decisions/0005-when-only-the-last-release-refuses.md) applies | After piece 25 |
| Say that the first version is done | 1.0 |

## Cut first

Every requirement of section 6 is part of the first version, so none of them is marked.
These two come from the design alone, and cutting one changes the design in a pull request with documents alone.

- ~ The comment on the pull request that dod keeps up to date. The job's summary holds the same report.
- ~ Binaries for systems that neither dod nor roj runs on. The design lists four.
