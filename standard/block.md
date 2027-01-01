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
