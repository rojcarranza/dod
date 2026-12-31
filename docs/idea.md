# The idea behind dod

Status: draft

## In one sentence

dod is one written standard, a small program that proves a project meets it, and a skill that lets any coding agent close the gaps.
Existing, proven tools do the checking.

The program reads a project, new or existing, and tailors what depends on it.
It calls no model and asks no questions.
It prints a compliance report and a hand-over for the agent: ordered fixes, a done-when check for each and a never list.
The report is the contract: the program writes it, the agent fixes what it names and the project's owner approves one pull request.

```mermaid
flowchart LR
  project[A project] --> program[dod runs the pinned tools]
  program --> report[Report and hand-over]
  report --> agent[An agent fixes the gaps]
  agent --> project
  report --> owner[The owner approves one pull request]
```

## The problem it answers

A project that coding agents work in needs one standard they can follow and a way to show they followed it.
The standard should improve quality, security, reliability, readability and maintainability.
It covers the rule files and documents, tests and coverage, lint and limits, secrets and scans, and the agent's own commands.
It should work for the languages the owner uses and for Claude Code, Copilot and Codex.

Today's [baseline](https://github.com/rojcarranza/baseline) is the earlier attempt.
dod is a new project with its own repository, not a new version of it.
baseline stays as it is, and moving projects across is later work, after dod is done.
[roj](https://github.com/rojcarranza/roj) is the first project dod is piloted on, as the owner chose on Dec 22, 2026. PraiseLineup, a Swift app, follows once Swift has joined. Since Dec 26, 2026 that no longer waits for the first version.

## How it fits roj, the three agents and the article

roj runs dod's gate and keeps the output as proof.
roj also loads dod's skill.
dod stays its own program and works where roj is absent.
One guard script serves Claude Code, Copilot and Codex: each passes the command as JSON, and exit code 2 refuses it.
The rule file's budget follows the article [Your AGENTS.md is a neural net](https://blog.kunchenguid.com/p/your-agentsmd-is-a-neural-net).

## Decisions

The owner answered each of these. The full standard is in [standard.md](standard.md).

| # | Question | Decision | What it gives up |
|---|---|---|---|
| 1 | Who is it for? | A core any project can adopt, with the owner's own tools as a separate pack. | One single list. |
| 2 | What does a 95 to 100% coverage floor bind? | A change is refused under 95% of its changed lines. 100% is printed as the target. **Dec 22, 2026:** the floor is fixed, and no setting lowers it. | Changes that were only listed before are now refused. A project joins only when each of its changes can reach 95%. |
| 3 | Which languages come first? | Rust, Shell and dod's own language, which the design picks. **Changed Dec 19, 2026:** Swift joins next and Python follows it. **Changed Dec 20, 2026:** PraiseLineup is the first pilot and roj follows it, so the pilot needs Swift. **Dec 21, 2026:** the owner may change which project is first, and the pilot then needs that project's languages. **Changed Dec 22, 2026:** roj is the first pilot, and Swift joins after the first version, with PraiseLineup as its first project. Each other language joins with the first project that uses it. **Dec 25, 2026:** where the design picks Python for dod itself, Python joins with the first version, ahead of Swift. **Changed Dec 26, 2026:** Swift's pieces start once the roj pilot has begun, and it is still no part of the first version. **Changed Dec 29, 2026:** Java, Python and Go join with work support, in that order, after the first release, and none waits for Swift. **Changed Dec 30, 2026:** Python joins before Java. | Reach at the start. Python moves from next to third. The first version cannot judge a Swift app. |
| 4 | Does a project need [backpass](https://github.com/kunchenguid/backpass)? | No. It is used only inside dod's own repository. | A project's rule file is not trained from its sessions by the standard. |
| 5 | Does the standard carry a `.no-mistakes.yaml`? | No file, and the standard says nothing about AI review. A project may still use [no-mistakes](https://github.com/kunchenguid/no-mistakes). | The report cannot show a project whose changes no second agent reads. |
| 6, 15 | Where does it live, and what is it called? | A new public repository named dod, short for definition of done. **Changed Dec 20, 2026:** it was first named codeworthy, after seaworthy: inspected, and found fit to ship. | Today's baseline is not evolved in place. |
| 7 | What else joins? | Mutation testing on changed code, run on demand. **Changed Dec 22, 2026:** the owner asked for a whole pre-production list of tests. Mutation tests stay on demand in the first version, and get a pass or fail of their own after it. | A wider security scanner, a complexity limit, a duplication check and an update tool stay out. |
| 8 | What does refusing skipped tests refuse? | Focus markers and bare skips. A skip with a condition and a reason is counted. **Changed Dec 25, 2026:** it also names an issue and an end date, and refuses once that date has passed, as CHG-7 in [PRD.md](PRD.md) says. | A stricter rule with no skips at all. Since Dec 25, 2026, a skip that stays for good with no date to move. |
| 9 | How much does dod do itself? | It owns the standard, the report and the hand-over, and runs existing tools. | Control over each check. |
| 10 | Which secret scanner? | One dedicated scanner, betterleaks or gitleaks, and none of its own. | A check that needs no extra tool. |
| 11 | Which more kinds of test join? | **Changed Dec 19, 2026:** all six layers in every project: static checks, unit, integration, end-to-end, property and model. Each has one command and at least one test that ran and passed, and a missing layer is a fail. (Dec 15: declared test layers, and at least one functional test.) **Changed Dec 22, 2026:** the owner asked for every kind of test on a pre-production list of 20 kinds. Fuzz, smoke and contract tests join the first version, each where a project has the thing it tests, and seven more kinds come later. | The host's code scanning and a policy engine. A required contract test, until Dec 22, 2026. A list of journeys the owner approves, which was recommended and not chosen. Small projects also need a property test and a model. Three more checks are built and tried before the first pilot. |
| 12 | Who installs the tools? | Each project pins exact versions, a tool manager installs them and dod checks the match. | A program that needs nothing else installed. |
| 14 | What is in the first version? | 12 rules and six program jobs, proven on dod first. **Changed Dec 20, 2026:** the first pilot is PraiseLineup, judged on whether dod helps, and roj follows it. (Before: proven on dod and then roj.) **Dec 21, 2026:** the owner may change which project is first, and the vision names none. **Changed Dec 22, 2026:** 14 rules, because what was asked for and the release join. roj is the first pilot. dod first passes all of its own standard: its gate passes the 14 rules, and a person reads dod against the other four. The program only checks, and the agent writes every file. Question 13, who writes files, folded into this one. | Documents, dependencies, workflows, the agent guard and the pack wait. The standard owes the controls of the two rules that joined. |
| 16 | What holds a private project? | A stored proof of each passed gate and the agent's guard, which refuses a push without one. This comes after the first version. **Changed Dec 26, 2026:** it starts with the roj pilot, and is still no part of the first version. | The host's own refusal. A merge on the website, a push from another computer and two changes that only fail together stay open. |
| 17 | What may a pack hold? | It may bring plug-ins, code that runs inside dod. After the first version. **Dec 21, 2026:** a plug-in calls no model. | A smaller and safer pack of settings only. |
| 18 | Where does a report live? | In the pull request. Nothing is kept in the project. **Dec 21, 2026:** the report gives a score, and the owner may add a badge to the project. **Dec 22, 2026:** a rule that does not apply is left out of both of the score's numbers, and the badge shows the verdict only, read from the gate's status on the host. | A report that can be read without the host. A badge that shows the score. |
| 19 | Which documents must every project keep? | Of a decision log, a product document and an architecture file, a decision log only, as control F8, after the first version. Controls F4 to F6 ask for the README, the vision, and a licence and security contact. | A required product document and architecture file. |
| 20 | When may a change say that one of its own lines needs no test? | Never. Up to 5% untested is the only allowance. Asked with the first draft of [PRD.md](PRD.md) and answered on Dec 20, 2026. **Dec 22, 2026:** the vision's sentence now says the same, and a changed line that no build holds counts as untested too. | A line with a good reason gets no way out, so one such line refuses a change under 20 lines. A short list of accepted reasons in main's settings, which was recommended and not chosen. |
| 21 | What must have passed through dod before its first version counts as done? | 30 real changes in a row get a right verdict, and the pilot has no gap at all: its older gaps are closed too. Asked with the twelve questions of [PRD.md](PRD.md) and answered on Dec 22, 2026. | About a week more than 10 changes take, and the wait until the pilot's older gaps are closed. |

Also ruled: no rule asks for a nightly run on the main branch.

### Changed on Dec 19, 2026

The owner read Addy Osmani's article on testing for coding agents and chose a fixed rule. Two earlier answers changed, and the standard follows them in [standard.md](standard.md) (T9, T10, T13, T14).

- Question 11: from declared layers plus one functional test, to all six layers required in every project. What the rule proves: each layer exists, runs and passes on every change. What it does not prove: that the important journeys are covered, because one passing test is enough for a layer. The coverage floor (C2), a model run that must fail on purpose (T14), the skill's end-to-end test for each key flow, and mutation testing on demand cover part of that.
- Question 3: Swift joins next, and Python follows it.

The same answer chose how a hook guards tests (G3): on end-to-end tests from the start, and on every test file once the project passes all six layers. The guard comes after the first version, as questions 14 and 16 ruled.

Kept: mutation testing on demand, contract tests optional, no nightly rule, no AI review in the standard.

Open, marked in [standard.md](standard.md): `[NEEDS CLARIFICATION]` how the program knows a test is a property test; the property-testing tool for Swift; how the model checker is pinned; whether the first version still has six program jobs. Where the end-to-end layer and the model run was open too, until the owner's answer of Dec 21, 2026. So was what a project with no code of its own does, until the answer of Dec 22, 2026. **Dec 26, 2026:** the property-testing tool for Swift is settled, and no library is required ([decision 0009](decisions/0009-swift-tools.md)).

### Changed on Dec 20, 2026

The owner restated the goal: dod is a definition of done that checks whether a project is technically ready to ship to production and built well. [VISION.md](../VISION.md) carries the wording, which the owner approved on Dec 21, 2026.

- Questions 3 and 14: PraiseLineup is the first pilot, judged on whether dod helps, and roj follows it.
- Question 20: a change never says that one of its own lines needs no test, and up to 5% untested is the only allowance. C2 in [standard.md](standard.md) and CHG-3 in [PRD.md](PRD.md) follow it. VISION.md, approved the next day, still said such a line carries a marker with a reason, until the owner changed that sentence on Dec 22, 2026.

### Changed on Dec 21, 2026

The owner answered eleven hard cases on the draft of [VISION.md](../VISION.md), which carries the wording, and approved the vision the same day. The standard does not hold all of them yet, and [standard.md](standard.md) lists what is owed.

- A project that joins with older gaps reads as done once every change since then passes the gate, and the report lists the older gaps.
- Done includes what was asked for: each change names its issue, each acceptance line names a test, and dod checks that those tests exist and passed. These are new rules.
- Done includes the release: a version and a tag, a changelog entry, release notes, a written way to roll back, and crash reports where the project needs them. These are new rules.
- Question 18: the report gives a score, the number of rules met, and the owner may add a badge to the project.
- dod has no command that lets a change past a refusing gate, not for an urgent fix and not on the owner's word.
- Question 11: all six layers stay required. The gate runs four of them, and each project's owner decides where and when the end-to-end tests and the model run. The owner chose that scope with the vision's approval.
- A rule about how an agent works, such as the size of the rule file, is a rule like any other and never advice. The standard's four lines of guidance, A1 to A4, are therefore rules the agent must follow, and the standard owes them that kind. The owner added the same day that this is the mission and not a condition: dod has a set of rules that agents follow, and the vision's opening now says so.
- Question 17: a pack's plug-in calls no model.
- Every project answers to the latest version of the standard. This changes one of the two points the model settled, and a new version can now change the verdict on an unchanged project.
- A rule passes, or is set aside as not applying, only on proof dod can verify. Control S3 only reads a line in the profile, so it cannot pass as it stands.
- The owner added the same day: where no program can check a rule, the rule stays as a rule for agents to follow. It is not dropped. It is no part of the verdict, so done does not wait on it.
- Questions 3 and 14: the vision names no pilot project, and the owner may change which project is first. A rule does not leave the standard because a pilot found no fault with it.

### Changed on Dec 22, 2026

The owner answered the twelve questions of the product requirements and approved them the same day. Section 12 of [PRD.md](PRD.md) holds each answer and what it gives up.

- Question 21: the first version is done after 30 real changes in a row get a right verdict, and once the pilot has no gap at all.
- The vision's coverage sentence changed to match question 20: no line is marked as needing no test.
- Questions 3 and 14: roj is the first pilot, held by GitHub's merge rule. Swift joins after the first version, with PraiseLineup as its first project. This reverses the choice of Dec 20, 2026.
- Question 14: what was asked for and the release join the first version, which then has 14 rules. dod passes all of its own standard before it judges another project: its gate passes the 14, and a person reads dod against the other four.
- The verdict says done when every checked rule is met. A project with a language dod cannot judge reads as done for the languages checked, and the verdict names each unjudged one.
- Question 18: a rule that does not apply is left out of both of the score's numbers, and the badge shows the verdict only.
- A rule is set aside only on a condition the rule names, which dod tests itself on the tracked files. A project with no code of its own is judged on the rules that still apply. Where no tool does a check for a language, dod counts it itself.
- Control S3 is a rule for agents, outside the verdict. The report and the hand-over show the rules for agents in a section of their own, marked as not checked.
- Every system a project names must pass on the host, and one commit gets one verdict.
- Question 20: a changed line that no build holds counts as untested, inside the 5% allowance.
- Question 2: the 95% floor is fixed, and no setting lowers it.
- Questions 7 and 11: the owner asked for every kind of test on a pre-production list of 20 kinds. Fuzz, smoke and contract tests join the first version, and seven more kinds come later. [standard.md](standard.md) places all 20.
- The ten proposals of the product requirements stand, because the owner refused none. One of them settles a point that was open for the design: whole-project coverage is printed and compared with nothing.

### Changed on Dec 25, 2026

- The changed lines count as run when a test in a layer the gate runs ran them: unit, integration or property. Coverage is judged after all three.
- Question 3: where the design picks Python for dod itself, Python joins with the first version, ahead of Swift.

### Proposals that stand unless the owner says no

These were put forward with the answers above and have had neither a yes nor a no.

1. "Review in backpass" was part of the answer to question 4, which the table above gives only in short. It means backpass's own review step inside dod.
2. A private project's report lists the three ways around the stored proof. **Dec 26, 2026:** it lists five, as MRG-6 in [PRD.md](PRD.md) says.
3. Plug-ins have four limits: one may add a check and never loosen a core one; the project names the pack at an exact version with a checksum; a plug-in that fails to load reads as not run, and a gate then refuses; and the report prints its results under the pack's name.
4. Decision records live in `docs/adr`.

Ten more came with the product requirements, and section 12 of [PRD.md](PRD.md) lists them. The owner refused none of those ten on Dec 22, 2026, so they stand.

## Order of work

```mermaid
flowchart TB
  subgraph pre[Before building]
    direction LR
    idea[1 Idea: VISION.md] --> prd[2 PRD: docs/PRD.md]
    prd <--> spike[2a Prototype or spike]
    prd --> design[3 Design: docs/ARCHITECTURE.md]
    design --> log[3a Decision log]
    design --> structure[3b Code structure plan]
    design --> plan[4 Build plan: docs/BUILD-PLAN.md]
  end
  subgraph during[Building]
    direction LR
    rules[AGENTS.md from baseline] --> build[5 Build, one piece at a time]
    build --> converge[Compare the code with the PRD and design]
    converge -- gaps --> build
  end
  subgraph post[After building]
    direction LR
    release[6 Release and changelog] --> docs[Docs] --> retro[Retrospective] --> refresh[Refresh VISION.md, AGENTS.md and decisions]
  end
  pre -- build plan approved --> during
  during -- converged --> post
```

"AGENTS.md from baseline" means today's baseline, because dod cannot check a project before it is built.
The rule that holds until the build plan is approved is in [AGENTS.md](../AGENTS.md).

## Still open for the design

| Subject | What is open |
|---|---|
| The decision log's folder | Proposal 4 says `docs/adr`, and the plan-first rule for dod's own planning names `docs/decisions/`. |
| The program's language and shape | Rust as one binary, or Python. It must suit plug-ins. |
| How a plug-in is loaded | In the same process, or as a program of its own, as Terraform does. |
| How a language is added | A data file per language, or code per language. |
| The report's machine form | JSON or SARIF, and what roj stores. |
| How the vision skill is installed | Its installer needs Node, and its review board starts a local web page. A locked-down computer may have neither. |
| How projects move from today's baseline | The order, after dod is done. |
| Windows and Git Bash | How the program and the tools run there. **Dec 29, 2026:** Windows joins through WSL ([decision 0014](decisions/0014-report-first-and-wsl.md)). |
| backpass inside dod | How the repository trains the rule text it ships. A lesson becomes a lint step or a test first, and a written rule last. |
| When a private project's branch takes in main | The host does not hold it there on a free plan. **Dec 26, 2026:** the push guard does not ask ([decision 0010](decisions/0010-private-proof.md)). |
| A linter's own settings file | How main's copy is read, so that the stricter setting counts there too. |
| Where slow tests run | The whole suite, and tests that need a network or a simulator, need a moment: the gate, or before a release. |
| The six layers | `[NEEDS CLARIFICATION]` How a project declares where its end-to-end and model layers run, which each project's owner decides since Dec 21, 2026; whether dod checks that the property layer's tests are property tests, the property-testing tool for Swift, how the model checker is pinned, and whether six program jobs still suffice. **Dec 26, 2026:** the Swift tool is settled ([decision 0009](decisions/0009-swift-tools.md)). |
