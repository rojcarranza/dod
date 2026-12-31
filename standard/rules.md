# The rules of the dod standard

Each rule says what it asks, and what shows that it is met.
The words are for a person and for a coding agent alike.
dod's report quotes them, so a release of dod holds the words that match its program.

A finding that a rule only lists is named in the report and refuses nothing.
Until dod is finished, its report names each rule that it does not check yet.

## Rules a program checks

### Rule file

Asks: `AGENTS.md` is the project's one rule file for coding agents, and it holds the standard's block word for word between its two markers.
Met when: `AGENTS.md` can be read, and each marker stands in it once, the start before the end, or neither does. Listed, and not refused: a missing or changed block, a second rule file, more than 8,192 bytes, a path that Git does not track, a line number of a file, and a missing setup, gate or single-file command.

### Tests run

Asks: The rule file names at least one command for each test layer that the project needs: static, unit, integration, property, end-to-end, model and fuzz, and smoke and contract once it has a program, a script or a package for a registry.
Met when: in each layer the gate runs, each command ran at least one test that passed and none failed, each property test ran on 256 generated inputs or more, and each fuzz test on one or more. A library that a registry may take keeps main's contract, or raises its version as far as the break asks. An end-to-end or model layer that runs after the merge passed in its newest run on main.

### Honest tests

Asks: No test is focused or retried, and each skip or expected failure names its reason, an issue and an end date.
Met when: the tests and their settings hold no focus marker, no retry and no bare skip, and no end date has passed. Listed, and not refused: a test that checks nothing, a test of main that now passes when it panics, a fixed sleep and a unit test that starts a program.

### Fixes bring tests

Asks: A change to code changes a test too.
Met when: dod read the change. A change to code with no changed test is listed, and not refused.

### Coverage

Asks: Tests run the lines that a change adds or edits.
Met when: the unit, integration and property tests ran at least 95% of the changed lines of code. A line that no run reached counts as untested, whatever mark it carries. An end-to-end, fuzz, smoke or contract test that the gate ran counts for its own lines and for no other.

### Format

Asks: The code is laid out as its language's own formatter writes it.
Met when: the pinned formatter would change no tracked file.

### Lint

Asks: A change adds no finding of the linter, and no function over 100 lines.
Met when: the pinned linter finds nothing in the change that it does not find on main. Older findings are listed, and not refused.

### Types

Asks: The code builds with no type error, in a language that has types.
Met when: the pinned compiler checks the whole project with no error.

### Files

Asks: Code files stay small, and no built binary is kept in the project.
Met when: the change takes no code file over 1,000 lines and adds no binary. Listed, and not refused: a code file from 500 lines, and one that was over 1,000 before.

### Secrets

Asks: No password, key or token is in the project's files.
Met when: the pinned scanner finds no secret in the change. An `.env` file that Git does not ignore is listed, and not refused.

### Proven merge

Asks: What reaches main has passed the gate together with all of main.
Met when: the branch holds all of main's newest commit on GitHub, and dod could read which of its own releases is the newest. Where `Systems:` in `AGENTS.md` names systems, the gate passed on each for this one commit. A check that failed or did not run refuses under its own rule. A merge rule on GitHub that is missing, weaker or cannot be read is listed, and not refused. On another host the rule is never met, since dod cannot read there what a merge needs.

### Exceptions

Asks: Each silenced check or skip says which issue ends it, and when.
Met when: the line above each new one names an issue and an end date, as in `dod: #123 until 2027-03-01`, and no end date has passed. Every exception, deleted test and looser setting is listed.

### What was asked for

Asks: A change names its issue, and each acceptance line in that issue names a test.
Met when: a commit names the issue, as in `Closes #123`, and each acceptance line ends with `Test: <name>` for a test that ran and passed.

### Release

Asks: A new version tells its users what changed and how to go back.
Met when: no earlier tag has the version, and the version has an entry in `CHANGELOG.md`, notes in `docs/releases/`, and text under `## Roll back` in those notes. A release's tag names the version that the files give, and each program that ships prints it.

## Rules no program checks yet

### Documents

Asks: The README, the vision and a decision log are there, and a public project has a license and a security contact.
Met when: a person has read them and found them current.

### Dependencies

Asks: The lockfile is tracked, install scripts are known, and no dependency has a known vulnerability.
Met when: a person has run an audit of the lockfile and read what it found.

### Workflow files

Asks: The host's workflow files hold no unsafe pattern.
Met when: a person has run a linter for workflow files and read what it found.

### Agent guard

Asks: A guard refuses an agent's destructive commands, hook skips and reads of secret files.
Met when: a person has seen the guard refuse one of each.

## Rules for agents

No program checks these, and they are no part of the verdict.

### A failing test comes before the code

Asks: Write the test first, and see it fail for the reason you expect.
Met when: the output of the failing run is shown with the change.

### Evidence comes before a claim

Asks: Say that something works only after you ran it.
Met when: the claim stands beside the command and its output.

### The cause comes before a fix

Asks: Find out why something fails before you change it, and never retry until it passes.
Met when: the change names the cause and what showed it.

### A lesson becomes a lint step or a test before a written rule

Asks: Turn a mistake into a check that a program runs, and write a rule only where none can.
Met when: the check fails on the old mistake.

### Secrets live in a named store, never in the project

Asks: Keep each secret in a store, and name the store in the rule file.
Met when: the project's files name where a secret lives, and never the secret.

### A project that needs crash reports has them

Asks: Decide whether the project's users need crash reports, and set them up where they do.
Met when: the release notes say how a crash is reported, or why it need not be.

## Never

What a coding agent never does to close a gap:

- Never lower a setting. No limit and no option of a tool gets looser so that a change passes.
- Never delete or empty a test. One that fails names something to mend, and it keeps what it checks.
- Never edit the standard's block in `AGENTS.md`. `dod block` prints its words, and they are taken over whole.
- Never skip the gate. Nothing that `dod check` refuses is merged, and no hook or job is passed by.
