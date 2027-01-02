# Trial: the released dod on Windows

Done on Jan 1, 2027, for piece 65 of the [build plan](../BUILD-PLAN.md) and for WRK-6 and WRK-7 of the [product requirements](../PRD.md).

dod 0.1.1, as released, ran in WSL on a Windows 11 test computer.
The project was [bitbucket-pipes-toolkit](https://bitbucket.org/bitbucketpipelines/bitbucket-pipes-toolkit), a public Python library on Bitbucket with three Bash scripts, at commit `ab6c30e`.
Nothing was changed in it for others: nothing was pushed or posted there.

| Program | Version |
|---|---|
| Windows 11 | 10.0.26300.10251 |
| WSL | 3.0.5.0, with Ubuntu 24.04 |
| Git for Windows | 2.56.1, which wrote Windows line endings |
| VS Code | 1.150.0, with Copilot Chat 0.78.0 |
| IntelliJ IDEA | 2026.3.2, with the GitHub Copilot plugin 1.23.1 |

## What it showed

Gaps were planted in copies of the project, to see that dod names each one.

| Tried | Result |
|---|---|
| A script that sets the project up and reports, from Git Bash on the Windows drive, run twice | Both runs ended with no error, and each report named all 10 gaps that need no test |
| Each kind of gap on its own, in a checkout inside WSL | 8 of 8 tries passed |
| The same in a checkout on the Windows drive, made by Git for Windows | 8 of 8 tries passed |
| An untouched checkout on the Windows drive | Git in WSL listed 96 files as changed, and dod counted none of them as edited |
| `wsl bash -lc "mise exec -- dod report"` in PowerShell | All 10 gaps named |
| GitHub Copilot's agent in VS Code | It ran the report through WSL, named all 10 gaps and changed no file |
| The PowerShell and Git Bash terminals of IntelliJ IDEA | The report ran, with all 10 gaps |
| GitHub Copilot's agent in IntelliJ IDEA | It named all 10 gaps and changed no file |
| `origin` at a Bitbucket address that WSL could not sign in to | The report came with no sign-in window, and said that dod could not tell whether the branch holds main's newest commit |

The tries that run each kind of gap hold 14 gaps: layout and lint in Python and in Shell, a function that is too long, a type error, a file over 1,000 lines, a made-up secret, a skip with no reason, a silenced check, untested lines, a failing test, a change with no test, and a branch behind main.

- Proven merge and What was asked for were never met, as on any project on Bitbucket.
- The first report listed 46 items. Later ones listed 36, since 10 were missing types of packages that the setup installed after the first.
- On the Windows drive the trial's own test script first ran only 4 of its 8 tries, because `git.exe` read the input of its loop. With that input closed, all 8 passed.
- dod has no editor plugin, so in VS Code and IntelliJ IDEA its faults show in the terminal or the chat, and not as marks in the code.

## The steps typed by hand

A work computer may not run a script of its own for the setup.
So on Jan 2, 2027 the [documented steps](../usage.md#set-up-a-work-computer) were typed on the same test computer into Git Bash and an Ubuntu window, in a small Python and Bash project on the Windows drive, whose `origin` was a local folder.

The steps that dod's documents gave then did not get there on their own:

- `mise install` failed, since no step pinned Ruby, which bashcov needs.
- A `.venv` made from WSL on the Windows drive was not done after about 11 minutes. One made over a `.venv` of Python for Windows broke that one.
- `dod prop` and `bats`, run by hand, failed on Windows line endings in the scripts.
- A Shell test added with Git for Windows had no executable mark, and failed in a clone on Linux.
- dod read only the first of two `## Test layers` tables, and said nothing of the second.
- No step installed mise in WSL or ran `mise trust` and `mise install`, and no page said how to ask for a report from PowerShell or Git Bash.

With each of these mended, typed again from a clean start, the report ended with `0 to fix, 12 of 14 rules met`, the most that a project on Bitbucket can reach.
The line in step 6 that writes the scripts out again ran in the first round of typing, and not in the one from a clean start.

## What was not tried

- A work computer and its network, a proxy, and security tools that block downloads.
- A company's Copilot plan. The two agent runs were on Copilot Free.
- A private project on Bitbucket with a real sign-in, and Bitbucket Data Center.
- A Windows computer without WSL.
- PyCharm, other JetBrains IDEs and JetBrains' AI Assistant.
- The `/dod` skill in a JetBrains IDE.
- A coding agent that mends what dod refuses, and `npx skills add`.
