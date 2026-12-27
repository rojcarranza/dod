# dod's documents

New here? Read [the vision](../VISION.md) first.
Each planning document says in its `Status:` line whether it is approved.

## Use dod

| Document | What it holds |
|---|---|
| [usage.md](usage.md) | How to set up a project, and each option |
| [skill/dod/](../skill/dod/SKILL.md) | The `/dod` skill, which takes a coding agent from the first report to one pull request |
| [standard/](../standard/) | Each rule's words, as the report quotes them, the block for a project's rule file, and the workflow that runs the gate on GitHub |
| [pass-leaves-out.md](pass-leaves-out.md) | What dod trusts, what it does not check yet and which faults it can miss |
| [SECURITY.md](../SECURITY.md) | How to report a vulnerability in private |

## How dod is planned and built

| Document | What it holds |
|---|---|
| [VISION.md](../VISION.md) | What dod accepts and what it resists |
| [idea.md](idea.md) | The idea, the decisions behind it and the order of work |
| [standard.md](standard.md) | Every control, the rules they fold into and what the first version holds |
| [PRD.md](PRD.md) | What dod must do, what it must not do and how each requirement is shown to hold |
| [ARCHITECTURE.md](ARCHITECTURE.md) | How dod is built, and the rules it proves |
| [design/](design/) | How each check decides, and the design's open points |
| [decisions/](decisions/) | The decisions behind the design |
| [BUILD-PLAN.md](BUILD-PLAN.md) | The pieces dod is built in, their order and the rules each one touches |
| [proofs/](../proofs/) | The Lean proofs of the judging rules, their cases, and the TLA+ specs of the design's state machines |

## Research and trials

| Document | What it holds |
|---|---|
| [research.md](research.md) | The tools and projects the idea was checked against |
| [trials/hand-over.md](trials/hand-over.md) | A recorded run of a coding agent that got the hand-over and nothing else |
| [trials/skill.md](trials/skill.md) | Recorded sessions of coding agents with the `/dod` skill, and a run of its mutation testing |
| [trials/own-standard.md](trials/own-standard.md) | A dated reading of dod against the rules no program checks yet, and the planted fault that GitHub refused |
| [prototype/model/](prototype/model/README.md) | A TLA+ model of the gate, the fix loop and the settings |
| [prototype/coverage/](prototype/coverage/README.md) | A trial of the 95% coverage gate on real changes |
| [prototype/layers/](prototype/layers/README.md) | A trial of the six test layers on roj, done by hand |
