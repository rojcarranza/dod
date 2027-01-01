# dod: design

Status: approved 2026-12-25

This document says how dod delivers what [PRD.md](PRD.md) asks.
Each check is in [design/checks.md](design/checks.md), and each point the PRD left to the design is answered in [design/open-points.md](design/open-points.md).
The decisions and what they give up are in [decisions/](decisions/).
The [build plan](BUILD-PLAN.md) marks what is built so far.

## 1. Context and scope

```mermaid
flowchart LR
  owner([Project owner]) -->|approves and merges| host[GitHub]
  agent([Coding agent]) -->|dod check| dod[dod]
  dod -->|reads tracked files| repo[(Project repository)]
  dod -->|runs| tools[Pinned tools]
  dod -->|reads merge rule, issues, releases, later runs| host
  host -->|runs dod on each system| dod
  mise[mise] -->|installs| tools
```

dod reads and reports.
It changes no file of the project, commits nothing and pushes nothing.
It writes to a temporary folder that it removes, and keeps the last report in the user's cache folder.
In a private project it also stores the proof of a passed check in Git's common folder of the clone, where no file is tracked.
The tools it runs keep caches of their own, such as the packages cargo fetches.

## 2. Goals and non-goals

The goals and the limits are those of the [PRD](PRD.md), sections 4 and 6.
The design adds three:

- One program file to install, with no runtime beside it.
- Every verdict comes from pure functions over gathered facts, so that the rules can be proved.
- A fact dod could not gather is a value of its own, and never an empty one.

## 3. Constraints

- macOS and Linux, and Windows through WSL, which is Linux to dod. Rust, Shell, Swift, Java, Python and Go projects, and a Swift project that needs Xcode on macOS alone. GitHub as the host, and Bitbucket as a second one, read with plain Git.
- No model and no question. dod judges with no typed input, and reads keys only once the verdict is there, to move through the list of issues.
- Existing tools do the checking.
- Every system a project names must give its own pass.

## 4. Solution in short

1. **Gather, then judge.** One part of dod runs tools, reads files and asks the host, and turns all of it into facts. A second part turns facts into results and a verdict, and touches nothing outside its arguments.
2. **Two sides.** Where settings or findings are compared, dod works on two exports: the change, and main's newest commit that the change holds.
3. **One command is the gate.** `dod check` runs on an agent's computer and on the host. On the host, `dod join` then answers once for every system. A private project has no run on the host: `dod check` stores a proof, and `dod guard` holds each push to it. A work project on Bitbucket has no gate yet, and starts with `dod report`.
4. **dod owns the standard.** One release of dod is one version of the standard: the program, the rules' words, the block for the rule file and the skill.

## 5. Building blocks

```mermaid
flowchart TB
  subgraph dod[dod, one program]
    cli[Commands]
    gather[Gather: files, settings, tool runs, host answers]
    judge[Judge: results, coverage, exceptions, verdict]
    render[Report and hand-over]
  end
  cli --> gather --> judge --> render
  gather --> adapters[Language adapters: Rust, Shell, Swift, Java, Python, Go]
  adapters --> tools[Pinned tools]
  gather --> host[GitHub API, or plain Git for another host]
  standard[The standard's words and block] --> render
```

| Block | What it does |
|---|---|
| Commands | `check` is the gate. `report` prints without refusing. `show` opens a part of the last report, and judges nothing. `guard` reads what Git gives a push hook and the stored proofs, and judges nothing anew. `join` answers for all systems. `release` checks a tag. `block` prints the standard's block. `prop` runs one test command on many generated inputs. |
| Gather | Reads tracked files, both sides' settings and the pins. Runs each tool and keeps its output and its log. Asks the host. |
| Language adapters | One for each language: which files are its code, which tools check it, how to read their output, and which lines hold executable code. |
| Judge | Pure functions. It alone decides pass, fail, does not apply, not run or stated, and the verdict. |
| Report and hand-over | Text and a list to move through for a person, JSON for a machine, and ordered fixes for an agent. |

dod is written in Rust, as [decision 0001](decisions/0001-rust.md) records.
A language joins as an adapter inside the program.
The Swift adapter runs Apple's and SwiftLint's tools, as [decision 0009](decisions/0009-swift-tools.md) records.
The Java, Python and Go adapters run the tools of [decision 0012](decisions/0012-work-languages.md).
A language joins in one place: the code that is shared names no language of its own.
A plug-in, after the first version, is a program of its own that reads and writes JSON.

### 5.1 Code structure

A plan. Build piece 1 creates it.
It starts from Cargo's workspace layout.

```text
dod/
  crates/
    core/       the judging functions, with no input or output
    dod/        commands, gathering, adapters, report
  standard/     the rules' words, the block for a rule file and the gate's workflow
  skill/        the /dod skill
  samples/      small projects, each with one planted fault or none
  proofs/       the rules of section 10.1 in Lean and TLA+
  scripts/      the planning, proof and name checks
  docs/         the planning documents
```

| Folder | Building block | Rule its code keeps |
|---|---|---|
| `crates/core/` | Judge | R1 to R9 and R13 to R16: it reads no file, clock, environment or network |
| `crates/dod/` | Commands, gather, adapters, report | R10 to R12 and R17 |
| `standard/` | The standard's words | A release holds the words that match its program |
| `skill/` | The skill | Its rules, commands and never list are dod's own (SKL-1) |

Structure decision: two crates, so that the compiler keeps the judging code free of input and output, and the Lean cases call it directly.
One crate was rejected, because nothing would then keep a verdict from reading the clock or a file.
A crate for each language was rejected while there are few languages.

## 6. Main flows

### One change, on one computer

```mermaid
sequenceDiagram
  participant A as Agent
  participant D as dod
  participant H as GitHub
  participant T as Tools
  A->>D: dod check
  D->>H: newest release, merge rule, issue
  D->>D: check pins, export the change and main
  D->>T: stage 1: format, lint, types, limits, secrets
  D->>T: stage 2: unit and component tests
  D->>T: stage 3: integration and property tests
  D->>T: stage 4: end-to-end tests and models, where they run in the gate, and fuzz, smoke and contract tests
  D->>D: judge coverage, exceptions and every rule
  D-->>A: report, ordered fixes, exit code
```

A stage that fails is finished, and all its faults are listed.
The later stages then read as not run.
Exit code 0 is a pass, 1 a refusal and 2 a run that could not judge.

### The gate on the host, for several systems

```mermaid
sequenceDiagram
  participant P as Pull request
  participant L as Job on Linux
  participant M as Job on macOS
  participant J as Joining job
  P->>L: the head commit
  P->>M: the head commit
  L-->>J: result file for this commit
  M-->>J: result file for this commit
  J->>J: dod join: one result for each named system
  J-->>P: the one required check
```

`dod join` passes only with a passing result file from each system the rule file names, on main or in the change, on the head commit.
A missing, skipped or cancelled job is a refusal (R11).
The joining job always runs, because GitHub counts a skipped job as a success.
With several systems, each job leaves coverage unjudged and writes the executable and hit lines into its result file. `dod join` judges coverage once, over all of them.
On a computer, such a project's coverage is listed and not refused, the one difference MRG-1 allows.
A private project has no host run, so there a named system that did not run reads as not run, and no passing proof is stored. Such a project names one system for now.
A project with one system runs the same job, with one result file.

### The gate of dod itself, with a Mac of its owner

GitHub gives a project few Macs at once, so a change to dod waits for one longer than its check takes.
The change of a fork still gets GitHub's Mac. A branch of dod itself gets its result from a Mac of the owner ([decision 0015](decisions/0015-the-owners-mac-before-a-merge.md)).

```mermaid
sequenceDiagram
  participant P as Pull request
  participant L as Job on Linux
  participant O as Mac of the owner
  participant B as Branch mac-result/commit
  participant J as Joining job
  participant C as Required check
  participant G as GitHub's Mac
  P->>L: the head commit
  O->>O: scripts/mac-check.sh on that commit
  O->>B: result file for this commit
  L-->>J: result file for this commit
  J->>B: ask for up to five hours
  B-->>J: result file, or none
  J-->>C: how it ended
  C-->>P: a pass only when every job before it passed
  P->>G: the commit on main, after the merge
  G-->>G: the first stage and every test, which a release waits for
```

- **What holds.** `dod join` reads the Mac's file as any other. So a file that is missing, of another commit, beside an older main or not a pass refuses (R11).
- **What ends the wait.** A newer push cancels the older run, and the joining job with it. The required check is a job of its own, which runs all the same and then fails, because GitHub counts a skipped job as a success (R11).
- **Which change does not wait.** One of dod's own branches that touches documents alone. Both judges have to pass it on Linux, and GitHub's Mac tests it on main like any other commit. [Decision 0017](decisions/0017-documents-alone.md) says which files count, and piece 96 of the [build plan](BUILD-PLAN.md) builds it. Until then such a change waits too.
- **What the script runs.** Only a commit on a branch of dod that holds main's newest one. It has a home of its own and none of the owner's variables, but no sandbox. At most four tests run at once, and each build runs at most four jobs.
- **What it sends.** The result files alone, as a branch that everyone can read. It sends nothing that names the computer, the account or a home folder.
- **What becomes of the branches.** A job that checks out nothing deletes those of merged changes and of older commits, on each push to main.

### Fixing

```mermaid
flowchart LR
  check[dod check] --> old{dod older than the newest release?}
  old -->|yes| update[Refuse: update dod first]
  old -->|no or unknown| report[Report and hand-over]
  report --> gaps{Gaps?}
  gaps -->|yes| fix[The agent fixes one] --> check
  gaps -->|no| pr[Pull request]
```

With no network the newest release is unknown, and Proven merge reads as not run.
The report says so, and lists no change to the standard's block, so that an old dod never asks an agent to write it back (R12).

### A push in a private project

```mermaid
sequenceDiagram
  participant A as Agent
  participant D as dod
  participant P as Proofs in the clone
  participant G as Git
  participant H as GitHub
  A->>D: dod check, on a commit with no uncommitted changes
  D->>P: store the proof of that commit, if the gate passed
  A->>G: git push
  G->>D: the pre-push hook runs dod guard
  D->>P: is there a proof of each pushed branch's newest commit?
  D-->>G: let it through, or refuse
  G->>H: the push, when the guard let it through
  Note over D,H: a later run lists each commit on main that no proof holds
```

### A project on Bitbucket

```mermaid
sequenceDiagram
  participant A as Agent
  participant D as dod
  participant G as Git
  participant B as Bitbucket
  participant H as GitHub
  A->>D: dod report
  D->>G: git ls-remote --symref origin HEAD
  G->>B: ask for main, with the user's own sign-in
  B-->>D: main's name and newest commit
  D->>H: dod's own newest release
  D-->>A: report, which refuses nothing
```

The merge rule is listed as not known.
Proven merge refuses a branch that lacks main's newest commit, and else reads as not run.
What was asked for reads as not run.
With no answer from the host, Proven merge reads as not run, and the other checks take main from this computer.
The hand-over lists a not-run reading of either as not read on this host, with no fix, so fixing and checking again still comes to an end (R12).
The refusal of a branch that lacks main's newest commit states its fix, which is to take in main.
The hand-over and the skill name no `gh` command for such a project.
Any other host that is not GitHub is read the same way, and none was tried. Neither was a Data Center server.
[Decision 0013](decisions/0013-bitbucket.md) records why.

## 7. Data and interfaces

### What a project writes

Everything a project writes for dod is in its tracked files.
In a private project dod also reads the clone's push hook and stored proofs, which Git does not track.
The rule file, `AGENTS.md`, holds the standard's block between two markers, and one table that names the six layers, and the three kinds of test beside them that the project needs:

```markdown
<!-- dod:standard start -->
...the standard's words, printed by `dod block`...
<!-- dod:standard end -->

## Test layers

Systems: linux, macos

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `cargo nextest run --lib --bins` | gate |
| integration | `cargo nextest run --test 'int_*'` | gate |
| property | `cargo nextest run --test 'prop_*'` | gate |
| end-to-end | `cargo nextest run --test 'e2e_*'` | gate |
| model | `tlc models` | after merge: models.yml |
| fuzz | `cargo nextest run --test 'fuzz_*'` | gate |
| smoke | `cargo nextest run --test 'smoke_*'` | gate |
| contract | `cargo semver-checks` | gate |
| contract | `cargo nextest run --test 'contract_*'` | gate |
```

A test layer's command starts with a runner dod knows: `cargo nextest`, `cargo semver-checks`, `bats`, `tlc`, `dod prop`, `swift test`, `xcodebuild`, `swift package diagnose-api-breaking-changes`, `mvn`, `gradle`, `pytest` or `go test`.
A layer has a row for each command it names, since cargo-nextest runs the tests of one Cargo workspace at a time.
dod judges each command as it would the layer's only one, and the layer passes when all of them do.
A wrapper script such as `mvnw` is no runner, because it downloads one.
Those report how many tests ran or what they compared, so dod never takes a command's exit code as proof that a test ran.
A Swift project may name one command that goes before `xcodebuild`, to pick its simulator.

### The stored proof

Only a private project has proofs.
They live in `dod/` in Git's common folder of the clone, one for each commit, so linked working copies share them and no tracked file changes.
A proof holds:

| Field | What it is |
|---|---|
| Commit and tree | What was judged. The tree finds it again after a squashed merge |
| Main commit | The commit of main it was judged against |
| dod's version | The version of the standard it passed |
| Results | Each check and its result |
| Logs | The checksum of each log |

`dod check` stores one only when the gate passed and the commit has no uncommitted change.
A rule that does not apply, and a stated line, do not hold the gate, so they hold no proof back.
It writes the file whole or not at all, so a run that stops half way leaves no proof.
A layer that runs after the merge stores a proof of its own, for the commit it ran.
[Checks](design/checks.md#the-push-guard) says how `dod guard` reads them.

### The report

One run gives one JSON file and one text report from the same data.
The JSON holds the commit, the main commit, dod's version, the system, whether the run judged every stage or the first alone, and for each check its rule, its test layer where it has one, tool, tool version, result, passed and failed counts, start, duration, log, the log's checksum, what it lists and each older finding.
It also holds the checksum of what dod read in each answer of the host and of the text of each GitHub issue that the change names, and each issue to fix once: its number, the rules it keeps from being met, its place, the tool's words, the code it quotes, the cause and the fix.
In a report of `dod join`, an issue also names the systems that gave it, or the one system that gave no result and why.

An issue to fix is a single thing, such as one finding, one file to format or one failed test.
The verdict reads not done exactly when there is an issue, a rule that waits for another or, on a host that is not GitHub, a rule that this host cannot answer.
Such a rule is named with no number and no command that would show it done.
A bounded check in [issues.rs](../crates/dod/src/issues.rs) holds dod to that, and to numbers that each open the issue that carries them.

How the text looks depends on where it goes:

- **On a terminal,** the issues open as a full-screen list that the arrow keys move through. It leaves a numbered list behind, grouped by rule, cut at the window's width and with at most ten of each rule. While dod works, one line names the check that runs.
- **Anywhere else,** such as a pipe, a log or a host job, the whole report prints, with every issue opened and nothing cut or colored.

A coding agent gets the hand-over, `dod show handover`: each issue in the order to fix it, with the command that no longer lists it once it is done, then the rules no program checks and what an agent never does.
It is made from the last report and judges nothing. [design/checks.md](design/checks.md#the-hand-over) says how it picks the order and the commands.

dod keeps the last report of each working copy for `dod show`, in the user's cache folder and never in the project.
Only the user can read that file, and it holds no secret, as the JSON holds none.
Two reports of one commit with the same answers differ only in times, system and logs.

On a pull request a person reads the comment, `dod show comment`: Markdown for the host's page and for the mail that the host sends of it.
It says whether the change passed, what to fix, the next step, and each rule once in seven lines. It too is made from the last report and judges nothing.
It reads Passed exactly when the gate passes, and each issue is listed, counted as left or named as a system with no result. A bounded check in [comment/tests.rs](../crates/dod/src/comment/tests.rs) holds dod to that.
[design/checks.md](design/checks.md#the-comment) says how it is written.

On the host, the workflow puts the comment and the whole text report on the page of the run, and keeps one comment on the pull request where its token allows.
dod itself posts nothing.

## 8. Deployment

A release of dod is a tag, one binary for each of macOS and Linux on each of x86-64 and ARM, their checksums, and the skill.
A project installs dod and every other tool with mise, from `mise.toml` and `mise.lock`.
On Windows, mise and dod are installed inside WSL, and dod is the Linux program ([decision 0014](decisions/0014-report-first-and-wsl.md)).
The host job installs the newest release of dod, which is the one tool a project does not hold at a version, because every project answers to the latest standard.
From the first release on, dod's last release and the change's own build both judge each change to dod.
[Release dod](releasing.md) says how a release is made and how the two judge.

## 9. Security, privacy, accessibility and languages

- **Untrusted changes.** The gate runs a project's own tests, so it runs the change's code. The workflow gives the gate jobs a read-only token and no secret. The job that comments runs no code of the change.
- **The owner's Mac.** Whoever can push to dod can also write a result by hand, and no program can tell it from a real one. So GitHub's Mac runs every test again on main, and a release is published only from a commit that passed there. The change's code runs under the owner's account, so the script never takes a fork's commit.
- **Settings in a change.** A change cannot loosen its own verdict, because main's settings are applied too (R2). A file that the change only lays out anew holds no code of its own, so the change's formatter settings alone judge that layout. [design/checks.md](design/checks.md#settings) says how for each setting.
- **The host job.** It runs the workflow file of the change. A change can therefore replace the gate's steps and keep the check's name, and dod cannot stop that from inside the run. dod lists a changed gate workflow in the report, and the project's owner reads that difference before merging.
- **Secrets.** The scanner's findings are reported with file and line, never with the secret.
- **The push guard.** A stored proof is a file on the computer, which whoever runs dod can write by hand or skip by turning the hook off. [What a pass leaves out](pass-leaves-out.md#a-private-project) lists these ways round.
- **Network.** dod only reads from the host: main's newest commit, the merge rule, an issue, the newest release and the runs of a layer that runs after the merge. A private project needs a token for this, and without one those checks read as not run. It asks GitHub through `curl` ([decision 0008](decisions/0008-curl-asks-the-host.md)), and sends no project content. For another host it asks for main alone, through `git ls-remote` with the user's own Git sign-in. Cargo asks the registries a project names for a package that the computer does not hold yet, and Maven, Gradle and Go do the same.
- **Accessibility.** The report is plain text, and no result is shown by color alone. The full-screen list opens only on a terminal, and `dod show` gives the same words without it. dod uses no color with `NO_COLOR` set or on a terminal called `dumb`.
- **Languages of the text.** English.

## 10. Tests and proofs

dod has the six layers it asks of others: static checks, unit, integration, end-to-end, property and model.
The samples of TST-1 to TST-3 are the end-to-end layer: each is a throwaway Git repository with a main and a branch, and names the rule and result it expects.
`scripts/proofs.sh` runs the proofs of the rules below on each pull request.

### 10.1 Rules to prove

| Rule | In plain words | Tool |
|---|---|---|
| R1 | The gate never passes while one of its checks failed or did not run. | Lean |
| R2 | A change is never judged more loosely than main's settings or its own would judge it. One exception: where a file is exactly what the pinned formatter makes of main's under the change's settings, those settings alone judge its layout. | Lean |
| R3 | A changed line of code that no run reached counts as untested, even when it is marked or left out of the build. | Lean |
| R4 | A change passes coverage only when at least 95% of its changed lines of code ran. | Lean |
| R5 | A change's finding counts as old only when it pairs one to one with a finding on main of the same check, file and line text. | Lean |
| R6 | The report says done exactly when every rule that applies was met by a check that ran, and never by a stated line alone. | Lean |
| R7 | A skip or silenced check refuses once its end date is before the date of the main commit judged against, whatever day dod runs. | Lean |
| R8 | A broken marker around the standard's block never lets the gate pass. | Lean |
| R9 | A rule is set aside only when the condition it names holds on the tracked files or on the change. | Lean |
| R10 | While GitHub requires the gate's check and a branch that holds all of main, no change the gate refused, or that lacks part of main, reaches main. | TLA+ |
| R11 | The one required check passes only when every named system ran the gate on that commit and passed. One exception: in dod's own gate, a change that touches documents alone needs no result of the owner's Mac. | TLA+ |
| R12 | An old or offline dod never keeps fixing and checking again from coming to an end. | TLA+ |
| R13 | A test layer with no command, or in which no test ran and passed, always fails. | Lean |
| R14 | What was asked for passes only when every acceptance line of the change's issue names a test that ran and passed. | Lean |
| R15 | A skip or silenced check that main lacks refuses when it names no issue or no end date. | Lean |
| R16 | The guard lets a push through only when the newest commit of each branch it sends has a stored proof of a passed check for that very commit, and a proof it cannot read or that is partial refuses. | Lean |
| R17 | With several working copies and checks at once, no order of commits, checks and pushes through the guard lets out a branch whose newest commit no check passed. | TLA+ |

R1 to R9 and R13 to R16 are to be proved in Lean on copies of the functions in `crates/core/`, and tied to the shipped program by the same cases run through both, which cannot show that they agree on every input.
R10 to R12 and R17 are checked on the specs in [../proofs/tla/](../proofs/tla/), at the sizes their configs set.
Each is tied to the program by a replay of the order its broken setup finds:

- R10: refuse a branch that lacks part of main, and a change that main's settings refuse. In dod's own gate, refuse a change that only dod's last release refuses.
- R11: refuse in `dod join` a system with no passing result for the commit. In dod's own gate, fail the required check in a cancelled run.
- R12: refuse to judge when it is older than the newest release, and list no block change when it cannot learn it. In dod's own gate, let only the change's own build ask for a block. On another host, ask for nothing about a rule that stays not run there.
- R17: refuse in `dod guard` a branch whose newest commit no check passed.

R10 also rests on two settings of GitHub's merge rule, the required check and the up-to-date branch, which dod can read and cannot set.
Its replay shows what dod answers, not what GitHub then does.
R10 holds while GitHub requires both, so it claims nothing for a project on another host, such as Bitbucket.
dod's side of its replay is the same there: a branch that lacks part of main is refused.

## 11. Rollout and rollback

1. dod passes its own standard, and its own merge rule refuses a planted fault (OPN-2).
2. roj is the first pilot, with its own merge rule and a planted fault.
3. Swift and private projects start once that pilot has begun, and PraiseLineup is their pilot, with its push guard and a planted fault.
4. The first version is done as section 7 of the PRD says, which Swift, private projects and work support are no part of.
5. Work support starts after the first release. Its first release holds Python and Bitbucket, and is tried on a Windows test computer before the work computer. Java and Go follow.

A release that gives wrong verdicts is mended by a newer release, since every project takes the newest.
Deleting the bad release on GitHub makes the one before it the newest again.

## 12. Alternatives considered

| Instead of | Rejected | Because |
|---|---|---|
| One program | A set of scripts and a skill | The same verdict twice, and "not run", need one program (PRD section 1) |
| Rust | Python | dod would need a pinned interpreter, and a third language in its first version |
| Two exports of the tree | A list of old findings kept in the project | dod keeps nothing in a project, and a list goes stale |
| A joining job | A required check for each system | A project would change its merge rule each time it adds a system, and coverage could not be joined |
| Asking the host for the newest release | A version named in each project | The owner chose the latest version for every project |
| A stored proof and a push guard for a private project | GitHub's own merge rule, which a paid plan gives a private repository | The owner chose the proof and guard ([decision 0010](decisions/0010-private-proof.md)). The plan can be bought later without undoing them |
| Plain Git for Bitbucket | An adapter for each of Bitbucket's APIs | Each needs a token, and what stops a merge there depends on the plan ([decision 0013](decisions/0013-bitbucket.md)) |
| dod in WSL on Windows | dod on Windows itself | Links, file modes, process groups and Bash tools would each need a Windows answer ([decision 0014](decisions/0014-report-first-and-wsl.md)) |
| Fetching the plan check scripts at one named commit | Copies of them in dod, updated with their tests or with the gate lifted | dod's gate wants tests of changed lines, and the plan check refuses any other file beside a change to itself ([decision 0011](decisions/0011-fetch-the-plan-check.md)) |
| The owner's Mac before a merge, for dod alone | A runner of GitHub Actions on that Mac | Such a runner takes the jobs of any workflow a pull request brings, and GitHub advises against one in a public project ([decision 0015](decisions/0015-the-owners-mac-before-a-merge.md)) |
| No result of the owner's Mac for a change to dod's documents alone | A way for every project to leave a system out in `dod join` | It would loosen the verdict of projects that did not ask for it ([decision 0017](decisions/0017-documents-alone.md)) |
| A file's own text as the proof that only its layout moved | A list of formatter settings that are not looser | One missing key would let a change loosen its own verdict, and old code with no test would still be refused ([decision 0016](decisions/0016-another-layout.md)) |
| Lean for the judging code | Tests and properties alone | The owner asks that no rule of this kind reads as met without a proof ([decision 0002](decisions/0002-prove-dods-own-rules.md)) |

## 13. Risks and open questions

| Risk | What limits it |
|---|---|
| Lean proves a model of the Rust code, not the code | The shipped functions and the Lean ones answer the same cases, on every pull request |
| Counting the cases of a property or fuzz test rests on the words that proptest and bolero print | dod's samples read real output on every pull request. Where one of them changes the words, no case is counted, so the layer fails and never passes |
| cargo-semver-checks reads what rustdoc writes, whose form changes with each Rust | dod's samples run both on every pull request. A release that cannot read it gives no verdict, so the layer reads as not run and never passes |
| A wrong list of executable lines refuses a good change, or passes a bad one | Samples on both sides for each kind of line, and the record of wrong verdicts |
| GitHub's API limits requests with no sign-in | dod uses a token where one is given, in `GH_TOKEN` or `GITHUB_TOKEN`, and a refused request reads as not run |
| The Swift parser's printed form, and Xcode's result bundle, change with a release | Output dod cannot read makes the check read as not run, never as a pass |
| A stored proof can be written by hand, and a push can skip the hook | Nothing for the first. The second shows afterwards, when dod compares main's commits with the proofs |
| The result of the owner's Mac can be written by hand by anyone who can push to dod | GitHub's Mac runs every test on main, and a release waits for it. A fault that only a Mac shows can be on main until then |
| A change to dod's documents alone merges with no Mac's result, so a fault in it that only a Mac shows can be on main | GitHub's Mac runs every test on main, and a release waits for it. Only files that no program reads on a Mac alone count as documents |
| The host can be changed or bypassed by its owner | The report shows a missing or weaker merge rule |
| Maven, Gradle and Python projects set versions, plugins and settings in code or in files outside the project | What dod cannot read from tracked files reads as not run, never as a pass |
| A change edits the gate's workflow so that dod never runs | Nothing on the host. The owner reads a changed workflow before merging. Running main's workflow on a change's code was rejected, because it gives that code a way into main's caches |

Points left open for the piece that builds them:

| Open point | Piece |
|---|---|
| How dod knows how many seeds are saved, which the case count of a Swift property test rests on | 31 |
| Where a project names the command that picks its simulator, whether that command wraps `xcodebuild` or runs before it, and how main's is held against the change's | 31 |
| Which files hold Swift's end-to-end, fuzz, smoke and contract tests, whose own changed lines Coverage counts once the gate ran them | 33, 34 |
| What the Runs column holds in a private project for a layer after the merge, and which command stores that layer's proof | 35, 36 |
| From which commit on main dod lists unproven commits, a merge that keeps a branch's earlier commits included | 36 |
| How a Java project's test layers are told apart, in Maven and in Gradle | 63 |
| How dod reads a Java file that no build compiled | 63 |

## 14. Glossary

| Word | Meaning |
|---|---|
| Gate | `dod check`, and on the host also `dod join` |
| Main | The newest commit of the base branch that the change holds |
| Listed | Named in the report, and no reason to refuse |
| Stated | A result that rests only on a line someone wrote |
| Exception | A skip, an expected failure or a silenced check |
| Proof | The stored record of a passed check of one commit, in a private project |
| Guard | `dod guard`, which refuses a push of a branch whose newest commit has no proof |
