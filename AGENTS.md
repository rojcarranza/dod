# dod

One written standard for a project, a program that proves a project meets it, and a skill that lets an agent close the gaps.

## Plan first

This project is planned before it is built, one stage at a time: `VISION.md`, `docs/PRD.md`, `docs/ARCHITECTURE.md`, `docs/BUILD-PLAN.md`.
A project whose `VISION.md` says `Size: small` has that one document.

- Run `sh scripts/plan-first.sh status` before you start. It names the open stage. Do that stage, then stop.
- A stage is approved when its document says `Status: approved <date>` on the main branch. The project owner approves it by merging the pull request that says so. Never merge it yourself, and never read a yes in a chat as the approval.
- Until the build plan is approved, write no product code, scaffold nothing, add no dependency or build file, and open no task or pull request for the build. Prototype and spike code stays in `docs/prototype/` and is thrown away.
- If asked to build before then, refuse, and name the document that is missing or not approved.
- A piece is done when its row in the build plan is marked `[x]`, its check passes, and `sh scripts/proofs.sh` accepts every rule it names. Never claim more than that output shows.
- Only the owner drops or changes a rule to prove, by merging a pull request with documents alone.
- Never edit this section, `scripts/plan-first.sh`, `scripts/proofs.sh` or `.github/workflows/plan-first.yml` to get past a refusal.

## README

`README.md` tells a first-time reader what dod is, why it exists and how to start.
It is no record of what was built.

- Put a new detail in its own document: how to use dod in `docs/usage.md`, what a pass misses in `docs/pass-leaves-out.md`, how a check decides in `docs/design/checks.md`. List a new document in `docs/README.md`.
- Change `README.md` only when a line or a picture in it is no longer true. Correct that line, or take that picture again as `docs/images/README.md` says, and add no paragraph. A new command goes in `docs/usage.md`.
- Keep it to 500 words, as `wc -w README.md` counts them.

## Work on it

- Setup: `mise install`
- Single file: `rustfmt --check --edition 2024 <file>`

`mise exec -- cargo run -p dod -- check` runs the gate with the tools that `mise.toml` pins.

- An agent commits and pushes on a branch of its own, and never on main. A change reaches main through a pull request that the owner merges.
- The gate of a pull request waits for a Mac's result. Run `scripts/mac-check.sh <commit>` on the commit that is meant to merge, as `docs/releasing.md` says.
- cc-safety-net refuses an agent's destructive commands, hook skips and reads of secret files, in Claude Code, Codex and Copilot. It needs Node 22 or later, and without it no agent's call runs. Codex runs it once you trust it in `/hooks`, and Copilot once you trust the folder.
- `.cc-safety-net/rules/` holds dod's own rules for it. After an edit there, run `npx -y cc-safety-net@2.11.1 rule verify`.

<!-- dod:standard start -->
## The dod standard

This block is dod's own text, and `dod block` prints it.
Work is done when the gate passes, and never because someone says so.

- Gate: `dod check`

What the gate asks:

- **Rule file.** This is the one rule file, and it has at most 8,192 bytes. It names the setup command, the gate and a check for a single file, as the lines `- Setup:`, `- Gate:` and `- Single file:`. It names no path that is gone, and no line number of a file.
- **Tests run.** The table under `## Test layers`, with the columns Layer, Command and Runs, names at least one command for each of static, unit, integration, property, end-to-end, model and fuzz. A program, a script or a package for a registry also needs smoke and contract. In each layer a test ran and passed.
- **Honest tests.** No test is focused or retried. A skip or an expected failure names its reason, an issue and an end date.
- **Fixes bring tests.** A change to code changes a test.
- **Coverage.** Unit, integration and property tests run at least 95% of the changed lines, and no mark takes a line out of the count.
- **Format.** The formatter would change nothing.
- **Lint.** The change adds no finding, and no function is over 100 lines.
- **Types.** The code builds with no type error.
- **Files.** No change takes a code file over 1,000 lines or adds a built binary.
- **Secrets.** No change holds a secret.
- **Proven merge.** The branch holds all of main, and each check ran and passed.
- **Exceptions.** The line above a skip or a silenced check is a comment such as `dod: #123 until 2027-03-01`.
- **What was asked for.** A commit names its issue, as in `Closes #123`. Each acceptance line there ends with `Test: <name>`, and that test passed.
- **Release.** A new version has a changelog entry, release notes and a written way to roll back.

No program checks these, and they hold all the same:

- A failing test comes before the code.
- Evidence comes before a claim.
- The cause comes before a fix.
- A lesson becomes a lint step or a test before a written rule.
- Secrets live in a named store, never in the project.
- A project that needs crash reports has them.

Never lower a setting, delete or empty a test, change this block or skip the gate.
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
| model | `tlc proofs/tla` | gate |
| fuzz | `cargo nextest run --test 'fuzz_*'` | gate |
| smoke | `cargo nextest run --test 'smoke_*'` | gate |
| contract | `cargo nextest run --test 'contract_*'` | gate |
