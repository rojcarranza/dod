---
name: dod
description: Take a change to done with dod, from its first report to one pull request that the owner can approve. Use it to run or pass the gate (`dod check`), to mend what a dod report lists, to find why a test fails at random, or to test a change's tests by mutation.
---

# /dod

dod judges a project by one written standard, and `dod check` ends with `pass` or with what is left to fix.
You take the change from its first report to one pull request that the owner can approve.
The program decides, and you do not. Where its words and this page differ, follow the program.

## The loop

1. **See where you stand.** Run `git status --short --branch`.
   On main, start a branch with `git switch -c <name>`.
   Leave edits that you did not make as they are, and ask the owner about them.
   Run `git remote get-url origin`. When its address is not on github.com, read [Where the project is not on GitHub](#where-the-project-is-not-on-github) first.
2. **Run the gate.** Run `dod check`. It builds the project and runs its tests, so give it the longest time limit your app allows.
   - Exit code 0: it ends with `pass`. Go to step 6.
   - Exit code 1: something is left to fix. Go to step 3.
   - Exit code 2: dod could not judge. Its last lines say why. Mend that, and run it again.
3. **Get your orders.** Run `dod show handover`, and read all of it once.
   It lists each gap with its place, its cause, what to write and the command that shows it is done.
   Where dod cannot keep its report, as in a sandbox, `dod check` prints this at the top instead.
4. **Mend one gap at a time, from the top down.** After each one, run the command at its "done when".
   Run `git add <file>` for each new file, since dod reads only what Git knows.
   A line that starts with `· waiting` names what the next round will look at.
   For each test that you write:
   - Run it and see it fail before you go on. For code that is there already, break the line it is for, run it, and put the line back.
   - Show all that the issue's line says, and not one example of it. Where the code has a limit, try a value on each side of it.
   - Where the project writes down a rule, name the test that holds it beside the rule.
5. **Commit, and go back to step 2.** Run `git commit` under the name that Git has already, with the issue in the message, as in `Closes #123`.
   dod reads the issue from the commits.
6. **Open one pull request.**
   - Run `git diff origin/main...HEAD`. The owner approves all of it, so the title and the body tell all of it, and not only what you mended.
   - Write the body to a file: what changes for the users, why, the issue, and the last line of `dod check`.
   - Run `git push -u origin HEAD`, and then, on GitHub, `gh pr create --title "<what the branch changes>" --body-file <file>`.
     When the branch has a pull request already, the push brings it up to date. Never open a second one.
   - On GitHub, run `gh pr checks --watch`. When a check fails, go back to step 2.
7. **Stop.** Give the owner the link, and tell them what you mended and what you could not show. The owner reads it and merges it. You never do.

### Where the project is not on GitHub

dod reads such a project, as on Bitbucket, with plain Git.
It sees no issue there and no merge rule, so `dod check` always refuses and never ends with `pass`.
The loop stays the same but for this:

- **Step 2.** Run `dod report` in place of `dod check`, each time. It ends with 0 whatever it finds, so read the line that starts with `not done`: `0 to fix` there takes you to step 6, and any other number to step 3.
- **Not read.** The line that starts with `· not read` names the rules that dod cannot read there. They are no gaps, so mend nothing for them, and never call the change done because of the rest. Tell the owner which ones they are.
- **Unknown.** With a line that starts with `· unknown`, dod did not learn whether the branch is behind main. Run `dod show proven merge` and tell the owner the reason it gives.
- **The request.** Ask the owner for the text of the issue, and hold the change against it yourself, line by line. Name its key in the commit, as in `ABC-123`.
- **Step 6.** Write the title and the body, with the line that starts with `not done` in place of the last line of `dod check`, and run `git push -u origin HEAD`. Git may print an address that opens a pull request. Give the owner that address or the branch's name, with the title and the body, and stop there.

### How many rounds to expect

A round is one run of `dod check`.
dod runs the tests in stages and stops at the first one that fails, so what a later stage finds shows only once the earlier ones pass.
Expect three to six rounds for a change with gaps in several stages, the round that passes included. That is what the recorded runs took.
A change with nothing to fix takes one.

### When to stop and ask the owner

Say what you found and what you need, and wait for the answer, when:

- No issue asks for this change, or its lines name no test. Propose the lines, and never write them into the issue yourself.
- A gap would need an exception. The owner names its issue and its end date.
- A tool is missing or is another release than the project pins. Ask before you install anything.
- Your app's sandbox refuses a command, such as for the network or for `.git`. Ask to run that one outside it.
- The only way you see is a looser setting, or a test or a check less.
- A secret is in the project. Its owner has to replace it, since taking it out of the files does not take it back.
- The same gap still stands after two different fixes.

## What to read

Read little, and read it once.

| What | How |
|---|---|
| This page, and the project's `AGENTS.md` | Once, whole, before you start |
| The issue: on GitHub, `gh issue view <number>` | Once, before the first fix |
| `dod show handover` | Once a round, whole |
| A file that a gap names | The part around the line it names, before you edit it |
| The output of a failed test | From the first failure on |
| The rest of the code | Search only: `git grep -n '<word>'` |
| Lock files, generated files and the whole `dod show all` | Search only |
| [dod's own documents](https://github.com/rojcarranza/dod/blob/main/docs/usage.md) | Search only, when the hand-over does not say how to write something |

## Rules you follow

No program checks these yet. They hold all the same, and you must follow each one:

- a failing test comes before the code: Write the test first, and see it fail for the reason you expect.
- evidence comes before a claim: Say that something works only after you ran it.
- the cause comes before a fix: Find out why something fails before you change it, and never retry until it passes.
- a lesson becomes a lint step or a test before a written rule: Turn a mistake into a check that a program runs, and write a rule only where none can.
- secrets live in a named store, never in the project: Keep each secret in a store, and name the store in the rule file.
- a project that needs crash reports has them: Decide whether the project's users need crash reports, and set them up where they do.

## What you never do

- Never lower a setting. No limit and no option of a tool gets looser so that a change passes.
- Never delete or empty a test. One that fails names something to mend, and it keeps what it checks.
- Never edit the standard's block in `AGENTS.md`. `dod block` prints its words, and they are taken over whole.
- Never skip the gate. Nothing that `dod check` refuses is merged, and no hook or job is passed by.

## A test that fails at random

It has a cause, and you find it before you change anything.
Never add a retry or a sleep, never raise a time limit, and never run it again until it passes.

1. **Keep the whole output of the run that failed.** It names the input or the seed.
2. **Run that same failure again,** and go on only once it fails each time:
   - proptest prints a line that starts with `cc`, and the file where it saved it. The test tries that input first from then on. If the failure came from another computer, write the `cc` line into that file yourself.
   - dod runs proptest from a seed of its own. `PROPTEST_RNG_SEED=1 PROPTEST_CASES=256 cargo nextest run <test>` tries the same inputs.
   - `dod prop <file>` prints a command that runs a script on the failed input again.
   - bolero prints the input that failed. Write it into a unit test as it stands.
   - Hypothesis prints `Falsifying example`. Put those values over the test as `@example(...)`, so that every run tries them.
   - A test that draws its own numbers needs its seed printed and read back. Add that first.
3. **With no input or seed to blame,** run it until it fails: `cargo nextest run --stress-count 200 <test>`, or `for i in $(seq 200); do bats --filter '<test>' <file> || break; done`, or the same around `pytest <file>::<test>`.
   It stops at the first failure. Then look at what differs between two runs: the clock, the order of the tests, a file or a port that two tests share, or a thread that nothing waits for.
4. **Say the cause in one sentence.** Then write a test that fails each time for that cause, mend the cause, and see the test pass.
   Commit the file with the `cc` line, so that the input is tried in every run.
5. **If you cannot find it,** tell the owner what you ran and what you ruled out. Do not hide it.

## Test the tests by mutation

Only when the owner asks. It refuses nothing, and `dod check` does not wait for it.
It puts small faults into the lines that the change touched, and runs the tests on each one.
It is for Rust. dod names no such tool for Shell or Python.

1. Commit, and see `dod check` end with `pass`.
2. Run `cargo mutants --version`. If it is missing, ask before you install it with `cargo install --locked cargo-mutants`.
3. Run this from the project's root. It works in a copy, and writes only into `target`, which Git ignores:

   ```sh
   mkdir -p target/mutation
   git diff --output=target/mutation/change.diff origin/main...HEAD
   cargo mutants --in-diff target/mutation/change.diff --output target/mutation --test-tool nextest
   cat target/mutation/mutants.out/missed.txt
   ```

4. Each line of `missed.txt` is a fault that no test noticed. Write a test that fails with the fault and passes without it.
   Where the fault changes nothing that anyone could see, write no test, and say so.
5. Read `target/mutation/mutants.out/caught.txt` too. The tool tries few kinds of fault, and none inside a macro such as `format!`.
   Where it left out a line that decides something, break that line by hand and see a test fail.
6. Run step 3 again, and then `dod check`. Tell the owner how many faults were tried, caught and missed, which ones you left, and what was never tried.

## What dod checks

- **rule file**: `AGENTS.md` is the project's one rule file for coding agents, and it holds the standard's block word for word between its two markers.
- **tests run**: The rule file names at least one command for each test layer that the project needs: static, unit, integration, property, end-to-end, model and fuzz, and smoke and contract once it has a program, a script or a package for a registry.
- **honest tests**: No test is focused or retried, and each skip or expected failure names its reason, an issue and an end date.
- **fixes bring tests**: A change to code changes a test too.
- **coverage**: Tests run the lines that a change adds or edits.
- **format**: The code is laid out as its language's own formatter writes it.
- **lint**: A change adds no finding of the linter, and no function over 100 lines.
- **types**: The code builds with no type error, in a language that has types.
- **files**: Code files stay small, and no built binary is kept in the project.
- **secrets**: No password, key or token is in the project's files.
- **proven merge**: What reaches main has passed the gate together with all of main.
- **exceptions**: Each silenced check or skip says which issue ends it, and when.
- **what was asked for**: A change names its issue, and each acceptance line in that issue names a test.
- **release**: A new version tells its users what changed and how to go back.

## What dod does not check yet

Tell the owner when one of these is at stake in the change, since a `pass` says nothing about it:

- **documents**: The README, the vision and a decision log are there, and a public project has a license and a security contact.
- **dependencies**: The lockfile is tracked, install scripts are known, and no dependency has a known vulnerability.
- **workflow files**: The host's workflow files hold no unsafe pattern.
- **agent guard**: A guard refuses an agent's destructive commands, hook skips and reads of secret files.

## Commands

| Command | What it does |
|---|---|
| `dod check [--static] [--json <file>]` | Judges the project. `--static` runs only the checks that need no test, and is no gate |
| `dod report [--json <file>]` | Judges the project the same way, and always ends with 0 |
| `dod join [--own <system>] [--json <file>] <folder or file>...` | Gives one answer for the results of several systems |
| `dod release <tag>` | Judges the checked-out commit as the release of that tag |
| `dod show [<number, rule, file, noted, rules, handover, comment or all>]` | Opens a part of the last report. It judges nothing |
| `dod prop [--bytes] <file or folder>...` | Runs property or fuzz tests that are scripts |
| `dod block` | Prints the standard's block for `AGENTS.md` |
| `dod --version` | Prints the version of dod |

Exit code 0 means nothing refused, 1 that something did, and 2 that dod could not judge.
