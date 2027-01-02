# Set up a project

How a project gets from its first `dod check` to a pass.
Each step ends with a link to the exact rules.

Install dod by the line in the [README](../README.md#install), and keep it at the newest release, since an older one judges nothing.
mise hides every release for its first 24 hours. The end of that line turns this off for dod alone, so `mise upgrade` finds a new dod at once.

## 1. Pin the tools

dod runs a tool only at the exact release that a tracked file of your project names.
Without a pin, or with another release installed, the check reads as not run and dod refuses.
dod installs nothing.
With [mise](https://mise.jdx.dev), once `mise.toml` names the tools, run `mise trust` and `mise install` in the project.

| Your project has | Pin | Such as |
|---|---|---|
| Anything at all | [betterleaks](https://github.com/betterleaks/betterleaks), the secret scanner | `betterleaks = "2.0.3"` under `[tools]` in `mise.toml` |
| Rust files | Rust | `channel = "1.97.0"` in `rust-toolchain.toml` |
| Rust tests | cargo-nextest | `"aqua:nextest-rs/nextest/cargo-nextest" = "0.9.136"` under `[tools]` in `mise.toml` |
| Rust tests | cargo-llvm-cov, which says which lines they ran | `"aqua:taiki-e/cargo-llvm-cov" = "0.8.7"` under `[tools]` in `mise.toml`, and `components = ["llvm-tools"]` in `rust-toolchain.toml` |
| Rust property tests | proptest 1.7 or later | A tracked `Cargo.lock` |
| Rust fuzz tests | [bolero](https://github.com/camshaft/bolero) 0.13.2 or later | A tracked `Cargo.lock` |
| A Rust library for a registry | [cargo-semver-checks](https://github.com/obi1kenobi/cargo-semver-checks), which compares it with main's | `"github:obi1kenobi/cargo-semver-checks" = "0.52.0"` under `[tools]` in `mise.toml` |
| Shell scripts | shfmt and shellcheck | `shfmt = "3.15.0"` and `shellcheck = "0.12.0"` under `[tools]` in `mise.toml` |
| Shell tests | bats 1.9 or later | `bats = "1.14.0"` under `[tools]` in `mise.toml` |
| Shell tests | [bashcov](https://github.com/infertux/bashcov), which counts the lines they ran | `"gem:bashcov" = "4.0.3"` under `[tools]` in `mise.toml` |
| Shell tests | Ruby 3.2 or later, which bashcov needs | `ruby = "3.4.7"` under `[tools]` in `mise.toml` |
| Python files | uv, with which mise fetches mypy | `uv = "0.14.0"` under `[tools]` in `mise.toml` |
| Python files | Python and ruff | `python = "3.12.16"` and `ruff = "0.17.8"` under `[tools]` in `mise.toml` |
| Python files | [mypy](https://mypy-lang.org), which mise fetches with uv | `"pipx:mypy" = "2.5.0"` under `[tools]` in `mise.toml` |
| Python files that Black lays out | Black, which judges the layout in place of ruff where your own files name it | `black = "26.12.0"` under `[tools]` in `mise.toml` |
| Python tests | pytest, each plugin of it that you install, and [coverage.py](https://coverage.readthedocs.io) 7.11 or later, which says which lines they ran | A line such as `pytest==9.2.0` in `requirements-dev.txt`, or your lock file |
| Python property tests | [Hypothesis](https://hypothesis.readthedocs.io), unless each takes dod's seeds | The same |
| Models in TLA+ | Java | `java = "temurin-21.0.12.1+1.0.LTS"` under `[tools]` in `mise.toml` |
| Models in TLA+ | The file with TLC, by its checksum | The lines below, in `mise.toml` |

```toml
[tools."http:tla2tools"]
version = "1.7.4"
url = "https://github.com/tlaplus/tlaplus/releases/download/v{{version}}/tla2tools.jar"
checksum = "sha256:936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"
```

`mise exec -- dod check` puts that file on the search path, where dod looks for `tla2tools.jar`.

A project that pins bats and keeps a `mise.lock` needs mise 2026.12.22 or later. An older one can fail that install when github.com loses two requests.

bashcov needs Ruby 3.2 or later. It also needs Bash 4.3 or later first on the search path, which macOS does not have: `brew install bash` installs one.

A Python project whose `uv.lock`, `poetry.lock`, `Pipfile.lock` or `requirements-dev.txt` names an exact ruff, mypy or Black needs no second pin for it.
A lock does not choose Black, since it also holds what other packages need: `[tool.black]` in `pyproject.toml` does, and so does Black in your own list of packages. `[tool.ruff.format]` chooses ruff. More: [which formatter judges Python](design/checks.md#python-under-mains-settings).
Install the project's packages before you run dod, in a `.venv` at its root or in the Python on the search path, since mypy reads their types. mise installs mypy only where it finds uv, so pin `uv` beside it if you have none.

More: [which files count as a pin](design/checks.md#pins).

## 2. Name your test commands

A project with code names a command for each test layer, in a table in `AGENTS.md`.
Every such project needs the first seven layers of the tables below. [Smoke and contract](#smoke-and-contract-tests) depend on what it ships.
For Rust:

```markdown
## Test layers

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `cargo nextest run --lib --bins` | gate |
| integration | `cargo nextest run --test 'int_*'` | gate |
| property | `cargo nextest run --test 'prop_*'` | gate |
| end-to-end | `cargo nextest run --test 'e2e_*'` | gate |
| model | `tlc models` | gate |
| fuzz | `cargo nextest run --test 'fuzz_*'` | gate |
| smoke | `cargo nextest run --test 'smoke_*'` | gate |
| contract | `cargo semver-checks` | gate |
| contract | `cargo nextest run --test 'contract_*'` | gate |
```

For Shell:

```markdown
## Test layers

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `bats tests/unit` | gate |
| integration | `bats tests/integration` | gate |
| property | `dod prop tests/property` | gate |
| end-to-end | `bats tests/e2e` | gate |
| model | `tlc models` | gate |
| fuzz | `dod prop --bytes tests/fuzz` | gate |
| smoke | `bats tests/smoke` | gate |
| contract | `bats tests/contract` | gate |
```

For Python:

```markdown
## Test layers

| Layer | Command | Runs |
|---|---|---|
| static | `dod check --static` | gate |
| unit | `pytest tests/unit` | gate |
| integration | `pytest tests/integration` | gate |
| property | `pytest tests/property` | gate |
| end-to-end | `pytest tests/e2e` | gate |
| model | `tlc models` | gate |
| fuzz | `pytest tests/fuzz` | gate |
| smoke | `pytest tests/smoke` | gate |
| contract | `pytest tests/contract` | gate |
```

- A project in two languages puts the rows of both in one table. dod reads only the first `## Test layers` table, and says nothing of a second.
- Once the rules that need no test are met, dod runs the unit layer, then the integration and property layers, then all the others. It stops after a stage that fails.
- A layer passes when at least one of its tests ran and every one passed.
- Property tests are written with proptest, as scripts that `dod prop` runs, or [for pytest](#property-and-fuzz-tests-in-python). dod has each one try 256 inputs and refuses one that tried fewer, so leave `cases` out of the `Config` of a `TestRunner`.
- The tests run with no network too.
- dod runs the unit layer once more with no program on the search path, and lists the tests that fail only then.
- The unit, integration and property layers together have to run at least 95% of the lines of code that a change adds or edits, in Rust, in Shell and in Python each, those of the tests included. No mark, `cfg` or feature that is off takes a line out of the count. The report names each line that no test ran.
- A line of the product that only a test of another layer reaches, such as an end-to-end or a fuzz test, counts as untested. The lines of that test itself count once the gate ran it.

### Several workspaces

cargo-nextest runs the tests of one Cargo workspace at a time. A project with a second one, such as in `voice/`, gives a layer one more row:

```markdown
| unit | `cargo nextest run --lib --bins` | gate |
| unit | `cargo nextest run --lib --bins --manifest-path voice/Cargo.toml` | gate |
```

- Each command has to run at least one test, and every test has to pass. A layer in which the second workspace has no test needs no second row.
- A changed line counts as tested when a test of any of these commands ran it. The report names the command beside its layer.
- A layer may mix runners this way too, such as cargo-nextest and bats.
- The rows of one layer say the same under Runs. The static layer and `cargo semver-checks` keep one row.

More: [how dod judges several commands](design/checks.md#tests-run).

### Several systems

A project that has to work on both Linux and macOS says so in a line above its table:

```markdown
## Test layers

Systems: linux, macos
```

- One commit then has to pass on every system named, by main or by the change. So no change can leave a system out for itself.
- `dod check` judges the system it runs on. It leaves the coverage of the changed lines open, since each system runs lines that the others cannot.
- Merge the line in a change of its own. Until main has it, `dod check` counts only the lines that ran on its own system.
- `dod join <file or folder>...` reads the files that `dod check --json <file>` wrote on each system, and gives the one answer. It counts a changed line as run when any system ran it, and refuses when a system has no passing result for the checked-out commit.
- [The workflow for GitHub](#8-put-the-gate-on-github) does both.

More: [the results of several systems](design/checks.md#several-systems).

### pytest finds the change

dod runs the tests in a copy of the change, so an installed copy of the project, an editable one too, is not what it judges.
Name the folder of your code in pytest's own settings, and the tests find it beside them:

```toml
[tool.pytest.ini_options]
pythonpath = ["src"]
```

Write `["."]` where the code stands at the root. A layer whose tests import the project from elsewhere reads as not run, and the report names the files.

### Property and fuzz tests in Python

A property test is one of Hypothesis, with no `max_examples` below 256, or one that takes dod's seeds:

```python
@pytest.mark.parametrize("seed", range(1, 257))
def test_a_text_and_itself_hold_twice_the_words(seed: int) -> None: ...
```

A fuzz test is written the same way, on `st.binary()` or on bytes that it makes from the seed.
Hypothesis stops early where there are fewer than 256 inputs to try, such as for `st.booleans()`. Write such a test for another layer.

### Property tests in Shell

A property test in Shell is a script that starts with `#!` and may be started (`chmod +x`).
`dod prop` runs it on 256 texts, the same ones each time, and hands it each as `$1`.
The script ends with 0 when what it says holds for that text.
Git for Windows does not record `chmod +x`, so in a checkout that it made, add each script with `git add --chmod=+x <file>`. Without it the test fails in a clone on Linux with "Permission denied".

```sh
#!/usr/bin/env bash
# What is trimmed once has nothing left to trim.
source lib/trim.bash
once=$(trim "$1")
[ "$(trim "$once")" = "$once" ]
```

Run `dod prop tests/property` by itself from the project's root to see what each script gave.
For one that failed, it prints a command that runs it on the same text again.

### Fuzz tests

A fuzz test hands the code whatever bytes may come in, and checks that nothing breaks.
For Rust it is written with bolero, and cargo-nextest runs it on stable Rust:

```rust
#[test]
fn reads_what_comes_in() {
    bolero::check!().for_each(|bytes: &[u8]| {
        let _ = sample::parse(bytes);
    });
}
```

Under `[dev-dependencies]`, `bolero = { version = "0.13.2", default-features = false, features = ["std"] }` is enough.

For Shell it is a script like a property test, which reads the bytes from its standard input:

```sh
#!/usr/bin/env bash
# Whatever comes in, the program ends with no error.
bash trim.sh "$(tr -d '\0')" >/dev/null
```

- dod runs each on the same 256 inputs every time, up to about 1,000 bytes long, and on the inputs that the project keeps for a bolero test. bolero draws none of its own, whatever the test or the project sets.
- `dod prop --bytes tests/fuzz` runs the scripts by themselves. For one that failed, it prints a command that runs it on the same bytes again.

### Smoke and contract tests

| Layer | The project needs it when it has | The test |
|---|---|---|
| smoke | A program, a package that a registry may take, or a script that starts with `#!` | Starts what ships, and sees that it answers |
| contract, `cargo semver-checks` | A library that a registry may take | dod compares each such library with main's |
| contract, a command of your own | A program, or a script that starts with `#!` | Checks what others rely on, such as options, exit codes and the form of the output |

- A package with `publish = false` in its `Cargo.toml` is for no registry. The report says which layers do not apply, and why. A project that needs none of the three rows leaves them out.
- A library that lacks something main's has needs a version that says so: from 1.2.3 to 2.0.0, or from 0.1.2 to 0.2.0. That makes the change [a release](#6-make-a-release). An addition needs no new version.
- `cargo semver-checks` takes no option there, and dod does not follow what a manifest sets for it.
- The first change that stops publishing a library is still compared with main's.
- What dod cannot compare it lists: a library that is new, gone or under another name, and one whose copy on main the tool cannot read.

### Models

A model is a design written in [TLA+](https://lamport.azurewebsites.net/tla/tla.html), which TLC checks in every order of its steps.
`tlc models` runs each `.cfg` file in the folder `models`, and each says which verdict it has to give:

```text
\* Verdict: holds
SPECIFICATION Spec
CONSTANT Checks = TRUE
INVARIANT NoneInvented
```

At least one has to fail, which shows that TLC would find the fault.
It leaves out the step that keeps the promise, and names the promise that breaks:

```text
\* Verdict: breaks NoneInvented
\* Spec: Sync.tla
SPECIFICATION Spec
CONSTANT Checks = FALSE
INVARIANT NoneInvented
```

A config checks the spec of its own name, `Sync.cfg` that of `Sync.tla`, unless a line `\* Spec:` names another.

### Layers that run after the merge

End-to-end tests and models may take too long for each change.
Name a workflow in the Runs column, by its file in `.github/workflows`, and dod reads that layer from the workflow's run on main's newest commit:

```markdown
| end-to-end | `cargo nextest run --test 'e2e_*'` | after merge: e2e.yml |
```

- The workflow runs on each push to main, with no filter on paths, and keeps the JUnit report of the tests in an artifact named `end-to-end` or `model`. With several systems, name them `end-to-end-linux` and `end-to-end-macos`.
- cargo-nextest and bats write JUnit themselves. TLC does not, so a workflow for the models starts it from a test that does, such as one of bats.
- While that run is still on its first try, the newest one that ended before it counts.
- When the run failed, was started again, kept no test that passed, or is not there, the gate runs the layer on the change. So a change that mends it can pass.
- GitHub starts no workflow for a push made with a workflow's own `GITHUB_TOKEN`, such as one that raises the version. main's newest commit then has no run, and the gate runs the layer.
- The change still has to hold a test of the layer, and for the models a config that must fail.
- The change that adds the line runs the layer in the gate one last time.
- A change that adds or edits end-to-end tests runs that layer in the gate too, so that the lines of those tests count as run. A change to tests that other layers run does not.
- GitHub gives an artifact only to a signed-in request, so set `GH_TOKEN` to a token that can read the project's actions. Without one the layer reads as not run.

```yaml
name: e2e
on:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  e2e:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      # Install the pinned tools here.
      - run: cargo nextest run --profile ci --test 'e2e_*'
      - uses: actions/upload-artifact@v7
        if: always()
        with:
          name: end-to-end
          path: target/nextest/ci/junit.xml
```

Here `.config/nextest.toml` has the line `path = "junit.xml"` under `[profile.ci.junit]`.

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
- With no network, that check and the one of the next step read as not run, and dod refuses.
- A public project needs no sign-in. For a private one, or past GitHub's limit of 60 requests an hour, set `GH_TOKEN` or `GITHUB_TOKEN` to a token that can only read. A layer that runs after the merge needs one on a public project too.
- A merge rule on GitHub that is missing or weak is listed.
- A dod older than its newest release judges nothing.

More: [what dod reads from GitHub](design/checks.md#proven-merge-and-exceptions-on-the-host).

### A project on Bitbucket or another host

dod reads a project whose `origin` is not on github.com with plain Git, and `dod report` is the command to run there:

- It runs `git ls-remote --symref origin HEAD` with the sign-in that your Git has already. It needs no token and asks for none: what would need a question reads as not run, and a line `· unknown` in the report says that dod could not tell whether the branch holds main.
- A branch that lacks main's newest commit is refused, with the commands that bring it up to date.
- Proven merge and what was asked for otherwise read as not run, since dod reads neither a merge rule nor an issue there. So `dod check` refuses each change, and nothing there reads as done.
- The merge rule is listed as not known. Look it up in the project's settings.
- A [mark](#7-skip-a-test-or-silence-a-check) may name an issue key, as in `dod: ABC-123 until 2027-03-01`.
- A layer cannot wait for a run after the merge, so it runs in the gate.
- dod still asks GitHub for its own newest release.

This was tried on public projects on Bitbucket Cloud. No Data Center server was tried.

More: [Proven merge on another host](design/checks.md#proven-merge-on-another-host).

## 5. Name the issue

Each change answers an issue of the project on GitHub, and that issue says which tests show it.

Name it in the message of a commit on the branch, as in `Closes #123`, `Fixes #123` or `Refs #123`.
dod reads the commits and not the text of the pull request.

The issue holds a task list with one line for each thing it asks.
Each line ends with `Test:` and the name of a test:

```markdown
- [ ] Twice two is four. Test: `doubles_two`
- [ ] A text comes out with no space at its ends. Test: `trims both ends`
- [ ] What is trimmed once has nothing left to trim. Test: `trims_once.sh`
```

- A name is a Rust function's, a bats test's sentence, or the file of a property script or of a model's config.
- Put it in backquotes, so that no letter of it is read as a mark.
- The test has to run in the gate, and pass. One in a [layer that runs after the merge](#layers-that-run-after-the-merge) does not run there, so name a test of another layer.
- It does not matter whether a box is ticked.
- When the commits name several issues, the lines of all of them count.

A project of documents alone has no test to name, so dod refuses its changes for this rule.

More: [which issues, lines and names count](design/checks.md#what-was-asked-for).

## 6. Make a release

A change that raises the version in `Cargo.toml` or `VERSION` is a release.
It needs an entry in `CHANGELOG.md`, notes in `docs/releases/<version>.md`, and a way back under `## Roll back` in those notes.

`dod release <tag>` then judges the checked-out commit: the tag names the version in the files, every part is there, and each Rust program prints that version.

More: [the release rule](design/checks.md#release).

## 7. Skip a test or silence a check

Each skip and each silenced check that a change brings names an issue and an end date, on the line right above it:

```rust
#[test]
// dod: #123 until 2027-03-01
#[cfg_attr(windows, ignore = "needs a pipe")]
fn reads_a_pipe() {
```

```sh
# dod: #123 until 2027-03-01
[ -e /dev/kvm ] || skip "needs KVM"
```

```sh
# dod: #124 until 2027-03-01
# shellcheck disable=SC2086
```

- The end date lies at most 180 days after the commit of main that dod judges against. dod compares it with that commit and never with today.
- Once the end date has passed, every change refuses until the exception is gone or has a new date.
- A skip needs a condition and a reason too, so a bare `#[ignore]` or `skip` refuses.
- In Shell, a function of your own named `skip` is no skip where the script defines it, or loads the file that does, before the call.
- In Shell, `# shellcheck shell=bash` needs a mark where the `#!` line starts another shell, such as `sh`. Where it starts Bash, or there is no `#!` line, it needs none.
- In Shell, `# shellcheck extended-analysis=false` needs a mark too, and so do the values `none` and `local`.
- In Shell, `# shellcheck source=/dev/null` needs a mark where the command below it reads a script of the project. Name that script instead, as in `source=lib/set.sh`, and it needs none. It needs none either where the project has no such script, or where only a run tells which one it is, as in `. "$file"`.
- A focus marker or a retry setting always refuses.
- What main had before is listed, and refuses only once its end date has passed.

More: [skips](design/checks.md#honest-tests), and [what silences a check](design/checks.md#exceptions).

## 8. Put the gate on GitHub

[`standard/gate.yml`](../standard/gate.yml) is a workflow to copy.
It runs `dod check` on each system for every pull request. Then its job `gate` runs `dod join`, which is the one check a merge has to need.

1. Copy the file to `.github/workflows/gate.yml`. Each run installs dod's newest release.
2. Keep the systems of your `Systems:` line under `matrix`. With no such line, keep one.
3. The job installs what `rust-toolchain.toml` and `mise.toml` pin. Add a step for anything else your tests need.
4. Open a pull request, so that GitHub learns the name of the check.
5. In the project's settings on GitHub, add a branch ruleset for the default branch. Turn on "Restrict deletions", "Block force pushes" and "Require status checks to pass", add the check `gate` from GitHub Actions, and turn on "Require branches to be up to date before merging". Leave the bypass list empty.

GitHub then refuses to merge a change that failed on any system, whose job was skipped or cancelled, or that lacks part of main.
[A trial project](https://github.com/rojcarranza/dod-gate-trial/pulls) holds a pull request for each of these.

- One comment on the pull request says whether the change passed, what to fix and what to do next. GitHub mails it again only when the answer changes between passed, to fix and not finished. The whole report stands on the page of the run, to which the comment links.
- "Not finished" means that a system gave no result, such as when GitHub had no free computer for it. The comment says why, and what to run again. The gate refuses until it has every result.
- To get this comment in a project that copied an earlier `gate.yml`, copy the file again. The job `gate` now also asks for `actions: read`, which lets dod read why a system gave no result.
- A pull request from a fork or from Dependabot gets the summary alone, since GitHub lets its run write nothing.
- GitHub runs the workflow file that the change itself holds. So a change can replace the gate and keep its name, and dod cannot refuse that. A change that edits a workflow is one to read before you merge it. When dod still runs, it lists that change.
- main gets no run of its own, because each commit there has passed as part of its pull request.
- A badge follows the newest run of the gate, of whichever pull request:

```markdown
[![gate](https://github.com/<owner>/<project>/actions/workflows/gate.yml/badge.svg)](https://github.com/<owner>/<project>/actions/workflows/gate.yml)
```

## Use dod on Windows

dod runs on Windows inside [WSL](https://learn.microsoft.com/en-us/windows/wsl/), Windows' own Linux.
Install dod and the tools your project pins there, and run `dod check` from a WSL terminal.
From PowerShell or Git Bash, which do not find dod, type `wsl bash -lc "mise exec -- dod report"`, or `dod check` in place of `dod report`.
It judges a checkout in WSL, and one on the Windows drive that your editor in Windows works on:

```sh
cd /mnt/c/Users/<you>/code/<project>
dod check
```

- Git for Windows usually writes files with Windows line endings. Git in WSL then shows files as changed that nobody edited. dod compares their text, so such a file is no edit.
- Commit before you run dod. It reads an edit that is not committed as the file stands, so shfmt and shellcheck object to its Windows line endings until the commit takes them out, and Coverage counts each of its lines as changed and not only the edited ones.
- Commit with Git for Windows, since it made that checkout. Git in WSL would commit the Windows line endings, and dod then counts each line of the file as changed. To commit from WSL too, run `git config core.autocrlf true` in the checkout first.
- No setting of your clone changes how dod reads line endings. A file that needs Windows line endings, such as test data, says so in a tracked `.gitattributes`: `lines.txt text eol=crlf`.
- Git for Windows writes your Shell scripts with Windows line endings too, and Bash cannot run them so: `bats` and `dod prop` by hand fail on them. Track a `.gitattributes` with the lines `*.sh text eol=lf` and `*.bats text eol=lf`, and have Git write the scripts again, as in step 6 below.
- Make no `.venv` from WSL on the Windows drive. It is very slow to make, and it breaks a `.venv` that Python for Windows made in the same place. Install the packages into the Python that mise pins: `python -m pip install -r requirements-dev.txt`.
- A checkout inside WSL, such as under `~/code`, is quicker to read than one on the Windows drive.

More: [which files count as edited](design/checks.md#files).

### Set up a work computer

These steps need no script of their own. You type each one.
You need WSL with Ubuntu, Git for Windows and your project's checkout on the Windows drive.
[A trial](trials/windows.md#the-steps-typed-by-hand) typed them for a project with Python, Shell and a TLA+ model, and says what it did not try.

1. In an Ubuntu window, install mise and turn it on:

   ```sh
   curl https://mise.run | sh
   echo 'eval "$(~/.local/bin/mise activate bash)"' >> ~/.bashrc
   ```

2. Close that window, open a new one, and install dod:

   ```sh
   mise use --global "github:rojcarranza/dod[minimum_release_age=0s]"
   ```

3. In your editor, save these three files at the top of your project. Where one exists already, add the lines to it.

   `mise.toml`:

   ```toml
   [tools]
   betterleaks = "2.0.3"
   shfmt = "3.15.0"
   shellcheck = "0.12.0"
   ruby = "3.4.7"
   bats = "1.14.0"
   "gem:bashcov" = "4.0.3"
   uv = "0.14.0"
   python = "3.12.16"
   ruff = "0.17.8"
   "pipx:mypy" = "2.5.0"
   java = "temurin-21.0.12.1+1.0.LTS"

   [tools."http:tla2tools"]
   version = "1.7.4"
   url = "https://github.com/tlaplus/tlaplus/releases/download/v{{version}}/tla2tools.jar"
   checksum = "sha256:936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"
   ```

   `.gitattributes`:

   ```text
   *.sh text eol=lf
   *.bats text eol=lf
   ```

   `AGENTS.md`, with your project's name and only the rows that you have tests for. The report names each row that is still missing.

   ```markdown
   # your-project

   - Setup: `mise install`
   - Single file: `ruff check <file>`

   ## Test layers

   | Layer | Command | Runs |
   |---|---|---|
   | static | `dod check --static` | gate |
   | unit | `pytest tests/unit` | gate |
   | unit | `bats tests/unit` | gate |
   | integration | `pytest tests/integration` | gate |
   | property | `pytest tests/property` | gate |
   | property | `dod prop tests/property` | gate |
   | end-to-end | `bats tests/e2e` | gate |
   | model | `tlc models` | gate |
   | fuzz | `pytest tests/fuzz` | gate |
   | smoke | `bats tests/smoke` | gate |
   | contract | `bats tests/contract` | gate |
   ```

4. Name the test packages in `requirements-dev.txt`, at your team's versions where you have them:

   ```text
   pytest==9.2.0
   coverage==7.18.1
   hypothesis==6.179.0
   ```

5. In the Ubuntu window, go to the project and install what those files name. Run the last line once, since it adds dod's block to `AGENTS.md`.

   ```sh
   cd /mnt/c/Users/<you>/code/<project>
   mise trust
   mise install
   python -m pip install --quiet -r requirements-dev.txt
   dod block >> AGENTS.md
   ```

6. In Git Bash, on a branch of your own, commit:

   ```sh
   git add -A
   git commit -m "Set up dod"
   ```

   Then give the scripts you had already Linux line endings. This deletes each Shell script and has Git write it again, so run it only when `git status` shows nothing: a change that is not committed would be lost.

   ```sh
   git ls-files -z '*.sh' '*.bats' | xargs -0 rm; git checkout -- .
   ```

7. In the Ubuntu window, ask for the report. The arrows move, Enter opens an issue and `q` closes the list.

   ```sh
   dod report
   ```

Save each new Shell script with Linux line endings: in VS Code, click `CRLF` at the bottom right and choose `LF`.

## Read the report

On a terminal, `dod check` opens what there is to fix as a full-screen list:

| Key | What it does |
|---|---|
| Up and down, or `k` and `j` | Move through the issues |
| Enter | Opens the issue whole, with its code, its cause and its fix |
| Esc | Goes back to the list, or closes it |
| `o` | Opens your editor there, from `VISUAL` or `EDITOR` |
| `q` | Closes the list |

What stays behind is the numbered list, grouped by rule:

```text
✗ lint  2 to fix
   2  src/parse.rs:4:20  writing `&String` instead of `&str` involves a new object where a slice will do
   3  src/parse.rs:8:12  length comparison to zero

not done  3 to fix, 9 of 14 rules met
```

`dod show` opens any part of that report later. It judges nothing, and says first when your files changed since.

| Command | What it opens |
|---|---|
| `dod show` | The list again |
| `dod show 2` | Issue 2 |
| `dod show lint` | Every issue of that rule |
| `dod show src/parse.rs` | Every issue in that file |
| `dod show noted` | What dod noted and does not refuse |
| `dod show rules` | Each check, and the rules dod does not check |
| `dod show handover` | What a coding agent needs to fix it all |
| `dod show comment` | The report as the workflow writes it on a pull request, in Markdown. It exits 2 when your files changed since |
| `dod show all` | The whole report |

Where the output is no terminal, such as in a pipe or a log, the whole report prints at once with every issue opened.
dod uses no color there, nor with `NO_COLOR` set.

dod keeps the last report of each working copy in your cache folder: `$XDG_CACHE_HOME/dod`, or else `~/.cache/dod` on Linux and `~/Library/Caches/dod` on macOS.
Only you can read it, and secrets are left out of it.

### Hand it to a coding agent

`dod show handover` turns the last report into orders for a coding agent.
Give the agent its output, or tell the agent to run it after `dod check`:

```text
2 of 7  format  src/write.rs:5
  asks: The code is laid out as its language's own formatter writes it.
  met when: the pinned formatter would change no tracked file.
  saw: rustfmt would change src/write.rs
  cause: the code is not laid out as the pinned rustfmt writes it, or rustfmt cannot read it
  write: run `rustfmt --edition 2024 ./src/write.rs`
  done when: `dod check --static` no longer lists it
```

- The fixes stand in the order to make them. A branch that lacks part of main comes before the code, since what it takes in can bring more to fix.
- `done when` names the quickest command that still lists the fix for as long as it is needed.
- The rules that no program checks come after the fixes, and what an agent must never do ends it.
- Tests run only once the rules that need none are met. So expect more than one round: the agent mends, commits and runs `dod check`, and reads a new hand-over until the check passes.

Where dod cannot write to your cache folder, as in some agents' sandboxes, `dod check` prints the hand-over at the top of its report.

[A recorded run](trials/hand-over.md) shows an agent with nothing else to go by.

### Give your agent the /dod skill

The [`/dod` skill](../skill/dod/SKILL.md) takes a coding agent from the first report to one pull request that you can approve.
It is one Markdown file, in the format for skills that Claude Code, GitHub Copilot and Codex share.

With Node installed, run this in your project, and choose the apps you use:

```sh
npx skills add rojcarranza/dod
```

Without Node, copy the folder `skill/dod` of this repository into your project:

| App | Copy it to |
|---|---|
| Claude Code | `.claude/skills/dod` |
| GitHub Copilot, Codex | `.agents/skills/dod` |

Then commit it, and start it by its name:

| What you want | Claude Code, Copilot | Codex |
|---|---|---|
| Take the change to a pull request | `/dod` | `$dod` |
| Find why a test fails at random | `/dod <test> fails at random` | `$dod <test> fails at random` |
| Test the change's tests by mutation, in Rust | `/dod test the tests of this change by mutation` | `$dod test the tests of this change by mutation` |

- The agent runs `dod`, `git`, `gh` and your test commands, so let it run those. It needs the network, for GitHub.
- It stops at the pull request. You read it and merge it.
- For a project that is not on GitHub it runs no `gh`. It stops at the pushed branch, and gives you the title and the text for the pull request.
- Mutation testing uses [cargo-mutants](https://mutants.rs). It refuses nothing, and the agent asks before it installs the tool.

[Recorded sessions](trials/skill.md) show what agents did with it, and what they left out.

## How dod judges

- Rust is judged with rustfmt, clippy, `cargo check` and dod's own count of a function's lines, and the examples in its documentation have to compile. dod runs none of them. Shell is judged with shfmt, shellcheck and dod's own count of a function's lines, and has no types. A file that a script reads or starts is Shell under any name, as in `. ./lib.txt`. shellcheck then asks it for a line `# shellcheck shell=bash`, as it does for a `.sh` file with no `#!` line. Python is judged with ruff, or Black where your own files name it, mypy and dod's own count.
- Files and secrets cover every tracked file. A code file over 1,000 lines, a built binary or a secret refuses.
- Lint, files and secrets are judged beside main: what main has too is listed, and what is new refuses. Format and types cover the whole project. [Settings](design/checks.md#settings) says how main's settings count.
- dod builds copies of the change and of main in a temporary folder and runs the tests in the change's copy, so a check takes as long as those do.
- The report holds each rule's result, the score, the verdict, the rules dod did not check, the languages it cannot judge and how to fix each refusal.

## Options and exit codes

| Option | For | What it does |
|---|---|---|
| `--static` | `dod check` | Refuses only on the rules that need neither a test nor the project's host |
| `--json <file>` | `dod check`, `dod join`, `dod report` | Also writes the report as JSON, to a file outside the project |
| `--own <system>` | `dod join` | Says that the result of this system comes from a computer of the project's own and not from a job on GitHub, so that a missing one is told as that. The verdict stays the same |

`dod check`, `dod join` and `dod release` exit 0 on a pass, 1 on a refusal and 2 when dod could not judge.
`dod prop` exits 0 when every script held for every input, 1 when one did not or none was there, and 2 when it could not start.
`dod report` prints the same report as `dod check` and never exits 1.
`dod show` exits 0, and 2 when there is no report yet or no such part. `dod show comment` also exits 2 when the report is old.
`dod check --static` is quicker, and it is not the gate.
`dod --version` prints the version, as in `dod 1.2.3`.
