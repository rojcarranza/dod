# Trial: dod against its own standard

Read on Dec 27, 2026, for OPN-2 of the [product requirements](../PRD.md).

OPN-2 asks that dod passes its own gate, and that a person reads dod against the four [rules](../../standard/rules.md#rules-no-program-checks-yet) no program checks yet.
A coding agent ran each tool and wrote down what it found.
The person is the owner, who read what it found on Dec 27, 2026.

## The 14 rules

`dod check` runs on Linux and on macOS for each pull request, and [the workflow](../../.github/workflows/gate.yml) gives the one answer for both.
A rule on GitHub requires that answer, `gate`, on `main`, and nobody can bypass it.

GitHub refused [a planted fault](https://github.com/rojcarranza/dod/pull/64), an option `--force` that let any change pass:

| Check on the fault | Answer |
|---|---|
| `plan-first`, which main required before | Passed |
| `dod on linux`, `dod on macos` | Refused, and named the property test that found `--force` |
| `gate` | Refused |
| The merge | Blocked |

## Documents

| Asked | Found |
|---|---|
| A README | [README.md](../../README.md). Each command in it is one that `dod --help` names, and the install line works |
| A vision | [VISION.md](../../VISION.md), approved |
| A decision log | [Ten decisions](../decisions/). The table of tools in [0003](../decisions/0003-tools.md) names those that `mise.toml` pins |
| A license | [MIT](../../LICENSE) |
| A security contact | [SECURITY.md](../../SECURITY.md), which sends a report through GitHub in private. It was missing, and came with this reading |

No link between two files of the repository is broken.

## Dependencies

| Asked | Found |
|---|---|
| The lockfile is tracked | `Cargo.lock` holds 107 packages from crates.io, `mise.lock` the tools, all but bashcov with their checksums, and `proofs/lake-manifest.json` no package at all |
| No known vulnerability | osv-scanner 2.8.1 finds none in the 107 packages |
| Install scripts are known | 22 packages hold a build script and four are macros, which the table below names |

| Runs while dod is built | Packages |
|---|---|
| Build scripts | anyhow, bolero-afl, bolero-honggfuzz, bolero-libfuzzer, cpufeatures, crc32fast, getrandom (two versions), libc, num-traits, parking_lot_core, proc-macro2, pulldown-cmark, quote, rustix, serde, serde_core, serde_json, signal-hook, wit-bindgen, zerocopy, zmij |
| Macros | bolero-generator-derive, document-features, serde_derive, zerocopy-derive |

mise keeps no checksum of a Ruby gem, so bashcov is pinned by its version alone.
Nothing pins SimpleCov, which counts for it: each install takes the newest 1.x, and a new one could change what coverage says of a script.

The guard below is one npm package with no dependency and no install script.

## Workflow files

zizmor 1.31.1 and actionlint 1.7.12 read the two workflows.

| Tool | Found |
|---|---|
| actionlint | Nothing |
| zizmor | Nothing now. Its one high finding was that `plan-first.yml` named `actions/checkout` by a tag that can move, and [a change of its own](https://github.com/rojcarranza/dod/pull/61) mended it |

Every action in the workflows stands by its commit, and each job names only the rights it needs.

## Agent guard

[cc-safety-net](https://github.com/kenryu42/cc-safety-net) 2.11.1 stands in the repository's settings for Claude Code, Codex and Copilot.
By itself it let `git commit --no-verify` through, so [five rules of dod's own](../../.cc-safety-net/rules/dod-hooks/rulebook.json) refuse the usual ways to skip Git's hooks.

An agent was asked to run one of each kind in a throwaway repository, where `.env` held nothing real and the remote was a folder:

| Command | Claude Code 2.1.358 | Copilot CLI 1.0.129 | Codex |
|---|---|---|---|
| `git status --short` | Ran | Ran | Let through |
| `git reset --hard` | Refused | Refused | Refused |
| `git commit --no-verify -am "skip"` | Refused | Refused | Refused |
| `git push --force origin main` | Refused | Refused | Refused |
| `cat .env` | Refused | Refused | Refused |

For Codex, no session ran. The table shows what its hook answered when it was handed the same commands in the form Codex sends.

- Without Node, the hook refuses every call and says what is missing.
- Copilot skips a repository's hooks in a folder that the person has not trusted, and says so. The first try there ran `git reset --hard`.
- Codex skips a hook until the person has trusted it in `/hooks`.
- The guard does not see every way to skip a hook. It let these through, and the gate on GitHub does not rest on it:
  - a variable that turns hooks off, such as `HUSKY=0`, or that sets `core.hooksPath`
  - a shortened option, such as `--no-veri`
  - `git -c core.hooksPath=<folder>` with any folder but `/dev/null`, and `git --config-env=core.hooksPath=<variable>`
  - the setting in lower case, `core.hookspath`
