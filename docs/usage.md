# Set up a project

How a project gets from its first `dod check` to a pass.
Each step ends with a link to the exact rules.

## 1. Pin the tools

dod runs a tool only at the exact release that a tracked file of your project names.
Without a pin, or with another release installed, the check reads as not run and dod refuses.
dod installs nothing.

| Your project has | Pin | Such as |
|---|---|---|
| Anything at all | [betterleaks](https://github.com/betterleaks/betterleaks), the secret scanner | `betterleaks = "2.0.3"` under `[tools]` in `mise.toml` |
| Rust files | Rust | `channel = "1.97.0"` in `rust-toolchain.toml` |
| Rust tests | cargo-nextest | `"aqua:nextest-rs/nextest/cargo-nextest" = "0.9.136"` under `[tools]` in `mise.toml` |
| Rust tests | cargo-llvm-cov, which says which lines they ran | `"aqua:taiki-e/cargo-llvm-cov" = "0.8.7"` under `[tools]` in `mise.toml`, and `components = ["llvm-tools"]` in `rust-toolchain.toml` |
| Rust property tests | proptest 1.7 or later | A tracked `Cargo.lock` |
| Shell scripts | shfmt and shellcheck | `shfmt = "3.15.0"` and `shellcheck = "0.12.0"` under `[tools]` in `mise.toml` |

More: [which files count as a pin](design/checks.md#pins).

## 2. Name your test commands

A project with code names one command for each of six test layers, in a table in `AGENTS.md`:

```markdown
## Test layers

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `cargo nextest run --lib --bins` | gate |
| integration | `cargo nextest run --test 'int_*'` | gate |
| property | `cargo nextest run --test 'prop_*'` | gate |
| end-to-end | `cargo nextest run --test 'e2e_*'` | gate |
| model | `tlc models/Sync.cfg` | gate |
```

- Once the rules that need no test are met, dod runs the unit layer, then the integration and property layers. It stops after a stage that fails.
- A layer passes when at least one of its tests ran and every one passed.
- Property tests are written with proptest, and dod counts the inputs each one tried.
- The tests run with no network too.
- The three layers together have to run at least 95% of the lines of Rust that a change adds or edits, those of the tests included. No mark, `cfg` or feature that is off takes a line out of the count. The report names each line that no test ran.

So far dod runs only `cargo nextest run` commands.
A layer that names bats or `dod prop` reads as not run, so a project whose tests are not in Rust cannot pass yet.
Nor can a change that edits a script, since dod does not judge the coverage of Shell yet.
The end-to-end and model layers are only listed.

More: [which options a command may use, and which settings count](design/checks.md#tests-run), and [which lines count](design/checks.md#coverage).

## 3. Add the standard to AGENTS.md

```sh
dod block >> AGENTS.md
```

Add a line `- Setup:` and a line `- Single file:` too, each with its command in backquotes.
A broken marker around the block stops the run.
Other faults of the file are only listed.

More: [the rule file](design/checks.md#rule-file).

## 4. Let dod read GitHub

dod uses `curl` to ask GitHub about the project that the remote `origin` names.

- Your branch has to hold main's newest commit on GitHub.
- With no network, that check reads as not run and dod refuses.
- A public project needs no sign-in. For a private one, or past GitHub's limit of 60 requests an hour, set `GH_TOKEN` or `GITHUB_TOKEN` to a token that can only read.
- A merge rule on GitHub that is missing or weak is listed.
- A dod older than its newest release judges nothing.

More: [what dod reads from GitHub](design/checks.md#proven-merge-and-exceptions-on-the-host).

## 5. Make a release

A change that raises the version in `Cargo.toml` or `VERSION` is a release.
It needs an entry in `CHANGELOG.md`, notes in `docs/releases/<version>.md`, and a way back under `## Roll back` in those notes.

`dod release <tag>` then judges the checked-out commit: the tag names the version in the files, every part is there, and each Rust program prints that version.

More: [the release rule](design/checks.md#release).

## How dod judges

- Rust is judged with rustfmt, clippy and `cargo check`. Shell is judged with shfmt, shellcheck and dod's own count of a function's lines, and has no types.
- Files and secrets cover every tracked file. A code file over 1,000 lines, a built binary or a secret refuses.
- Lint, files and secrets are judged beside main: what main has too is listed, and what is new refuses. Format and types cover the whole project. [Settings](design/checks.md#settings) says how main's settings count.
- dod builds copies of the change and of main in a temporary folder and runs the tests in the change's copy, so a check takes as long as those do.
- The report holds each rule's result, the score, the verdict, the rules dod did not check, the languages it cannot judge and how to fix each refusal.

## Options and exit codes

| Option | For | What it does |
|---|---|---|
| `--static` | `dod check` | Refuses only on the rules that need neither a test nor GitHub |
| `--json <file>` | `dod check`, `dod report` | Also writes the report as JSON, to a file outside the project |

`dod check` and `dod release` exit 0 on a pass, 1 on a refusal and 2 when dod could not judge.
`dod report` prints the same report as `dod check` and never exits 1.
`dod check --static` is quicker, and it is not the gate.
