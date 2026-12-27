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
It writes nothing in the project, commits nothing and pushes nothing.
Its only writes go to a temporary folder that it removes.
The tools it runs keep caches of their own, such as the packages cargo fetches.

## 2. Goals and non-goals

The goals and the limits are those of the [PRD](PRD.md), sections 4 and 6.
The design adds three:

- One program file to install, with no runtime beside it.
- Every verdict comes from pure functions over gathered facts, so that the rules can be proved.
- A fact dod could not gather is a value of its own, and never an empty one.

## 3. Constraints

- macOS and Linux. Rust and Shell projects. GitHub as the host.
- No model and no question. dod judges with no typed input, and reads keys only once the verdict is there, to move through the list of issues.
- Existing tools do the checking.
- Every system a project names must give its own pass.

## 4. Solution in short

1. **Gather, then judge.** One part of dod runs tools, reads files and asks the host, and turns all of it into facts. A second part turns facts into results and a verdict, and touches nothing outside its arguments.
2. **Two sides.** Where settings or findings are compared, dod works on two exports: the change, and main's newest commit that the change holds.
3. **One command is the gate.** `dod check` runs on an agent's computer and on the host. On the host, `dod join` then answers once for every system.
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
  gather --> adapters[Language adapters: Rust, Shell]
  adapters --> tools[Pinned tools]
  gather --> host[GitHub API]
  standard[The standard's words and block] --> render
```

| Block | What it does |
|---|---|
| Commands | `check` is the gate. `report` prints without refusing. `show` opens a part of the last report, and judges nothing. `join` answers for all systems. `release` checks a tag. `block` prints the standard's block. `prop` runs one test command on many generated inputs. |
| Gather | Reads tracked files, both sides' settings and the pins. Runs each tool and keeps its output and its log. Asks the host. |
| Language adapters | One for each language: which files are its code, which tools check it, how to read their output, and which lines hold executable code. |
| Judge | Pure functions. It alone decides pass, fail, does not apply, not run or stated, and the verdict. |
| Report and hand-over | Text and a list to move through for a person, JSON for a machine, and ordered fixes for an agent. |

dod is written in Rust, as [decision 0001](decisions/0001-rust.md) records.
A language joins as an adapter inside the program.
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
| `crates/core/` | Judge | R1 to R9 and R13 to R15: it reads no file, clock, environment or network |
| `crates/dod/` | Commands, gather, adapters, report | R10 to R12 |
| `standard/` | The standard's words | A release holds the words that match its program |
| `skill/` | The skill | Its rules, commands and never list are dod's own (SKL-1) |

Structure decision: two crates, so that the compiler keeps the judging code free of input and output, and the Lean cases call it directly.
One crate was rejected, because nothing would then keep a verdict from reading the clock or a file.
A crate for each language was rejected while there are two languages.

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
A project with one system runs the same job, with one result file.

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

## 7. Data and interfaces

### What a project writes

Everything dod reads about a project is in its tracked files.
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

A test layer's command starts with a runner dod knows: `cargo nextest`, `cargo semver-checks`, `bats`, `tlc` or `dod prop`.
Those report how many tests ran, so dod never takes a command's exit code as proof that a test ran.

### The report

One run gives one JSON file and one text report from the same data.
The JSON holds the commit, the main commit, dod's version, the system, whether the run judged every stage or the first alone, and for each check its rule, its test layer where it has one, tool, tool version, result, passed and failed counts, start, duration, log, the log's checksum, what it lists and each older finding.
It also holds the checksum of each answer the host gave and of the text of each GitHub issue that the change names, and each issue to fix once: its number, the rules it keeps from being met, its place, the tool's words, the code it quotes, the cause and the fix.

An issue to fix is a single thing, such as one finding, one file to format or one failed test.
The verdict reads not done exactly when there is an issue or a rule that waits for another.
A bounded check in [issues.rs](../crates/dod/src/issues.rs) holds dod to that, and to numbers that each open the issue that carries them.

How the text looks depends on where it goes:

- **On a terminal,** the issues open as a full-screen list that the arrow keys move through. It leaves a numbered list behind, grouped by rule, cut at the window's width and with at most ten of each rule. While dod works, one line names the check that runs.
- **Anywhere else,** such as a pipe, a log or a host job, the whole report prints, with every issue opened and nothing cut or colored.

A coding agent gets the hand-over, `dod show handover`: each issue in the order to fix it, with the command that no longer lists it once it is done, then the rules no program checks and what an agent never does.
It is made from the last report and judges nothing. [design/checks.md](design/checks.md#the-hand-over) says how it picks the order and the commands.

dod keeps the last report of each working copy for `dod show`, in the user's cache folder and never in the project.
Only the user can read that file, and it holds no secret, as the JSON holds none.
Two reports of one commit with the same answers differ only in times, system and logs.

On the host, the workflow puts the text report in the job's summary, and in one comment that it keeps up to date where its token allows.
dod itself posts nothing.

## 8. Deployment

A release of dod is a tag, one binary for each of macOS and Linux on each of x86-64 and ARM, their checksums, and the skill.
A project installs dod and every other tool with mise, from `mise.toml` and `mise.lock`.
The host job installs the newest release of dod, which is the one tool a project does not hold at a version, because every project answers to the latest standard.

## 9. Security, privacy, accessibility and languages

- **Untrusted changes.** The gate runs a project's own tests, so it runs the change's code. The workflow gives the gate jobs a read-only token and no secret. The job that comments runs no code of the change.
- **Settings in a change.** A change cannot loosen its own verdict, because main's settings are applied too (R2). [design/checks.md](design/checks.md#settings) says how for each setting.
- **The host job.** It runs the workflow file of the change. A change can therefore replace the gate's steps and keep the check's name, and dod cannot stop that from inside the run. dod lists a changed gate workflow in the report, and the project's owner reads that difference before merging.
- **Secrets.** The scanner's findings are reported with file and line, never with the secret.
- **Network.** dod only reads from the host: main's newest commit, the merge rule, an issue, the newest release and the runs of a layer that runs after the merge. It asks through `curl` ([decision 0008](decisions/0008-curl-asks-the-host.md)), and sends no project content. Cargo asks the registries a project names for a package that the computer does not hold yet.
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
| R2 | A change is never judged more loosely than main's settings or its own would judge it. | Lean |
| R3 | A changed line of code that no run reached counts as untested, even when it is marked or left out of the build. | Lean |
| R4 | A change passes coverage only when at least 95% of its changed lines of code ran. | Lean |
| R5 | A change's finding counts as old only when it pairs one to one with a finding on main of the same check, file and line text. | Lean |
| R6 | The report says done exactly when every rule that applies was met by a check that ran, and never by a stated line alone. | Lean |
| R7 | A skip or silenced check refuses once its end date is before the date of the main commit judged against, whatever day dod runs. | Lean |
| R8 | A broken marker around the standard's block never lets the gate pass. | Lean |
| R9 | A rule is set aside only when the condition it names holds on the tracked files or on the change. | Lean |
| R10 | While GitHub requires the gate's check and a branch that holds all of main, no change the gate refused, or that lacks part of main, reaches main. | TLA+ |
| R11 | The one required check passes only when every named system ran the gate on that commit and passed. | TLA+ |
| R12 | An old or offline dod never keeps fixing and checking again from coming to an end. | TLA+ |
| R13 | A test layer with no command, or in which no test ran and passed, always fails. | Lean |
| R14 | What was asked for passes only when every acceptance line of the change's issue names a test that ran and passed. | Lean |
| R15 | A skip or silenced check that main lacks refuses when it names no issue or no end date. | Lean |

R1 to R9 and R13 to R15 are to be proved in Lean on copies of the functions in `crates/core/`, and tied to the shipped program by the same cases run through both, which cannot show that they agree on every input.
R10 to R12 are checked on the specs in [../proofs/tla/](../proofs/tla/), at the sizes their configs set.
Each is tied to the program by a replay of the order its broken setup finds:

- R10: refuse a branch that lacks part of main, and a change that main's settings refuse.
- R11: refuse in `dod join` a system with no passing result for the commit.
- R12: refuse to judge when it is older than the newest release, and list no block change when it cannot learn it.

R10 also rests on two settings of GitHub's merge rule, the required check and the up-to-date branch, which dod can read and cannot set.
Its replay shows what dod answers, not what GitHub then does.

## 11. Rollout and rollback

1. dod passes its own standard, and its own merge rule refuses a planted fault (OPN-2).
2. roj is the first pilot, with its own merge rule and a planted fault.
3. The first version is done as section 7 of the PRD says.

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
| Lean for the judging code | Tests and properties alone | The owner asks that no rule of this kind reads as met without a proof ([decision 0002](decisions/0002-prove-dods-own-rules.md)) |

## 13. Risks and open questions

| Risk | What limits it |
|---|---|
| Lean proves a model of the Rust code, not the code | The shipped functions and the Lean ones answer the same cases, on every pull request |
| Counting the cases of a property or fuzz test rests on the words that proptest and bolero print | dod's samples read real output on every pull request. Where one of them changes the words, no case is counted, so the layer fails and never passes |
| cargo-semver-checks reads what rustdoc writes, whose form changes with each Rust | dod's samples run both on every pull request. A release that cannot read it gives no verdict, so the layer reads as not run and never passes |
| A wrong list of executable lines refuses a good change, or passes a bad one | Samples on both sides for each kind of line, and the record of wrong verdicts |
| GitHub's API limits requests with no sign-in | dod uses a token where one is given, in `GH_TOKEN` or `GITHUB_TOKEN`, and a refused request reads as not run |
| The host can be changed or bypassed by its owner | The report shows a missing or weaker merge rule |
| A change edits the gate's workflow so that dod never runs | Nothing on the host. The owner reads a changed workflow before merging. Running main's workflow on a change's code was rejected, because it gives that code a way into main's caches |

## 14. Glossary

| Word | Meaning |
|---|---|
| Gate | `dod check`, and on the host also `dod join` |
| Main | The newest commit of the base branch that the change holds |
| Listed | Named in the report, and no reason to refuse |
| Stated | A result that rests only on a line someone wrote |
| Exception | A skip, an expected failure or a silenced check |
