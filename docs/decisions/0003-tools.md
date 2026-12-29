# 0003 The tools of the first version

Status: accepted
Date: 2026-12-25

## Context

Existing tools do the checking. [research.md](../research.md) lists what was read.

## Decision

| Job | Tool | Instead of | Gives up |
|---|---|---|---|
| Shell coverage | bashcov, on both systems | kcov, which needs no Ruby | Ruby as one more pinned tool. The coverage trial saw both give the same lines |
| Secrets | betterleaks | gitleaks, which more projects use | The longer record. The research reads betterleaks as gitleaks continued |
| Installing and pinning | mise, with `mise.lock` | aqua, pre-commit | A tool manager that rests on one main author |
| Model checker | TLC from tla2tools, by version and checksum | Apalache | Symbolic checking |
| Planting faults | cargo-mutants | none read for Rust | No mutation testing for Shell |
| Contract tests of a Rust library | cargo-semver-checks | a written test alone | Nothing |
| Agent guard for dod's own repository | cc-safety-net | a guard of dod's own | It needs Node 22 |
| One store of what dod's own gate compiles | `scripts/rustc-from-store.sh`, on GitHub's computers alone | sccache, which starts rustc twice for each package that it finds, and took as long as the rest of a sample's gate | A script of dod's own stands between cargo and the compiler there, and keeps packages of a registry alone |
| Property and fuzz tests in Shell | `dod prop`, a small runner of dod's own | none found that reports its cases | dod keeps one more small tool |

## Consequences

Each tool can be replaced behind its language adapter.

## How we will check that it holds

A sample for each rule runs the real tool.
