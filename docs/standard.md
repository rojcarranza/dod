# The dod standard

Status: draft

What each control asks, what holds it and which tool does the work. The decisions behind it are in [idea.md](idea.md).

## How a control is held

| Way | What it does | Count |
|---|---|---|
| Gate | refuses a push. **Dec 22, 2026:** on a public project it refuses the merge and not the push, as the owner let stand | 15 |
| Gate or the host's check | each project's owner decides which: T10 and T14 | 2 |
| Guard | refuses an agent's command | 5 |
| Report | checked and counted, never refuses | 19 |
| Rule for agents | the agent must follow it. No program checks it, and it is no part of the verdict | 5 |

The rules for agents are S3 and A1 to A4. The kind replaced guide on Dec 22, 2026, on the owner's answers.

## The controls: 42 in 9 areas and 4 rules on how the agent works

Who does the work: an existing tool alone 11, a tool with dod 9, dod alone 21, words in the skill 5.
40 of the 42 controls cite an outside standard or tool. S3 and G2 rest on the owner's words alone.
T13 to T15, G3 and G4 joined on Dec 19, 2026, when the owner chose all six test layers. T9 became a gate control the same day, since a missing layer is a fail. T10 and T14 are held by the gate or by the host's check after the merge. The owner answered on Dec 21, 2026: every project has all six layers, the gate runs four of them, and each project's owner decides where and when the end-to-end and model layers run.

OSPS IDs name requirements of the OpenSSF security baseline. A removed ID is not used again. No control has the ID T11, and none takes it.

### Files and instructions

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| F1 | One rule file, AGENTS.md, and CLAUDE.md is one line pointing to it. | report | The AGENTS.md convention, which Codex and Copilot read; agentready tier 1 | dod reads the files |
| F2 | The rule file stays within its budget, every path it names exists, and the standard's own block matches word for word. | report | [The article](https://blog.kunchenguid.com/p/your-agentsmd-is-a-neural-net); agentready: keep it concise and link out | dod counts words and paths |
| F3 | removed: The rule file is trained from real sessions, and the report shows the last pass. | - | removed by the owner | backpass is not asked of a project |
| F4 | The README says what the project is and gives the first command. Every path it names exists. | report | agentready tier 1, README structure; OSPS-DO-01.01 | dod reads the file |
| F5 | The project's vision is written with the vision skill, and the owner approved it. | report | The owner's ruling; kunchenguid/vision; spec-kit's constitution file | the vision skill, which dod does not install. `[NEEDS CLARIFICATION: how the vision skill is installed]` |
| F6 | A public project has a licence file and a security contact. | report | OSPS-LE-03.01 and OSPS-VM-02.01, level 1; Scorecard License and Security-Policy | dod reads the files |
| F7 | The rule file names the setup command, the gate and one fast check for a single file. | report | agentready tier 1, single-file verification; exadel's areas 2 and 10 | dod reads the rule file |
| F8 | The project keeps a decision log. Each record has a date and a status, and a replaced record names the one that replaces it. | report | The answer to question 19; agentready: architecture decision records; Michael Nygard, 2011 | dod reads the records |

### Tests

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| T1 | Tests run in the gate with one command. | gate | OSPS-QA-06.01, level 2; agentready tier 1; Scorecard CI-Tests | the project's own test runner |
| T2 | No focus marker, and no skip without a condition and a reason. Skips on a condition are counted. An expected failure counts like a skip: it has a reason, and it fails the run when the bug is fixed. | gate | eslint-plugin-jest and Playwright refuse focus markers; the idea refuses skips; the answer to question 8; porism's known violations; the runners' own strict expected-failure marks (pytest `xfail_strict`, Swift Testing `withKnownIssue`) | the runner's own skip and expected-failure counts, and a lint rule where one exists |
| T3 | No retry setting in any test tool. | gate | The idea; Google: tests lose value near 1% flakiness. Stricter than Playwright's starter | dod searches the settings |
| T4 | Every test asserts, none sleeps a fixed time, and unit tests start no program. In the first version all three are listed and not refused, as the owner let stand on Dec 22, 2026. | gate | eslint-plugin-jest expect-expect; Playwright no-wait-for-timeout; Google's small tests | the lint plugin in JavaScript, dod's search elsewhere |
| T5 | Unit tests run apart from integration tests, in under 60 seconds. | report | Bazel's short timeout of 60 seconds; Google's test sizes | dod reads the unit command and its time |
| T6 | removed: The whole suite runs nightly on the main branch. | - | removed by the owner | no rule asks for a nightly run on main |
| T7 | removed: A test picker runs only the tests a change reaches. | - | dropped in the outside look | no outside standard asks for it, and each ecosystem's own picker follows imports where dod matched names |
| T8 | Mutation testing runs on changed code, on demand. After the first version it gets a pass or fail of its own, as the owner asked on Dec 22, 2026. | report | The owner's answer; cargo-mutants --in-diff; Stryker's incremental mode | cargo-mutants, mutmut, muter, gremlins |
| T9 | The rule file names all six test layers, with at least one command each: static checks, unit, integration, end-to-end, property and model. Each command has at least one test that ran and passed. A missing layer is a fail. | gate | The owner's answers of Dec 15 and Dec 19; the article's six layers; The Practical Test Pyramid's layers; Google's test sizes | dod reads the rule file, runs each command and reads the runner's own report |
| T10 | The end-to-end layer has at least one test through the project's real surface. The project's owner decides where it runs, before the merge or on the host after it. | gate or the host's check | The owner's answers of Dec 15 and Dec 19; the article's end-to-end layer | dod runs the end-to-end command and counts its tests |
| T12 | A fix that changes code also changes a test. One that does not is listed. The program cannot tell a fix from a feature, so every change to code with no changed test is listed. | report | OpenSSF's silver badge asks it for at least 50% of fixed bugs; the owner's test rules | dod reads the change |
| T13 | The property layer has at least one passing property test. It replays its saved failures first and runs on a fixed seed in the gate. | gate | The article's fifth layer; proptest saves and replays failures; Hypothesis's CI profile; fast-check's seed | the property tool's own runner, and dod reads its report |
| T14 | The model layer has at least one model. Each run gives the verdict it declares, and at least one run must fail on purpose. The project's owner decides whether the gate holds it or the host's check after the merge. `[NEEDS CLARIFICATION: how the model checker is pinned]` | gate or the host's check | The article's sixth layer; porism's declared verdicts and negative controls; tlaplus/Examples' manifest of expected results | the model checker's exit status, and dod reads each run's declared verdict |
| T15 | A new or changed test fails on main's code. One that passes there is listed. Later: it adds a program job. | report | SWE-bench: a fix counts only when the tests that failed before now pass | dod copies main, adds the changed tests and expects a failure |

### Coverage

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| C1 | The gate's test run, over the unit, integration and property layers, writes a coverage file. | report | agentready tier 1, test execution and coverage | each language's coverage tool |
| C2 | A change is refused when under 95% of its changed lines are covered. 100% is printed as the target. No line is marked as needing no test: up to 5% untested is the only allowance, as the owner answered in question 20 on Dec 20, 2026. The floor is fixed, and no setting lowers it. A changed line that no build holds counts as untested. The owner answered both on Dec 22, 2026. | gate | The owner's answers; diff_cover's fail-under; SonarQube: 80% on new code; Google: 90% per commit | diff_cover's method on each tool's coverage file |
| C3 | Whole-project coverage is printed and may not fall. **Dec 22, 2026:** it is printed and compared with nothing, because the job of comparing it with main is cut below, and the owner let that stand. | report | Google's project bands of 60, 75 and 90% | dod compares two numbers |

### Lint, format and types

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| L1 | A format check for each language. | gate | Each language's own formatter; hk and megalinter run the same ones | the formatter |
| L2 | A linter for each language. Today's findings are listed and new ones refused. | gate | SonarQube: no new issues; PHPStan's baseline file; ESLint's suppressions file | the linter, and its own list where it has one |
| L3 | A type check and a build where the language has them. | gate | agentready's heaviest attribute, at 8%; the article's first layer, types, lint and build | the compiler, or mypy, pyright or ty; the build command |
| L4 | Markers that silence a check are counted, and every setting looser than the standard is listed. | report | agentready: at most 5 per 1,000 lines | dod counts them |

### Code limits

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| M1 | No code file over 1,000 lines, with a warning from 500. | gate | The idea; pylint's default of 1,000; SwiftLint errors at 1,000; agentready: no file over 1,000 | dod counts lines |
| M2 | Function length is held by the linter's own rule. Where no linter has one, as for Shell, dod counts a function's lines itself, as the owner answered on Dec 22, 2026. **Dec 26, 2026:** dod counts Swift's too, because SwiftLint's rule passes over computed properties. **Dec 29, 2026:** and Rust's beside clippy, because clippy's count ends at a text such as `"src/*"` and leaves out a closure that no function holds. By the same answer such a closure counts as a function. | gate | The idea; clippy, ruff, SwiftLint and golangci-lint each ship one | the linter, or dod's own count |

### Secrets

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| S1 | No secret in a commit: one dedicated scanner in the gate, and .env files ignored. In the first version an .env file that git does not ignore is listed and not refused, as the owner let stand on Dec 22, 2026. | gate | OSPS-BR-07.01, level 1; gitleaks ships 222 rules; the answer to question 10 | betterleaks or gitleaks, and GitHub's push protection on public projects |
| S2 | An agent is refused reading secret files or putting a secret on a command line. | guard | The idea; cc-safety-net; exadel caps its guardrail score on an unguarded secret file | the guard |
| S3 | Secrets live in a named store, never in the project. The owner answered on Dec 22, 2026 that this is a rule for agents, outside the verdict: no program proves where secrets live. | rule for agents | The idea: no secrets stored | words in the skill and the hand-over |

### Security scans

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| X1 | Dependencies are audited for known vulnerabilities when a lockfile changes and when the report runs. | report | Scorecard Vulnerabilities, high risk; SonarQube's gate for agent-written code | osv-scanner, chosen earlier |
| X2 | Workflow files are linted for unsafe patterns. | report | OSPS-BR-01.01, level 1; Scorecard Dangerous-Workflow, critical | zizmor, chosen earlier |
| X3 | The lockfile is committed, install scripts are listed, and a new version waits one day. | report | OSPS-QA-02.01, level 1; agentready tier 1; pnpm's default of one day | dod reads the files and settings |
| X4 | No built binary is committed. | gate | OSPS-QA-05.01, level 1; Scorecard Binary-Artifacts, high risk | dod checks added files |
| X5 | The host protects the main branch: no force push, no deletion, and one required check on a branch that holds all of main, where the plan allows. | report | OSPS-AC-03.01, level 1; Scorecard Branch-Protection, tiers 1 and 3; the TLA+ model | the host's own rules, read with a sign-in. On a public GitHub project a ruleset reads without one, and classic branch protection does not |

### Agent guard

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| G1 | One guard for every agent refuses hook skips, force pushes, destructive commands and secret reads. | guard | cc-safety-net guards 16 agent programs; agentready: agent hooks always run | cc-safety-net where installed, plus dod's own rules |
| G2 | Each project sets who may commit and push: the agent through the gate, or only a person. | guard | The owner's rule for work projects | the guard |
| G3 | An agent's edit to an end-to-end test is refused until the owner says yes. Once the project passes all six layers, the same holds for every test file. Later. | guard | The article: "don't change the test, just make this pass", with a hook that stops the agent changing tests without asking; Claude Code, Codex and Copilot hooks can refuse an edit; the owner's answer of Dec 19 | the guard |
| G4 | The fast check runs when an agent's turn ends. Later. | guard | The article's second hook; the same three agents have a hook at turn end | the guard |

### Gate and proof

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| W1 | One gate command, and a push needs proof for its exact tree. Where main and the change set a check differently, the stricter setting counts. | gate | OSPS-QA-03.01, level 2; git-branchless keys its results by tree; an earlier choice of the default branch; the TLA+ model | dod |
| W2 | Each project names where its proof lives: a check the host requires, or this computer. With this computer, the report lists the ways round it. | report | Git's own FAQ; agentready: CI is the one check that can't be skipped | the host's required check, or dod's record |
| W3 | removed: Every path the README and the architecture document name exists. | - | dropped in the outside look | folded into F2 and F4 |

### How the agent works

| ID | Control | Held by | Backed by | Done by |
|---|---|---|---|---|
| A1 | A failing test comes before the code. | rule for agents | superpowers; spec-kit's Article III | words in the skill |
| A2 | Evidence comes before a claim that work is done. | rule for agents | superpowers: no completion claims without fresh evidence | words in the skill |
| A3 | A root cause comes before a fix. | rule for agents | superpowers: no fixes without root cause investigation | words in the skill |
| A4 | A lesson becomes a lint step or a test before it becomes a written rule. | rule for agents | compound-engineering's ce-compound: the cheapest durable form first | words in the skill |

The owner answered on Dec 21, 2026 that no rule is advice, and that a rule no program can check stays as a rule for agents to follow. On Dec 22, 2026 the owner answered how such rules are shown: the report and the hand-over each list them in a section of their own, marked as not checked. They are no part of the verdict.

## The eight kinds of check the owner asked about

The owner answered question 11 on Dec 15: test layers a project declares (T9) and one functional test (T10) join the standard. Contract tests as a requirement, host code scanning and a policy engine stay out.
The owner changed that answer on Dec 19, 2026: all six layers of the article are required in every project (T9), with end-to-end tests (T10), property tests (T13) and a model (T14) among them. Contract tests stayed optional until Dec 22, 2026, when the owner asked for a whole pre-production list of tests. The rows below say what was read on Dec 15 and give the outcome as it stands now.

| Kind | What popular, credible sources say | In the standard today | Outcome |
|---|---|---|---|
| Format check | Each language ships a formatter with a check mode. hk and megalinter run the same ones. | in: L1, a gate. | Nothing to add. |
| Type check | agentready weighs type annotations highest of its 30 attributes, at 8%. | in: L3, a gate where the language has one. | Nothing to add. |
| Static analysis | clippy, ruff, golangci-lint, SwiftLint and shellcheck find bugs without running code. Scorecard rates security static analysis medium. OpenSSF's baseline asks for it at level 3. | in: L2, a gate on new findings. | L2 names each linter's security rules, such as ruff's S group. The host's scanner stays out, as the owner answered. |
| Component tests | The Practical Test Pyramid says test names are not settled. One team's component test is another's integration test. Google names sizes by what a test may touch. | in: T9, inside the unit layer. | Joined on the owner's answer. It runs beside the unit tests while it stays in memory. |
| Policy validation | conftest (3,319 stars) and checkov (9,225) test configuration and infrastructure files against a written policy. | half in: dod's own check is policy validation for a repository. zizmor (X2) does it for workflows. | No policy engine, as the owner answered. |
| Integration tests | Google suggests about 80% unit tests, 15% integration tests and 5% end-to-end tests. | in: T5 and T9. | Joined on the owner's answer, and since Dec 19 required as a layer, on real services. |
| Contract tests | Pact tests an interface from its consumer's side. buf (11,563 stars), oasdiff and cargo-semver-checks refuse a breaking change to a published interface. | half in: T9, inside the integration layer where a project has one. | None was required until Dec 22, 2026. Since then one is required where a project publishes an interface. |
| Functional tests | The pyramid asks for very few tests that run the product from end to end. They are the slowest and the first to flake. | in: T9 and T10. | Joined on the owner's answer, and since Dec 19 required as the end-to-end layer, with at least one passing test. |

The gate runs the cheapest check first. It finishes the stage that fails, lists all of that stage's faults and runs no later stage, as the owner let stand on Dec 22, 2026: 1 static checks (format L1, linter L2, type check and build L3, limits and secrets), 2 small tests (unit and component), 3 medium tests (integration with any contract tests, and the property layer T13, while they cannot flake). Coverage of the change is judged after stage 3, over the tests of stages 2 and 3, as the owner answered on Dec 25, 2026. Mutation testing and the scans stay outside the gate. The end-to-end layer (T10) and the model layer (T14) run where each project's owner decides, before the merge or on the host after it, as the owner answered on Dec 21, 2026. `[NEEDS CLARIFICATION: how a project declares where each layer runs, and what the gate prints for a layer that runs after the merge]`
Layers are declared, not detected: the project names each of the six in the rule file with at least one command, and dod checks that each command runs, that at least one test ran and passed, and times it. A run that finds no tests is a fail. A project with no code of its own, such as a documents-only repository, is judged on the rules that still apply, such as secrets, as the owner answered on Dec 22, 2026. `[NEEDS CLARIFICATION: whether dod checks that the tests in the property layer are property tests, and how. The proposal is that it does not: the command the rule file declares for that layer settles it, and dod looks for no library's name]`

## Kinds of test

26 kinds were sorted: 9 in the standard already, 2 join every project, 7 join only where a project has the thing they test, 8 stay out. On Dec 19 property tests moved from the third group to every project, and the model layer (T14) joined as the sixth layer. On Dec 22, 2026 the owner asked for a pre-production list of tests, which moved user studies out of the last group and changed how some kinds below are held, as the next section says.

In already: unit, component, integration, contract, where declared, end-to-end, coverage of the change, mutation, on demand, static analysis, known-fault scans. Contract tests stayed optional, as answered in question 11, and mutation testing on demand, as answered in question 7, until the owner's ask of Dec 22, 2026.

| Kind | Who asks for it | Which project | How it is held |
|---|---|---|---|
| A test with each fix | OpenSSF's silver badge requires tests for at least 50% of the bugs fixed in the last six months. The owner's test rules ask for one too. | Every project | T12, new. A fix that changes code and no test is listed. Today's baseline passes: 26 of its 26 fixes changed a test file. |
| The gate on the merged result | GitHub's documents: checks "may fail after you merge your branch if there are incompatible changes with the base branch". The [model](prototype/model/README.md) found the same. | Every project | X5, changed. A branch must hold all of main before it merges. |
| Fuzz and property tests | Scorecard rates missing fuzzing a medium risk. Go has fuzzing built in, and Hypothesis does it for Python. | Every project, since Dec 19 | T13. Fuzzing of outside input was a command inside the property layer. Since Dec 22, 2026 a fuzz test is required where a project reads outside input. **Dec 26, 2026:** for Swift no library is required: a test takes a list of seeds, as [decision 0009](decisions/0009-swift-tools.md) records. |
| Race and memory checks | OpenSSF's silver badge requires a dynamic check for languages without memory safety. Go's race detector is one flag. | Go with goroutines, or unsafe Rust | T9, as a flag on the test command. |
| Data from the last release | No source read for this requires it. It is the proposer's addition. | One that keeps users' data | T9. One test opens a file the last release saved. |
| Starting what ships | Google calls it a deployment configuration test: if the real thing starts, the test passes. | One that ships an app or a package | T10 covers it when the end-to-end test runs the built product. Since Dec 22, 2026 a smoke test that starts what ships is required of such a project. |
| Each promised system | Google lists browser and device testing. | One that promises more than one system | T9, run on each system by the host. |
| A stated speed limit | Google lists performance, load and stress testing. | One that states a limit | T9. With no stated limit there is nothing to fail. After the first version each project states a limit, or dod proves that none applies, as the owner asked on Dec 22, 2026. |
| Random test order | Google: a test should assume little about the order tests run in. Go has a flag for it, off by default. | One whose runner offers it | T9, as a flag. Rust already runs tests in parallel. |

Stays out: exploratory testing, user acceptance, canaries and probers, failure drills, A/B traffic comparison, MC/DC coverage, crash and memory faults. These stay out. Most need people, real users or live traffic, so a program has nothing to pass or fail. The last two are SQLite's: its test code is 590 times the size of its product code. User studies were in this group until Dec 22, 2026: usability tests now join after the first version, as a rule outside the verdict. User acceptance here means sign-off by a person who tries the product. Acceptance tests that an issue names are the rule for what was asked for.

## The pre-production list, added on Dec 22, 2026

On Dec 22, 2026 the owner asked to add every kind of test on a pre-production list of 20 kinds. Nine were required in every project already. The owner then answered when the others join: acceptance tests with the rule for what was asked for, fuzz, smoke and contract tests in the first version, and seven kinds after it.

| Kind | Before Dec 22, 2026 | Since the owner's ask | Moment |
|---|---|---|---|
| Unit tests | Required: the unit layer, T9 | No change | first |
| Component tests | Required: inside the unit layer, T9 | No change | first |
| Functional tests | Required: the end-to-end layer, T9 and T10 | No change | first |
| Regression tests | Required: the gate runs the tests on each change, T1, and a change to code with no changed test is listed, T12 | No change | first |
| Property based tests | Required: the property layer, T13 | No change | first |
| Formal verification | Required: the model layer, T14 | No change | first |
| Coverage tests | Required: 95% of the changed lines, C2 | No change | first |
| Lint tests | Required: L1 and L2 | No change | first |
| Static analysis | Required: L2 and L3 | No change | first |
| Acceptance tests | Owed since Dec 21, 2026: each acceptance line in an issue names a test | Joins with the rule for what was asked for | first |
| Fuzz tests | T13: a command inside the property layer, and none was required | Required where a project reads outside input | first |
| Smoke tests | T10: covered only when the end-to-end test started the built product | Required where a project ships an app or a package | first |
| Contract tests | T9: optional, inside the integration layer | Required where a project publishes an interface | first |
| Mutation tests | T8: on changed code, on demand, with no pass or fail | A pass or fail of its own | later |
| Benchmark tests | T9: only where a project states a speed limit | Each project states a limit, or dod proves that none applies | later |
| Performance tests | T9: only where a project states a speed limit | The same as benchmark tests | later |
| UI/UX tests | T10: an end-to-end test through the screen, where a project has one | A check of the screen itself, where a project has one | later |
| Threat modeling | Not named | A document that dod reads: it exists and is current. No program checks that its threats are the right ones | later |
| Usability tests | Kept out, as user studies | A rule outside the verdict, because people do it | later |
| Penetration tests | Not named. The scans X1, X2 and S1 are the nearest | A rule outside the verdict, because people do it, and any scan the design finds | later |

The list places integration tests under deployment. dod already requires them before a merge, as one of its six layers. The list's part on testing in production is left out, because the owner's ask names the pre-production list only.

Usability tests and penetration tests need people, so no program can pass or fail them. By the owner's answer of Dec 21, 2026 such a rule stays outside the verdict, and done does not wait on it.

`[NEEDS CLARIFICATION: the control for each of the last ten kinds in the table: its ID, what holds it, the tool in each language, what it refuses, and the condition under which it does not apply. The design picks them, and the counts in this document change then]`

## Rules and program jobs

The list of controls is not what made the idea large. The program's own jobs were.

The 42 controls fold into 16 rules. T8, mutation testing, becomes a command in the skill, because it has no pass or fail. The owner chose which rules come first, in question 14. On Dec 22, 2026 two more rules joined the first version: what was asked for, and the release. Their controls are owed below, so this table still shows 16 rules, and the first version holds 14: the twelve marked first and those two. S3 left the rule file's rule the same day, when it became a rule for agents.

| Rule | What it says | Controls inside | Held by | Moment |
|---|---|---|---|---|
| Rule file | One short rule file names every command and holds the standard's block unchanged. | F1 F2 F7 | report | first |
| Tests run | All six layers have at least one command each, with at least one passing test, and the gate runs those that cannot fail on their own. | T1 T5 T9 T10 T13 T14 | gate | first |
| Honest tests | No focus marker, no bare skip and no retry. An expected failure counts like a skip. | T2 T3 T4 | gate | first |
| Fixes bring tests | A fix that changes code and no test is listed. A new or changed test that passes on main's code is listed too (T15, later). | T12 T15 | report | first |
| Coverage | 95% of the changed lines are covered. | C1 C2 C3 | gate | first |
| Format | Each language's formatter finds nothing. | L1 | gate | first |
| Lint | No new finding on a changed line, function length included. | L2 M2 | gate | first |
| Types | The type check and the build pass where the language has them. | L3 | gate | first |
| Files | No code file over 1,000 lines, a warning from 500, and no built binary. | M1 X4 | gate | first |
| Secrets | One dedicated scanner finds no secret. | S1 | gate | first |
| Proven merge | The gate passed on a branch that holds all of main, under the stricter of both settings. | W1 W2 X5 | gate | first |
| Exceptions | Skips, expected failures, silenced checks, deleted tests, looser settings and unproven claims are listed. | L4 | report | first |
| Documents | README, vision, a decision log, and a licence and security contact on a public project. | F4 F5 F6 F8 | report | later |
| Dependencies | Known vulnerabilities, the lockfile and install scripts. | X1 X3 | report | later |
| Workflows | Workflow files are linted for unsafe patterns. | X2 | report | later |
| Agent guard | One guard refuses secret reads, hook skips and destructive commands, and an edit to an end-to-end test without the owner's yes. It runs the fast check at turn end. | S2 G1 G2 G3 G4 | guard | later |

The program's own jobs, 13 in the full design and 6 in the first version the owner chose. `[NEEDS CLARIFICATION: whether six jobs are still enough with six layers; the property and model layers are commands the program runs like any other, so the proposal expects yes, and the design decides. The rules and kinds of test that joined on Dec 22, 2026 may add a job, such as reading a change's issue on the host]`

| Job | First version | Why it goes or waits |
|---|---|---|
| Run each pinned tool, and sort its result into pass, fail, does not apply, not run or stated | yes |  |
| Check each tool against its pin | yes |  |
| Read the project's own files: the rule file, its paths, file sizes, and the settings here and on main | yes |  |
| Judge only the changed lines, for coverage and for lint findings | yes |  |
| Read the change for skip markers, silenced checks, deleted tests and fixes with no test | yes |  |
| Print the report and the hand-over | yes |  |
| Keep lists of old findings for tools that have none | no | Cut. Judging only the changed lines does the same job, and coverage needs that code anyway. |
| Compare whole-project coverage with main | no | Cut. It mostly catches a deleted test, so the report lists deleted tests instead. |
| Write files with a command named apply | no | Cut. The [model](prototype/model/README.md) shows the loop ends whoever writes, so the agent can write and the program can only check. |
| Store a proof of each passed gate | no | Waits for the first private project, as chosen in question 16. A public project does not need it. **Dec 26, 2026:** piece 35 builds it. |
| Hold guard rules of its own | no | Waits. cc-safety-net refuses destructive commands and secret reads already. The guard's other rules are dod's own: one that refuses a push without a proof joins with the first private project (**Dec 26, 2026:** piece 35, as `dod guard`), and controls G2 to G4 wait with the Agent guard rule, which is later. |
| Run a change's new or changed tests against main's code (T15) | no | Waits. It is a report, and adds a job after the first version. |
| Load the owner's pack | no | Waits. The owner chose plug-ins in question 17, so this becomes the largest job: it loads code, and keeps a form stable for it. |

Challenged and kept:

- The program itself. Settings files and a skill alone cannot print the same verdict twice, or say that a check did not run.
- The 95% gate on changed lines. The owner's test rules say "Never write a test only to cover a line", so the first cut gave such a line a marker with a reason. **Changed Dec 20, 2026:** the owner answered in question 20 that no line is marked, and the 5% under the floor is the only way out. VISION.md, approved on Dec 21, 2026, still said such a line carries a marker with a reason, until the owner changed that sentence on Dec 22, 2026.
- Exact tool pins. The model shows the same trouble for tools as for the standard: two versions give two answers.
- The four lines on how an agent works. They cost four sentences.

T7 and W3 were dropped after the [outside look](research.md). Either can come back.

## Why T2 reads as it does

The first cut read "No test is skipped or focused. Today's are listed, and the list may only shrink." Its six faults:

1. It treats two faults as one. A focus marker silently drops every other test, and is always a mistake in a commit. A skip is often honest.
2. Honest skips exist. A test for one platform must skip on another. A test that needs a simulator must skip where none runs.
3. A search cannot see a skip decided at run time. pytest.skip inside a function, t.Skip in a helper and XCTSkip in a setup step all hide from it.
4. Refusing every skip rewards worse moves. An agent can delete the test, comment it out or empty its checks. No skip search sees any of those.
5. The list has a cost. A list keyed by file and line breaks on every edit above it. Each platform test also stays a listed exception for good.
6. It is stricter than every tool read for this. eslint-plugin-jest and Playwright's lint set refuse focus markers and only report skips.

What holds up: refusing focus markers, and a list that may only shrink, which PHPStan and ESLint also use. Each of the five test runners also reports its skips at run time. So the count can come from the run and not from a search.

Revised T2: no focus marker, and no skip without a condition and a reason. Skips on a condition are counted, and the hand-over forbids deleting or emptying a test. The owner chose this form in question 8.

## Two points the model settled

The owner was told and may disagree.

- A project may loosen a setting, and the report lists each looser setting as a gap. It counts only after it has merged, because main's stricter setting still judges the change that lowers it. **Dec 22, 2026:** the coverage floor is no such setting. It is fixed at 95%, and no setting lowers it. **Dec 30, 2026:** a file that a change only lays out anew answers to the change's formatter settings alone ([decision 0016](decisions/0016-another-layout.md)).
- A project answers to the version of the standard it names. With a version per computer, the fix loop never ends. **Changed Dec 21, 2026:** the owner disagreed. Every project answers to the latest version, and none stays behind on an old one. `[NEEDS CLARIFICATION: how every computer and the host agree on which version is the latest, so that the fix loop the model found cannot start]`

## Owed since the owner's answers of Dec 21, 2026

The owner answered eleven hard cases on the draft of [VISION.md](../VISION.md) and approved the vision the same day. These answers ask for rules the controls above do not hold yet. Each is written when the standard is next revised, and the counts above change then.

- Done includes what was asked for. It joins the first version, as the owner answered on Dec 22, 2026. `[NEEDS CLARIFICATION: the controls by which each change names its issue, each acceptance line in that issue names a test, and dod checks that those tests exist and passed, and how dod reads an issue on each host]`
- Done includes the release. It joins the first version too. `[NEEDS CLARIFICATION: the controls for a version and a tag, a changelog entry, release notes, a written way to roll back, and crash reports where the project needs them, and how a program proves each one]`
- The report gives a score, the number of rules met, and a project may show a badge. The owner answered on Dec 22, 2026 that a rule that does not apply is left out of both of the score's numbers, so that 13 rules met with one that does not apply reads 13 of 13, and that the badge shows the verdict only. The badge reads it from the gate's status on the host, so nothing is kept in the project.
- A project that joins with older gaps reads as done once every change since then passes the gate, and the report lists the older gaps. The owner answered on Dec 22, 2026 that the verdict's word is done. `[NEEDS CLARIFICATION: how the report tells an older gap from a new one for a tool that keeps no list]`
- A rule passes, or is set aside as not applying, only on proof dod can verify. The owner answered on Dec 22, 2026 what counts as proof: each rule names the condition under which it does not apply, dod tests that condition itself on the project's tracked files, a rule that names no condition always applies, and a line the project writes about itself is never proof. A project with no code of its own is judged on the rules that still apply.
- A rule about how an agent works is never advice, and a rule no program can check stays as a rule the agent must follow. It is no part of the verdict, and done does not wait on it. Since Dec 22, 2026 the kind is named rule for agents: it replaced guide in the first table, S3 and A1 to A4 are held by it, and the report and the hand-over show such rules in a section of their own, marked as not checked. Their words are written with the skill.
- Every project has all six layers. The owner chose with the vision's approval that the gate runs four of them, the static checks and the unit, integration and property layers, and that each project's owner decides where and when the end-to-end and model layers run. T10, T14 and the gate's order above already say so.
- A verdict holds for the version of the standard its report names, so a new version can change the verdict on an unchanged project.
- No command lets a change past a refusing gate, and a pack's plug-in calls no model. The controls above already agree with these two.

## The owner's answers of Dec 22, 2026

The owner answered the twelve questions of the [product requirements](PRD.md) and approved them. Section 12 there holds each answer. What each one means here:

- **The first version has 14 rules.** What was asked for and the release join it, and their controls are owed, as the section above marks.
- **When the first version is done.** After 30 real changes in a row get a right verdict, and once the pilot has no gap at all. roj is the first pilot.
- **dod's own standard.** dod passes all of it before it judges another project: its gate passes the 14 rules, and a person reads dod against the rules for documents, dependencies, workflows and the agent guard.
- **The verdict.** The report says done when every checked rule is met, and names the rules it does not check. A project with a language dod cannot judge reads as done for the languages checked.
- **Systems.** Every system a project names must pass on the host, and coverage is judged once, on every system's run together. `[NEEDS CLARIFICATION: how a project names its systems, and how the coverage of their runs is joined]`
- **Coverage.** The 95% floor is fixed, and a changed line that no build holds counts as untested, as C2 now says. The vision's coverage sentence now matches question 20.
- **Rules for agents.** S3 and A1 to A4 are held as rules for agents, and the report and the hand-over show them in a section of their own.
- **Does not apply.** Each rule names the condition under which it does not apply, dod tests it on the tracked files, and a rule that names no condition always applies. `[NEEDS CLARIFICATION: the condition for each rule and for each control inside it. The tables above do not name them yet]`
- **The pre-production list.** Fuzz, smoke and contract tests join the first version, and seven more kinds come later, as the section on the list says.
- **The ten proposals of the product requirements stand.** Five change how a control is held in the first version: the three parts of T4 are listed and not refused, an .env file that git does not ignore is listed (S1), whole-project coverage is compared with nothing (C3), every change to code with no changed test is listed (T12), and the gate finishes the stage that fails. On a public project the gate refuses the merge and not the push.

## Owed since the additions of Dec 25, 2026

Seven parts of Rattle's checking process and fourteen ideas from blood joined the [product requirements](PRD.md), and section 13 there lists them. Some change a control above. Until the standard is next revised, the requirement named here counts where the two differ.

- **F2:** the rule file's cap is in bytes and not in words, a `file:line` reference in it is listed, and a broken marker around the standard's block stops the run (SET-5).
- **T2 and L4:** each skip, expected failure and silenced check names an issue and an end date, and refuses once that date has passed (CHG-7). L4 is then no longer a report only.
- **T9 and T13:** a property test that ran no case is a fail (SET-6).
- **L2:** a finding is new when main lacks it, on whichever line it stands (CHG-1). The program's job of judging only the changed lines then covers coverage and no longer lint.
- **W1 and X5:** the host requires one check, and a skipped job in its scope fails it (MRG-1).
- **The release:** its controls start from the five things that a program can check (REL-1).

The other additions bind dod's own repository, its report or its skill, and change no control.

## Swift and private projects, added on Dec 26, 2026

The owner chose to start both once the roj pilot has begun, and PraiseLineup, a private Swift app, is the first project of both.
They are no part of the first version.

| Control | What it means now |
|---|---|
| T9, T13, L1 to L3 and M2 | Swift is judged with Apple's tools and SwiftLint, dod counts its function lines, and its property tests need no library ([decision 0009](decisions/0009-swift-tools.md)). |
| W1 and W2 | A private project's proof is stored in the clone, and `dod guard` refuses a push of a branch whose newest commit has none. The report lists the ways round it ([decision 0010](decisions/0010-private-proof.md)). |

## Work projects, added on Dec 29, 2026

The owner chose to use dod on work projects: Java, Python and Go, on Bitbucket, on a Windows computer.
They are no part of the first version, and they answer to the same controls and the same 14 rules.

| Control | What it means now |
|---|---|
| T9, T13, L1 to L3 and M2 | Java, Python and Go are judged with the tools of [decision 0012](decisions/0012-work-languages.md). The team's own formatter counts where the project pins it. |
| X5 and W1 | On Bitbucket dod reads main with plain Git and knows no merge rule, so Proven merge never reads as a pass there ([decision 0013](decisions/0013-bitbucket.md)). |
| What was asked for | dod reads no issue on Bitbucket, so the rule reads as not run there. |
| The gate | A work project starts with the report alone, which refuses nothing, and on Windows dod runs in WSL ([decision 0014](decisions/0014-report-first-and-wsl.md)). |

