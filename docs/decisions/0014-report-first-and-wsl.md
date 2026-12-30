# 0014 A work project starts with a report, and Windows runs dod in WSL

Status: accepted
Date: 2026-12-29

## Context

The work computer runs Windows, with a coding agent in VS Code or with a JetBrains IDE.
dod runs on Linux and macOS. On Windows itself its build stops.
A project that already has code rarely meets a whole standard on its first day.

## Options considered

| Option | Gets | Gives up |
|---|---|---|
| dod in WSL, and `dod report` alone | No Windows port, two new files in the project and nothing that stops a teammate | The computer needs WSL, and a failing change can still go out |
| dod in WSL, and a guard on the owner's pushes | The owner's own failing pushes stop | A read token for the issue tracker, and two more pieces that wait for private projects |
| dod on Windows itself | No WSL | A port of links, file modes and process groups, and no pinned Bash tools |

## Decision

The first.

- On Windows, dod runs in WSL as its Linux program. To dod that is Linux, and a `Systems:` line names it `linux`.
- A work project adds `mise.toml` and `AGENTS.md`, and runs `dod report`, which refuses nothing.
- It has no gate, no push hook and no job on the host.

## Consequences

The report says what is left to fix, and nothing holds a merge to it.
A computer that may not run WSL cannot run dod until dod runs on Windows itself, which no piece plans.

## How we will check that it holds

A trial of the released dod on a Windows test computer, with the project once in WSL and once on the Windows drive.
