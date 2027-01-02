# dod: build plan

Status: approved 2026-12-25

This plan cuts [the design](ARCHITECTURE.md) into pieces.
Each piece is one pull request, and it starts once the pieces under Needs are merged.
The order is that of the numbers wherever two pieces could run either way.
Pieces 61 to 69 and 71 are the exception: they do not wait for pieces 30 to 37 and 42.
Among them Python comes first: pieces 66 and 67 come before 62 and 63.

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
| [x] | 22 | dod passes its own gate | 19, 20, 39, 40 | R10, R11 | `cargo run -p dod -- check`, `proofs` | independent | dod's repository holds the block and all six layers, its gate passes the 14 rules on both systems, GitHub requires it and has refused a planted fault, cc-safety-net guards agents, and a dated reading of the other four rules finds each met |
| [x] | 23 | Attack dod before its first release | 22 | none | `cargo nextest run --workspace` | independent | Each rule has its cheat sample, every command and option still refuses a failing sample, agents on another model have tried to pass a faulty change, the record of wrong passes and the page on what a pass leaves out are current, and the count of planted faults caught is written |
| [x] | 24 | The release workflow, and the last release's second verdict | 23 | R10, R12 | `proofs`, and the release workflow's dry run on the pull request | independent | The dry run gives the binaries, checksums and skill, the workflow a project copies installs the newest release, and a job judges each change to dod with the last release and the new build, saying so where there is no release yet |
| [x] | 25 | The first release | 24, 80, 81 | none | `mise install` of the tag in an empty project | normal | The tag is published, mise installs it, the reports of two macOS and two Linux computers differ only in times, system and logs, a change to dod shows both verdicts, and the record of all this is in dod's documents |
| [x] | 26 | The roj pilot begins | 25 | none | `dod check` in a clone of roj | normal | roj has its six layers, its gate runs dod, GitHub requires it and has refused a planted fault, and dod holds the record where each verdict is reviewed |
| [x] | 27 | The names scan answers no fork, removed by piece 28 | 21 | none | none | independent | Nothing: the owner dropped the scan ([decision 0007](decisions/0007-drop-the-scan-for-the-owners-names.md)) |
| [x] | 28 | Drop the scan for the owner's names | 27 | none | `cargo nextest run --workspace --locked`, and `git grep DOD_NAMES -- . ':!docs'` finds nothing | normal | No workflow, script or sample of the scan is left, and the requirements, design and README no longer ask for it |
| [x] | 29 | Someone else's project | 25 | none | `dod check` of the released dod in a clone of a public project by another person | independent | A dated reading of the standard, the program and the skill finds no tool, person or address that only the owner has. The released dod judges a Rust or Shell project by another person with no change to dod, whether it passes or refuses. dod's documents hold the record of both |
| [ ] | 30 | Swift pins, format, lint, types and function length | 26 | R1, R2, R5, R9 | `e2e swift`, `proofs` | independent | swift-format, SwiftLint and the compiler judge a Swift project as piece 4 judges a Rust one. A toolchain one version off reads as not run, and a project that needs Xcode reads as not run on Linux, never as does not apply. A computed property over 100 lines is a long function, and `.build` folders are left out of the lint |
| [ ] | 31 | Swift test layers: unit, integration and property | 8, 30 | R1, R9, R13 | `e2e swift_layers`, `proofs` | independent | Passed tests are counted from `swift test` and from Xcode's result bundle, never from an exit code. A property test runs the saved seeds first, gives the same cases from one seed, and fails when it ran too few |
| [ ] | 32 | Swift skips, honest tests and exceptions | 10, 31 | R2, R7, R9, R15 | `e2e swift_exceptions`, `proofs` | independent | Each Swift skip, a cancelled test included, expected failure, retry setting and silenced check refuses or is listed as its match in Rust |
| [ ] | 33 | Coverage of changed lines: Swift | 11, 31 | R3, R4, R9 | `e2e swift_coverage`, `proofs` | independent | 94% refuses and 95% passes, a line in an `#if` block that the build left out counts as untested, a file the parser cannot read leaves the rule not run, and package code that only an app test runs counts as run |
| [ ] | 34 | Swift end-to-end, fuzz, smoke and contract tests | 17, 18, 31 | R1, R2, R9, R13 | `e2e swift_kinds`, `proofs` | independent | UI tests are the end-to-end layer, fuzz inputs come from dod's seeds, a named test starts the built app, and a published package is compared with main's |
| [ ] | 35 | The stored proof and the push guard | 26 | R16, R17 | `e2e guard`, `proofs` | independent | A passed check of a clean commit stores a proof in the clone. A push hook that runs `dod guard` refuses a branch whose newest commit has a missing, failed or partial proof or another commit's, and the project's own hook rules keep working |
| [ ] | 36 | Private projects: what GitHub does not hold | 13, 17, 35 | R1, R9, R13 | `e2e private`, `proofs` | independent | dod reads GitHub with a token and reads as not run without one. Proven merge passes only with the guard set up, the report lists each way round and each commit on main with no proof, and a layer after the merge is read from its own stored proof |
| [ ] | 37 | Attack Swift and private support, then release it | 32, 33, 34, 36 | none | `cargo nextest run --workspace`, and the release workflow's dry run | independent | Each new rule has its cheat sample, agents on another model have tried to pass a faulty change, the skill and the hand-over cover Swift and private projects, the page on what a pass leaves out is current, and the release is out after the owner's yes |
| [x] | 38 | The issue list: readable output, the arrow keys and `dod show` | 9 | none | `e2e show`, `e2e terminal`, `e2e report` | normal | On a terminal, `dod check` opens every issue in a full-screen list that the arrow keys move through, leaves a numbered list grouped by rule behind, and names the check that runs while it works. `dod show` opens an issue, a rule, a file or the whole of the last report. Anywhere else the whole report prints, with nothing cut or colored. No sample's result, score or exit code changes, and no secret is in the list, in `dod show` or in the kept report |
| [x] | 39 | An end-to-end test counts for its own changed lines | 11, 12, 17 | R3, R4, R9, R13 | `e2e coverage`, `e2e shell_coverage`, `e2e after_merge`, `proofs` | normal | A change that adds an end-to-end test in Rust or in bats passes Coverage once the gate ran that test. A line of the product that only an end-to-end test reaches still counts as untested, also where the product keeps its code in a folder of tests. A layer set to run after the merge runs in the gate for a change to its tests that no other layer runs |
| [x] | 40 | A fuzz, smoke or contract test counts for its own changed lines | 18, 39 | R3, R4, R9, R13 | `e2e coverage`, `e2e shell_coverage`, `e2e after_merge`, `proofs` | normal | A change that adds a fuzz, smoke or contract test in Rust or in Shell passes Coverage once the gate ran that test. A line of the product that only such a test reaches still counts as untested. An end-to-end layer set to run after the merge still waits when the change edits only tests that other layers run |
| [x] | 41 | A sample takes no folder that an earlier run left | 1 | none | `e2e slice` | normal | A test run that is killed leaves its sample folders behind, and a later run may get its process id. A sample made where such a folder or its GitHub answers stand takes another name, so it neither fails nor reads the old answers |
| [ ] | 42 | The PraiseLineup pilot begins | 37 | none | `dod check` in a clone of PraiseLineup | normal | PraiseLineup has its six layers, its push guard has refused a planted fault, and dod holds the record where each verdict is reviewed |
| [x] | 43 | The editor opens at the line when its path has a space | 38 | none | `e2e terminal` | normal | `EDITOR` and `VISUAL` hold a command that a shell reads, so a path with a space in it stands in quotes there. With such a path, `o` in the issue list opens the file at its line, as it does with any other path |
| [x] | 44 | Tests hold the plan check scripts to what dod needs from them | 22 | none | `cargo nextest run -p dod --test int_plan_check` | normal | Four integration tests show that the plan check names the open stage of an empty project, that the proof check passes a project that has no rule to prove, that neither script runs a download that is not the one it names, and that the setup of the proof check installs dod's own Rust before a proof needs it. They pass on the copies of the scripts, and are written to pass also on short scripts that fetch the skill's ([decision 0011](decisions/0011-fetch-the-plan-check.md)) |
| [x] | 45 | The fix for a missing cargo-semver-checks pin names one that mise installs | 18 | none | `e2e kinds` | normal | dod's fix text and `docs/usage.md` name `github:obi1kenobi/cargo-semver-checks`, which mise installs. The aqua registry has no package under the name they give today |
| [x] | 46 | A test holds each pin that dod names to what mise installs | 45 | none | `cargo nextest run -p dod --bins pins` | normal | The gate has mise install dod's own `mise.toml` on Linux and macOS. A test fails when a pin that dod's fix text or `docs/usage.md` names does not stand there. The fix for a missing cargo-llvm-cov pin names `aqua:taiki-e/cargo-llvm-cov`, since mise has nothing under the name it gives today |
| [x] | 47 | The samples of dod's tests share what they compile | 22 | none | `cargo nextest run -p dod --test int_share_builds`, `e2e coverage` | normal | On GitHub, every build that dod starts for a sample asks one compile store first, on Linux and macOS, and a sample finds there what another one compiled. No test, case or sample is dropped, and the macOS job of the gate takes under 20 minutes, as the median of three runs |
| [x] | 48 | dod sees a skip, a retry or a mark in words other than the usual ones | 10, 23 | R7, R15 | `cargo nextest run -p dod --test int_hidden_marks`, `e2e exceptions`, `proofs` | normal | Rows 7 and 21 to 27 of the [record of wrong passes](wrong-passes.md) each name a sample. A raw word such as `r#ignore`, a word that a macro of the project puts into an attribute, a bare `skip` in a helper beside an unrelated function of that name and a retry setting in quotes refuse. A test of main that a macro may leave out, or that the change marks `#[should_panic]`, is listed. A `.bats` file that calls the project's own function named `skip` is not refused |
| [x] | 49 | Tests catch the planted faults that could change a verdict | 23 | none | `cargo nextest run --workspace` | normal | The [record of the attack](trials/attack.md) names 19 planted faults that dod's tests missed and that could change what dod decides. Each was planted again, and the record names the test that failed on it. dod's own code stays the same |
| [x] | 50 | dod sees a runner setting or a build that hides a failing test, and a property test that tries too little | 8, 23 | R1, R13 | `cargo nextest run -p dod --test int_runner_settings`, `e2e layers`, `proofs` | normal | Rows 18 to 20 of the [record of wrong passes](wrong-passes.md) each name a sample. The settings of cargo-nextest count behind a link as they do in a plain file, so none leaves out a test that fails. A command that builds its tests with `--release` or another profile of cargo is listed in every report until it is back. A property test that tried fewer than 256 inputs refuses, also when it gives itself that number |
| [x] | 51 | Coverage counts the lines that a file, a substitution, an attribute or a `Systems:` line hid | 11, 12, 16, 23 | R3, R4 | `cargo nextest run -p dod --test int_hidden_lines`, `e2e coverage`, `e2e shell_coverage`, `e2e join`, `proofs` | normal | Rows 12 to 17 of the [record of wrong passes](wrong-passes.md) each name a sample. Calls in a file that `include!` puts into a function, a file whose name `include!` gets from parts, a `$(...)` in `${...}` that Bash passed over, one in the name of a file in `$(<...)` and a function under a tool's attribute count as untested where no test ran them. A change that is the first to name a second system has its lines judged by `dod check`. A table for a static, and a `$(...)` on the line of its command, are not refused |
| [x] | 52 | dod sees which shell a script is for, and a script of tests that no longer runs | 5, 10, 23 | R9, R15 | `cargo nextest run -p dod --test int_shell_language`, `e2e shell`, `e2e exceptions`, `proofs` | normal | Rows 2 and 6 of the [record of wrong passes](wrong-passes.md) each name a sample. A `# shellcheck shell=` that names another shell than the `#!` line is a silenced check, and one that names the same shell is none. Bash behind an option of `env` that takes a value is formatted and linted. A property or fuzz script that main ran and the change does not, since it lost its `#!` line or moved, is listed |
| [x] | 53 | dod sees a fault that its tool never read: in a documentation example, behind a link, in a text named like an archive, and under a changelog's title | 4, 6, 15, 23 | R1, R5 | `cargo nextest run -p dod --test int_unread_faults`, `e2e files`, `e2e release`, `proofs` | normal | Rows 8 to 11 and 28 of the [record of wrong passes](wrong-passes.md) each name a sample. A documentation example that does not compile refuses, and none is run. A link with the name of a code file counts the lines of the file it leads to. A script that Zsh compiled is a built file. A token in a text file refuses whatever archive the file is named like. A changelog whose title alone names the new version refuses, and an entry with smaller headings of its own passes |
| [x] | 54 | A settings file under another spelling of its name counts where its tool opens it | 4, 5, 23 | R2 | `cargo nextest run -p dod --test int_settings_names`, `e2e lint`, `e2e shell`, `proofs` | normal | Rows 1, 4, 35 and 36 of the [record of wrong passes](wrong-passes.md) each name a sample. On macOS, main's settings count in place of those in a `Clippy.toml`, a `Rustfmt.toml` or a `.ShellCheckRC` of the change, and such a file is listed. A package whose manifest is named `cargo.toml` leaves Lint and Types not run |
| [x] | 55 | The pinned tools install when github.com loses a request | 46 | none | `cargo nextest run -p dod --bins pins` | normal | With the first two requests to github.com lost, mise installs bats at its pinned checksum, which mise 2026.12.22 or later does by itself |
| [x] | 56 | dod sees a script that turns shellcheck's analysis off | 5, 23, 52 | R15 | `cargo nextest run -p dod --test int_shell_language`, `e2e shell`, `e2e exceptions`, `proofs` | normal | Rows 33 and 37 of the [record of wrong passes](wrong-passes.md) each name a sample. A `# shellcheck extended-analysis=` that turns the analysis off or limits it is a silenced check, and one that leaves it on is none. dod reads the keys of a directive as shellcheck does, so a quote hides none of them |
| [x] | 57 | The rule file's check lists what it missed, and two sound texts are no longer refused | 7, 14, 23 | none | `e2e block`, `e2e asked` | normal | Five lines of the [record of the attack](trials/attack.md) each name a sample. A second rule file in the folders of Cline and Windsurf, a command that stands only in an HTML comment and a gone path with a line number are listed. A sound block after a byte order mark is accepted, and so is a full stop after `Test: <name>` |
| [x] | 58 | Coverage counts the lines of a build script, of Rust behind a link and at the end of a `$(...)` whatever hides them | 51 | R3, R4 | `cargo nextest run -p dod --test int_hidden_lines`, `e2e coverage`, `e2e shell_coverage`, `proofs` | normal | Rows 30 to 32 of the [record of wrong passes](wrong-passes.md) each name a sample. A build script that the manifest names by another ending, Rust for Windows behind a link to such a file, and a command over several lines at the end of a `$(...)` of more than one count as untested where no test ran them. Code behind a link that a test ran, and an ordinary `$(first || true)` over several lines, are not refused |
| [x] | 59 | dod counts the lines of a Rust function itself | 4, 23 | R2, R5, R9 | `cargo nextest run -p dod --test int_function_length`, `e2e lint`, `proofs` | normal | Rows 3 and 5 of the [record of wrong passes](wrong-passes.md) each name a sample. A function of 101 lines refuses although a text in it holds `/*`, and so does a closure of 101 lines that no function holds. With 100 lines both pass. What clippy found too stands in the list once, a function that main allows stays allowed, and one that was too long on main is no new one, whoever counted it |
| [x] | 60 | A file that differs only in its line endings is no edit | 23 | R3, R4, R5 | `cargo nextest run -p dod --test int_line_endings`, `e2e coverage`, `e2e lint`, `e2e files`, `e2e exceptions`, `proofs`, and a run in WSL on a Windows test computer | independent | A clone made with `core.autocrlf=true` and read by Linux Git counts no edited file where nothing changed, a real edit in such a file counts whole, no setting of the clone loosens a verdict, and `docs/usage.md` says how to use dod in WSL on a checkout on the Windows drive |
| [x] | 61 | A project on Bitbucket | 25 | R1, R10, R12, R14, R15 | `cargo nextest run -p dod --test int_bitbucket`, `e2e bitbucket`, `proofs`, and one real read of a public project on Bitbucket outside the gate | independent | Against recorded answers: main comes from plain Git with no token and no prompt, a branch behind main refuses, a branch that holds it and What was asked for read as not run and never as a pass, with no answer Proven merge reads as not run and the other checks take main from this computer, the merge rule is listed as not known, an exception may name an issue key there and one that names no issue refuses, a key counts for nothing on GitHub, the hand-over gives a branch behind main its fix, names a not-run rule with no number or command and asks an agent for none, and neither it nor the skill names a `gh` command. R10 stays as it is, as the design says |
| [x] | 62 | Java pins, format, lint, types and function length | 67 | R1, R2, R5, R9 | `cargo nextest run -p dod --test int_java`, `proofs` | independent | The tools of decision 0012 judge a Maven and a Gradle project as piece 4 judges Rust, the team's formatter counts where Spotless pins it and another formatter plugin leaves Format not run, a missing or other version reads as not run, an older finding is listed and a new one refuses, each planted fault has a sample with the real tool, and the gate installs those tools on Linux and macOS |
| [ ] | 63 | Java tests, skips, exceptions and coverage of changed lines | 62 | R1, R2, R3, R4, R7, R9, R13, R15 | `e2e java_layers`, `e2e java_exceptions`, `e2e java_coverage`, `e2e java_kinds`, `proofs` | independent | Each test case is counted and never a total, a retry refuses, a property test tries 256 inputs from dod's seeds, a method that JaCoCo leaves out counts as untested, no setting of the project leaves a failing test out, 94% refuses and 95% passes, the Java version files are read for a release, and a file dod cannot read leaves its rule not run |
| [x] | 64 | Attack Python and Bitbucket, then release them | 60, 61, 67 | none | `cargo nextest run --workspace`, and the release workflow's dry run | independent | Each new rule has its cheat sample, agents on another model have tried to pass a faulty change, every new command and option still refuses a failing sample, the skill covers Python and Bitbucket, the page on what a pass leaves out is current, and the release is out after the owner's yes |
| [ ] | 65 | Try the released dod on Windows for work | 64 | none | `dod report` in a clone of a public Python project on Bitbucket, on a Windows test computer | normal | With the released dod in WSL, on a checkout in WSL and on one on the Windows drive, the report names each planted gap and an unchanged checkout shows no edited file, from a terminal, from a coding agent in VS Code and from a terminal in IntelliJ. dod's documents hold the record and the tested steps for a work computer |
| [x] | 66 | Python pins, format, lint, types and function length | 25 | R1, R2, R5, R9 | `e2e python`, `cargo nextest run -p dod --test int_python`, `proofs` | independent | ruff, Black where the project's own files name it, mypy and dod's count judge a Python project as piece 4 judges Rust, another named formatter leaves Format not run, a missing or other version reads as not run, an older finding is listed and a new one refuses, mypy sees the packages that the project installed, each planted fault has a sample with the real tool, the gate installs those tools on Linux and macOS, and a language now joins in one place |
| [x] | 67 | Python tests, skips, exceptions and coverage of changed lines | 66 | R1, R2, R3, R4, R7, R9, R13, R15 | `cargo nextest run -p dod --test int_python_layers --test int_python_coverage --test int_python_kinds --test int_python_scripts`, `e2e python_exceptions`, `proofs` | independent | pytest's cases are counted with reruns off, a property test tries 256 inputs, no exclusion mark takes a line out, no setting of the project leaves a failing test out, a test that imports the project from outside dod's copy never counts as passed, 94% refuses and 95% passes, and the Python version file is read for a release |
| [ ] | 68 | Go pins, format, lint, types and function length | 63 | R1, R2, R5, R9 | `e2e go`, `proofs` | independent | gofmt, golangci-lint, `go vet` and the compiler judge a Go project as piece 4 judges Rust, each planted fault has a sample with the real tool, and the gate installs those tools |
| [ ] | 69 | Go tests, skips, exceptions and coverage of changed lines | 68 | R1, R2, R3, R4, R7, R9, R13, R15 | `e2e go_layers`, `e2e go_exceptions`, `e2e go_coverage`, `e2e go_kinds`, `proofs` | independent | Each case of `go test -json` is counted, rapid tries 256 inputs from a fixed seed, dod's fuzz inputs run, the lines of a file built for another system count as untested, no setting of the project or of Go leaves a failing test out, and 94% refuses and 95% passes |
| [x] | 70 | dod sees a setting of the build that hides a failing test | 50 | none | `cargo nextest run -p dod --test int_runner_settings` | normal | Row 29 of the [record of wrong passes](wrong-passes.md) names a sample. A setting of the project that has cargo build the tests without the checks of a debug build is listed in every report until it is back: `overflow-checks`, `debug-assertions`, `opt-level` or an inherited release profile in `Cargo.toml` or in cargo's configuration, and a flag of rustc such as `-C overflow-checks=off` |
| [ ] | 71 | Attack Java and Go, then release them | 69 | none | `cargo nextest run --workspace`, and the release workflow's dry run | independent | Each new rule has its cheat sample, agents on another model have tried to pass a faulty change, the skill covers Java and Go, the page on what a pass leaves out is current, and the release is out after the owner's yes |
| [x] | 72 | The usage guide gives a project that pins bats the rule that keeps its install working | 55 | none | `cargo nextest run -p dod --bins pins` | normal | The guide names the mise release that does this in place of the rule. A project that follows the guide installs bats at its pinned checksum with the first two requests to github.com lost |
| [x] | 73 | Files counts a long Rust file under any name that Rust takes it in by | 6, 53, 58 | none | `cargo nextest run -p dod --test int_unread_faults` | normal | Row 34 of the [record of wrong passes](wrong-passes.md) names its sample. A file over 1,000 lines refuses when `#[path]`, a manifest's `path` or `include!` brings it into the build, whatever it is called, also over a link or from another such file. A document or data has no limit, also where it shares its name with such a file |
| [x] | 74 | The comment on a pull request reads clearly, there and in a mail | 16, 24 | none | `cargo nextest run -p dod --bins rpt_5`, `cargo nextest run -p dod --test int_comment_step --test int_two_judges`, `e2e join` | independent | `dod show comment` prints the last report as Markdown: whether the change passed, what to fix, the next step and seven lines that hold each rule once. It reads Passed exactly when the gate passes, and tells each issue. A system with no result is named with the reason that GitHub's record of the run gives. No words of a change become a mention, a link or HTML. A new comment stands there, and is mailed, only when the answer changes between passed, to fix and not finished. dod's own pull request shows one comment for both judges, and names the last release where it alone refuses |
| [x] | 75 | The proof check gives the same verdict in every run on macOS | 44 | none | `cargo nextest run -p dod --test int_plan_check`, `proofs` | normal | Each run of a script in `proofs/cases/` has cargo put the program that it starts in a folder of its own, since cargo on macOS replaces that program at every call. The scripts of the Lean rules, run side by side, end well and answer every case. No two replays share a dod, and a replay starts the dod that cargo built for it. No case, proof or rule changes, and nothing is compiled twice for it |
| [x] | 76 | Files counts a long Shell file under any name that a script reads it by | 6, 53, 73 | none | `cargo nextest run -p dod --test int_unread_faults` | normal | Row 41 of the [record of wrong passes](wrong-passes.md) names its sample. A file over 1,000 lines refuses when `.`, `source` or `load` of bats reads it, whatever it is called, also over a link or from another such file. A document or data has no limit, also where it shares its name with such a file. The record has a row for each other rule that passes over such a file |
| [x] | 77 | A Mac of the owner judges a change to dod before its merge | 22, 24, 74 | R10, R11 | `cargo nextest run -p dod --test int_mac_check --test int_two_judges`, `e2e join`, `proofs`, and dod's own pull request | independent | `scripts/mac-check.sh` runs the gate on a commit of dod's own that holds main's newest one, with a home of its own, four tests at once and four jobs in each build, and sends the result files as a branch, never one that names the computer, the account or a home folder. The gate waits up to five hours for it, refuses a missing, a failed and an old one, and passes a good one. A fork's change gets GitHub's Mac. GitHub's Mac runs every test on main, a release waits for it, and a job that runs no code of dod deletes the results that are done with |
| [x] | 78 | Every rule on Shell judges a file that a script runs under any name | 5, 6, 10, 12, 76 | none | `cargo nextest run -p dod --test int_shell_by_use --test int_unread_faults --test int_hidden_lines` | normal | Rows 42 to 47 of the [record of wrong passes](wrong-passes.md) name their samples. Format, Lint, Honest tests, Coverage and Fixes bring tests judge a file that `.`, `source` or `load` of bats reads, or that a script starts, as in `bash started.txt`, as they judge a `.sh` file, and Files sets its limit on it. A document or data that a script only prints, names or hands on is judged by none of them |
| [x] | 79 | dod drops its workaround for the install of bats | 55, 72 | none | `cargo nextest run -p dod --bins pins` | normal | The gate, the run on main and the Mac check install their tools with mise 2026.12.22, `mise.toml` holds no `url_replacements` rule for bats and the usage guide names that release. With the first two requests to github.com lost, mise installs bats at its pinned checksum |
| [x] | 80 | dod's own files name its first release | 24 | none | `dod release v0.1.0`, `e2e host`, `e2e join`, `e2e report`, `proofs`, and the release workflow's dry run on the pull request | normal | `Cargo.toml` gives the version 0.1.0, the changelog has its entry, and the notes say how to install dod and how to go back. The dry run makes every file of the release and accepts it as `v0.1.0`, and publishes nothing. No test of dod depends on the version that dod has |
| [x] | 81 | Two reports of one commit hold the same checksums of GitHub's answers | 13 | none | `e2e host` | normal | The checksum covers what dod read in an answer, and stays as it is when GitHub adds the time of the last push, a count of downloads or a new comment. It changes with each thing that dod reads. A sample shows both, on recorded answers |
| [x] | 82 | No test of dod asks GitHub | 13, 77 | none | `e2e host`, `e2e lint`, `e2e layers`, `e2e pins`, `e2e files`, `cargo nextest run -p dod --test int_line_endings` | normal | cargo-nextest puts a curl before every other one on the search path of each test, and it fails a test that asks GitHub, however that one starts dod. A sample shows that. A run on the Mac of the owner takes 10 of the 60 requests that GitHub allows in an hour, and no longer 54 |
| [x] | 83 | dod sees a directive that keeps shellcheck from a script of the project | 5, 23, 56 | R15 | `cargo nextest run -p dod --test int_shell_language`, `e2e shell`, `e2e exceptions`, `proofs` | normal | Row 38 of the [record of wrong passes](wrong-passes.md) names its sample. A `# shellcheck source=` such as `source=/dev/null` is a silenced check above a command that reads a script of the project, however the two are written. One that leads shellcheck to that script is none, and neither is one above a script that the project does not have or that only a run names |
| [ ] | 84 | A project can move its code to another layout | 4, 5, 11, 12, 23 | R2, R3, R4 | `cargo nextest run -p dod --test int_another_layout`, `e2e lint`, `e2e shell`, `e2e coverage`, `e2e shell_coverage`, `proofs` | independent | In Rust and in Shell, a change that sets the formatter anew and lays the code out with it passes, also where no test runs the old code and where a file moved too. One with a line of its own in such a file refuses and names that file, a new file has to pass under main's settings as well, and a setting that is loosened for new code refuses. A change that only names the settings which main's code follows passes. `minify` of shfmt is listed as looser. The two samples that refused a change of layout alone each get a line of the change's own and still refuse: `r2_code_that_only_the_changes_own_rustfmt_settings_pass_refuses`, and `r2_a_script_that_moved_is_still_judged_by_mains_settings` for a script that moves away from its settings. `docs/usage.md` says how a project moves its layout |
| [x] | 85 | Two runs on one commit of dod count the same lines of dod | 10, 11, 82 | none | `cargo nextest run -p dod --test int_hidden_lines`, `cargo nextest run -p dod --test int_bitbucket`, `cargo nextest run -p dod --bins bash_trace`, `e2e exceptions` | normal | The number of dod's own lines that ran is the same in each run on one system, also on a busy computer. Fifteen of them handle a second run of the unit tests that reaches its time limit. Only a busy computer reached them, by chance, and now a test that counts reaches them each time. No line of dod waits any longer for a variable that only some computers set, for an older Bash, or for a computer slow enough to see the working line drawn again |
| [x] | 89 | A layer runs the tests of each Cargo workspace | 8, 11, 16 | R2, R3, R13 | `cargo nextest run -p dod --test int_workspaces`, `e2e layers`, `e2e after_merge`, `e2e coverage`, `cargo nextest run -p dod --bins rpt_5`, `proofs` | normal | A layer may have a row for each command. Each needs a test that ran, one that fails refuses, and a changed line counts as tested when a test of any of them ran it. A row of main's that the change takes out refuses unless another command runs its tests. Two rows alike, or rows of one layer that say different things under Runs, refuse in the first stage |
| [x] | 90 | Attack Python and Bitbucket, and refuse what passed | 60, 61, 67 | none | `cargo nextest run -p dod --test int_python_layers --test int_python_coverage --test int_python_kinds --test int_python_scripts`, `e2e python_exceptions`, `e2e python`, `e2e bitbucket`, `proofs` | independent | Rows 49 to 76 of the [record of wrong passes](wrong-passes.md) name their samples, a sound project whose tests are written in a near way still passes, and the page on what a pass leaves out and the skill say what stays open. The release of these stays with piece 64 |
| [x] | 91 | Tests catch three planted faults in how dod judges Python | 90 | none | `cargo nextest run -p dod --test int_python_layers --test int_python_coverage`, `e2e python` | normal | The [record of the attack on Python](trials/python-and-bitbucket.md#the-three-since-then) names three planted faults that dod's tests missed and that could change what dod says of a change. Each was planted again, and the record names the test that failed on it. dod's own code stays the same |
| [x] | 92 | Number the Python and Bitbucket release 0.1.1 | 90 | none | `e2e release`, and the release workflow's dry run | normal | The program, the changelog and the release notes name 0.1.1, and the release workflow's dry run passes the release of that number. The release stays with piece 64 |
| [x] | 93 | A newer push ends the older gate run of a change to dod | 77 | R11 | `cargo nextest run -p dod --test int_gate_run`, `proofs`, and two pushes to dod's own pull request | normal | The run of the older commit ends within a minute of a newer push, also while it waits for the Mac of the owner, and the gate of the newer commit starts. The required check is a job of its own that runs in a cancelled run too. It passes only when every job before it passed, and a test tries each way in which those can end |
| [x] | 94 | The block says which tests count for coverage | 7, 11 | none | `e2e block` | normal | The Coverage line that `dod block` prints names the unit, integration and property tests, and [the release page](releasing.md#what-a-release-needs) lists what a release needs |
| [x] | 95 | A busy computer fails no gate at the second run of the unit tests | 10, 85 | none | `cargo nextest run -p dod --test int_hidden_lines`, `e2e exceptions`, `e2e layers`, `e2e show` | normal | The limit of that run grows with the time that cargo-nextest takes to start, measured right before it. A sample whose cargo-nextest starts 12 seconds late is judged as any other, and a test that never ends is still stopped and listed. No sample fails because its tests take a second longer than they ask for |
| [x] | 96 | A change to dod's documents alone merges without the owner's Mac | 77, 93 | R10, R11 | `cargo nextest run -p dod --test int_mac_check --test int_two_judges --test int_gate_run`, `e2e join`, `proofs`, and after the merge a pull request of dod's own with documents alone | independent | dod's gate passes a change of documents alone, as [decision 0017](decisions/0017-documents-alone.md) names them, once both judges passed it on Linux, and its comment says that Linux alone judged it. Every other change still waits for the Mac: one with any other file beside its documents, a file that moves into or out of `docs/`, a link, a result that leaves lines to `dod join`, and a commit that cannot be compared with main's newest. A refusal on Linux still refuses, and a fork's change gets GitHub's Mac. The spec of R11 holds such changes, and a setting that leaves the Mac out for any change breaks it. `docs/releasing.md` and `docs/design/checks.md` say so |

Before piece 22, one pull request that is no piece formats `scripts/plan-first.sh` and `scripts/proofs.sh` as shfmt writes them.
dod judges the format of a whole project, and shfmt would change both today.
It changes those two files alone, because the check refuses a change to itself beside any other file, and it marks no row.
Their behavior stays the same, and they then differ in layout from the copies in the skill they came from.

Piece 26 changes roj in pull requests of roj's own, and piece 42 changes PraiseLineup in the same way.
dod's pull request for each holds the record.
Before dod judges roj or PraiseLineup, that project switches its two plan check scripts in the same way as dod: tests of them first, then the short scripts that fetch the skill's ([decision 0011](decisions/0011-fetch-the-plan-check.md)).
Its copies would otherwise meet the same clash at their next update.
Piece 29 changes nothing in the other person's project and posts nothing there.
The pull requests of pieces 25, 26, 29, 42 and 65 hold documents alone, because what they show exists only after a release or a merge.
Pieces 60 to 69 and 71 are work support. None is part of the first version. Piece 60 is built already.
Piece 65 changes nothing in the public project it tries and posts nothing there.
A fault found on the way is a new piece here. When its fix changes no rule, the row and the fix go in one pull request; otherwise the row comes first, with documents alone.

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
  p22 --> p44[44 Plan check tests] --> p75[75 Proof check on macOS]
  p22 --> p47[47 Shared builds]
  p20 --> p22
  p22 --> p23[23 Attack] --> p24[24 Release workflow] --> p25[25 First release] --> p26[26 roj pilot]
  p23 --> p48[48 Hidden skips and marks]
  p10 --> p48
  p23 --> p49[49 Missed faults]
  p23 --> p50[50 Runner settings]
  p8 --> p50
  p23 --> p51[51 Hidden lines]
  p11 --> p51
  p12 --> p51
  p16 --> p51
  p23 --> p52[52 Shell language]
  p5 --> p52
  p10 --> p52
  p51 --> p58[58 More hidden lines]
  p53 --> p73[73 Files taken in]
  p58 --> p73
  p6 --> p73
  p73 --> p76[76 Files a script reads]
  p53 --> p76
  p6 --> p76
  p76 --> p78[78 Shell under any name]
  p5 --> p78
  p6 --> p78
  p10 --> p78
  p12 --> p78
  p23 --> p53[53 Unread faults]
  p4 --> p53
  p6 --> p53
  p15 --> p53
  p23 --> p60[60 Line endings]
  p50 --> p70[70 Build settings]
  p5 --> p56[56 Shell analysis]
  p23 --> p56
  p52 --> p56
  p23 --> p54[54 Spelled names]
  p4 --> p54
  p5 --> p54
  p23 --> p59[59 Rust function length]
  p4 --> p59
  p23 --> p84[84 Another layout]
  p5 --> p84
  p12 --> p84
  p16 --> p74[74 Readable comment]
  p24 --> p74
  p74 --> p77[77 The owner's Mac] --> p93[93 Older gate run]
  p11 --> p94[94 Coverage words]
  p93 --> p96[96 Documents without the Mac]
  p24 --> p80[80 Release files] --> p25
  p13 --> p81[81 Checksums of answers] --> p25
  p13 --> p82[82 Tests off GitHub]
  p77 --> p82
  p5 --> p83[83 Shell sources]
  p23 --> p83
  p56 --> p83
  p25 --> p29[29 Someone else's project]
  p9 --> p38[38 Issue list]
  p11 --> p39[39 End-to-end tests' own lines]
  p12 --> p39
  p17 --> p39 --> p22
  p18 --> p40[40 Fuzz, smoke, contract tests' own lines]
  p39 --> p40 --> p22
  p26 --> p30[30 Swift static] --> p31[31 Swift layers]
  p8 --> p31
  p31 --> p32[32 Swift exceptions]
  p31 --> p33[33 Swift coverage]
  p31 --> p34[34 Swift other tests]
  p10 --> p32
  p11 --> p33
  p17 --> p34
  p18 --> p34
  p26 --> p35[35 Proof and guard] --> p36[36 Private projects]
  p13 --> p36
  p17 --> p36
  p32 --> p37[37 Attack and release]
  p33 --> p37
  p34 --> p37
  p36 --> p37 --> p42[42 PraiseLineup pilot]
  p25 --> p61[61 Bitbucket]
  p25 --> p66[66 Python static] --> p67[67 Python tests] --> p64[64 Python release] --> p65[65 Windows trial]
  p60 --> p64
  p61 --> p64
  p60 --> p90[90 Attack on Python and Bitbucket]
  p61 --> p90
  p67 --> p90 --> p91[91 Missed faults in Python]
  p67 --> p62[62 Java static] --> p63[63 Java tests] --> p68[68 Go static] --> p69[69 Go tests] --> p71[71 Java and Go release]
```

## Where each requirement is built

| Requirements | Pieces |
|---|---|
| RUN-1 | 1, 3, 15, 61 |
| RUN-2 | 1, 3 |
| RUN-3 | 3, 16, 25, 81, 85, 96 |
| RUN-4 | 1, 2, 13, 14, 17, 36, 38 |
| RUN-5 | 1, 2 |
| RUN-6 | 2, 30 |
| RUN-7 | 8 |
| RUN-8 | 1, 23 |
| SET-1 | 13 |
| SET-2 | 2, 30, 62, 66, 68 |
| SET-3, SET-4 | 4, 5, 6, 10, 30, 50, 54, 59, 62, 66, 68, 70, 84 |
| SET-5 | 7, 57 |
| SET-6 | 8, 9, 17, 31, 34, 36, 50, 63, 67, 69 |
| SET-7 | 18, 34, 63, 67, 69 |
| CHG-1 | 4, 5, 6, 10, 30, 32, 53, 59, 62, 63, 66, 67, 68, 69, 73, 76, 78, 84 |
| CHG-2 | 11, 12, 16, 33, 34, 39, 40, 51, 58, 60, 63, 67, 69, 78, 84 |
| CHG-3 | 11, 12, 16, 33, 51, 58, 63, 67, 69, 78 |
| CHG-4, CHG-5, CHG-7 | 10, 32, 48, 52, 56, 61, 63, 67, 69, 78, 83 |
| CHG-6 | 14, 57, 61 |
| MRG-1, MRG-2 | 16, 22 |
| MRG-3 | 13, 36 |
| MRG-4, MRG-5 | 35 |
| MRG-6 | 36 |
| REL-1 | 15, 24, 53, 63, 67, 80 |
| RPT-1, RPT-8 | 3, 38, then each rule's piece, finished at 18 |
| RPT-4 | 3, 15 |
| RPT-6 | 3 |
| RPT-7 | 3, 4 |
| RPT-2 | 19, 37, 61 |
| RPT-3 | 19, 37 |
| RPT-5 | 3, 16, 74, 77, 96 |
| RPT-9 | 3, 23, 36, 37, 64, 71 |
| SKL-1 | 20, 37, 61, 64, 71 |
| SKL-2 to SKL-4 | 20, 37, 64, 71 |
| OPN-1 | 29 |
| OPN-2 | 22, 24, 25 |
| OPN-3 | 7 |
| TST-1, TST-2 | 1, then every piece |
| TST-3 | Every piece, checked whole in 23, 37, 64 and 71 |
| TST-4, TST-5, TST-6 | 23 and 37, then before each release |
| TST-7 | 1, then every piece that names a rule |
| WRK-1 | 62, 63, 66, 67, 68, 69, checked whole in 64 and 71 |
| WRK-2, WRK-3 | 62, 66, 68 |
| WRK-4, WRK-5 | 61 |
| WRK-6 | 60, 65 |
| WRK-7 | 65 |

## Milestones

| Milestone | For | Reached when |
|---|---|---|
| Alpha | The owner, on dod itself | Piece 22 is done: dod's own gate holds its main |
| Beta | The owner, on roj | Pieces 25 and 26 are done |
| Swift and private projects | The owner, on PraiseLineup | Pieces 30 to 37 and 42 are done. No part of the first version |
| Work support | The owner, on their work projects | Pieces 60 to 69 and 71 are done. No part of the first version |
| 1.0, the first version | Anyone | Every condition of section 7 of the [requirements](PRD.md) holds: each requirement of the first version has its proof linked, 30 real changes in a row got a right verdict, the roj pilot has no gap left and the owner says so |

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
| Allow the release that holds Swift and private projects to be published | Piece 37 |
| Give dod a token that can only read PraiseLineup | Piece 42 |
| Allow the guard in PraiseLineup's push hook, and the planted fault | Piece 42 |
| Allow the release that holds Python and Bitbucket to be published | Piece 64 |
| Ask at work whether dod, its tools and WSL may be used there | Before a work computer gets the steps of piece 65 |
| Allow the release that holds Java and Go to be published | Piece 71 |

## Cut first

Every requirement of section 6 is part of the first version but MRG-4 to MRG-6, which join with Swift and private projects, and WRK-1 to WRK-7, which are work support. None is marked.
These two come from the design alone, and cutting one changes the design in a pull request with documents alone.

- ~ The comment on the pull request that dod keeps up to date. The page of the run holds the whole report.
- ~ Binaries for systems that neither dod nor roj runs on. The design lists four.
