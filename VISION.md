# Vision

Status: approved

`dod` is a definition of done for a software project.
It is one written standard, a program that checks a project against it, and a skill that lets a coding agent close the gaps.
The standard is a set of rules that coding agents must follow, and it says when a project is technically ready to ship to production and built well.
dod exists so that "done" is something a program proves, not something a person or a coding agent claims.
It serves the people who ship a project and the coding agents that work in it.
It turns a project into a report of what is done and a hand-over of what is left to fix.
It owns exactly one thing: the verdict on whether a project is done.

## Done means ready to ship and built well

Every rule in the standard is there because it helps make a project ready for production, or shows that it is built well.
A rule about how an agent works, such as the size of the rule file or of a code file, is a rule like any other: an agent follows every rule, and none is advice.
Done includes what was asked for: each change names its issue, each acceptance line in that issue names a test, and dod checks that those tests exist and passed. In a change of words alone, a line may quote the words the change adds or removes, and dod checks those.
Done includes the release: a version and a tag, a changelog entry, release notes, a written way to roll back, and crash reports where the project needs them.
A project is done when it meets every rule that applies to it and that a program can check, and until then the report says exactly what is left.
A project that joins with older gaps is done once every change since then passes the gate, and the report lists the older gaps.

## The same project and standard get the same verdict

The program calls no model and asks no questions.
A check reads as pass, fail, does not apply, not run or stated.
A tool that is missing, or differs from the version the project pins, reads as not run, and a gate then refuses.
A result that rests only on a line an agent wrote prints as stated and never counts as met.
dod lets a rule pass, or sets it aside as not applying, only when it has proof it can verify.
Where no program can check a rule, it stays as a rule the agent must follow: it is no part of the verdict, and done does not wait on it.
Every project answers to the latest version of the standard, none stays behind on an old one, and a verdict holds for the version its report names.

## Existing tools do the checking

dod writes the standard, the report and the hand-over, and runs the best existing tool for each check.
It writes no linter, formatter or scanner of its own, and keeps a small check of its own only where no tool exists, such as a line count.
Each project pins exact tool versions, a tool manager installs them and dod checks the match.

## The program checks and the agent fixes

dod is written for two readers, a person and a coding agent, and each rule says in plain words what it checks and how to show it is met.
The program reads the project and reports: it writes none of the project's files and never commits, pushes or opens a pull request.
The hand-over orders the fixes, gives each a done-when check and lists what the agent must never do, so an agent that follows it reaches done without guessing.
The agent writes the fixes, and the project's owner approves one pull request.

## A gate is honest

A failing change is refused, and a passing gate means the branch passed with all of main in it.
dod has no command that lets a change past a refusing gate, not for an urgent fix and not on the owner's word.
Where main and a change set a check differently, the stricter setting counts.
Every project has all six test layers: the gate runs four, and its owner decides where and when the end-to-end tests and the model run.
No test is retried or focused, and none is skipped without a condition and a reason.
A change covers at least 95% of its changed lines, the target is 100%, and no line is marked as needing no test: up to 5% untested is the only allowance.
Every skip, silenced check and looser setting is listed.

## One core for every project

A personal, private or work project answers to the same core, which holds only what any project can adopt.
An owner's own tools and habits live in a pack of their own, and the pack may bring plug-ins, which call no model either.
A report lives in the pull request and gives a score, the number of rules met, and the project keeps nothing of it but a badge its owner may add.

## Scope

dod is not a linter, a formatter, a type checker, a scanner or a scaffold that fills a project with files.
It is not an AI reviewer, and the standard says nothing about AI review.
It asks a project for a decision log, and leaves a product document and an architecture file to the owner's own way of working.
dod meets its own standard before it judges another project, and is then piloted on a real project and judged on whether it helps that project get ready to ship.
A rule does not leave the standard because a pilot found no fault with it.

A change aligns when it makes a verdict more repeatable, puts an existing tool to work, makes a rule easier for a person or an agent to apply, or lets an agent close a gap without anyone guessing.
A change should be resisted when it lets a failing, unrun or unproven check read as passed, opens a way past a refusing gate, calls a model to judge, writes a project's files for it, turns a rule into advice, adds a rule that neither helps a project ship nor shows it is built well, or adds a rule to the core that only one owner needs.
