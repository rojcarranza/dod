# Release dod

How a version of dod reaches the projects that use it, and what its last release does for the next change.
[The workflow](../.github/workflows/release.yml) makes each release, and nobody builds one by hand.

## What a release holds

| File | What it is |
|---|---|
| `dod-Linux-x86_64.tar.gz`, `dod-Linux-aarch64.tar.gz` | dod for Linux. It needs no library of the system |
| `dod-Darwin-x86_64.tar.gz`, `dod-Darwin-arm64.tar.gz` | dod for macOS, on Intel and on Apple silicon |
| `dod-skill.tar.gz` | The [`/dod` skill](../skill/dod/SKILL.md) that belongs to this version |
| `SHA256SUMS` | The checksum of each file above |

The names of the archives end in what `uname -s` and `uname -m` print.
[The gate that a project copies](../standard/gate.yml) finds its own that way, and mise does too.

## What a release needs

Have all four in view from the start, since each one found late holds the release back.

- **A row in the [build plan](BUILD-PLAN.md).** The release is a piece of its own, and it stays open until the release is out. Its row says what else it asks. A repair made on the way is a new piece, [as the plan says](BUILD-PLAN.md#pieces), and the plan guard refuses a change to code that marks no piece done.
- **Coverage.** As in every change to dod, the unit, integration and property tests run at least 95% of the changed lines. A line that only an end-to-end test reaches counts as untested.
- **The count of planted faults** ([TST-6](PRD.md#how-dod-itself-is-tested)). Faults are planted in dod's own code, and a record in [trials/](trials/) says how many were planted and how many dod's tests caught. The number refuses nothing. The count takes hours, so start it as soon as the code passes its review, and let it run beside the other checks.
- **A pass on each project that dod guards**, [tried before the tag](#try-it-on-the-projects-that-dod-guards).

### Try it on the projects that dod guards

Each project's gate installs the newest release by itself, so what a new build refuses there stops every change to that project.
Run the new build first on the newest main of each project in this list. A project whose gate starts to use dod joins it.

| Project | Systems |
|---|---|
| [roj](https://github.com/rojcarranza/roj) | Linux |

On each system of a project, with the commit to release checked out in a clone of dod:

```sh
dod=$PWD
mise exec -- cargo build --release -p dod
git clone https://github.com/rojcarranza/roj ../roj-try
cd ../roj-try
rustup toolchain install
mise run setup
mise exec -- "$dod/target/release/dod" check
```

`mise run setup` is roj's setup command, and voice/ there also needs the ALSA headers (`libasound2-dev` on Ubuntu). Set another project up as its gate workflow does.

Take the whole check, since `--static` runs no test.
On a main with no change `what was asked for` refuses, since no commit names an issue. Nothing else may refuse, so the check ends with 1 and has that one thing to fix.
Coverage and Fixes bring tests judge a change, so this run does not try them.

Mend what else it refuses before the tag, in the project by a pull request that also passes its gate with the release that is out, or in dod where dod is wrong. Then run it again on the new main.
Run it again too when the code of dod changes before the tag.

## Make one

1. Open a pull request that raises `version` in `Cargo.toml` and adds the entry in `CHANGELOG.md` and the notes in `docs/releases/<version>.md`. The notes say under `## Roll back` how to go back.
2. Wait for the workflow `release` on that pull request. It makes every file above, installs each binary as a project's gate does, has the new binary judge the release, and publishes nothing. The files are the run's artifact `release`.
3. The owner merges it.
4. With the owner's yes, push a tag on the merged commit:

   ```sh
   git fetch origin
   git tag v1.2.3 origin/main
   git push origin v1.2.3
   ```

The tag starts the workflow again, which now publishes the release with those notes.
It stops before that where the tag names a commit that is not on main, or where `dod release` refuses it.
It also stops where the workflow `main` has not passed on that commit, since that is the only time GitHub's Mac runs dod's tests on it. Once it passed there, "Re-run failed jobs" publishes the release.
Then delete the tag, mend what the log names and start again.
When only GitHub failed, "Re-run failed jobs" is enough.

Do not write a release on GitHub's website: the workflow publishes no tag that has one.

Once the release is out, run the install line of its notes in an empty home folder. Nothing can try it before, because mise finds only what is out.
mise also hides each release for 24 hours, unless the line holds `[minimum_release_age=0s]`. The first release's notes [lacked that](trials/first-release.md#installing-it) until the same evening.

The same run on a pull request also starts when it edits the workflow, the gate to copy, a `Cargo.toml`, `Cargo.lock` or the pinned Rust.

## Take one back

Every project's gate installs the newest release each time it runs, so a wrong one reaches them all at once.

- **Mend it** with a newer release. That is the usual way.
- **Delete it** on GitHub when projects cannot wait. The release before it is the newest again, and each gate takes that one from its next run on. Keep the tag, so that no other commit gets the same version.

## The Mac that judges a change to dod

A pull request from a branch of dod itself waits up to five hours for a result from a Mac of the owner ([decision 0015](decisions/0015-the-owners-mac-before-a-merge.md)). GitHub's Mac judges only the change of a fork.

1. Push the commit that is meant to merge, on top of main's newest one.
2. In a clone of dod on a Mac, with [rustup](https://rustup.rs) and Bash 4.4 or later first on the search path, run `scripts/mac-check.sh <commit>`.
3. It ends with 0 when dod passed the commit and with 1 when dod refused it, and sends either as the branch `mac-result/<commit>`. With 2 it sent nothing and says why.
4. The gate takes the result within a minute. If it stopped waiting before, choose "Re-run failed jobs" on its page.

- A new push, or a main that moved on, needs a new run. One for an older commit does not count. The gate of the older commit ends when you push, also while it waits.
- At most four tests run at once, and each build runs at most four jobs. A test may start a build, and TLC takes every processor for a few seconds, so the script can take more than four. A run on a Mac with ten took 3.4 of them on average, for 20 minutes, and beside other work a run took 33. It needs less than 1 GiB of memory.
- It has no sign-in, so it shares the 60 requests an hour that GitHub allows each network without one. A run with both judges takes ten where the change names one issue: each judge asks five times, and dod's tests never do. `curl https://api.github.com/rate_limit` shows how many are left and costs none. When too few are, dod refuses because it cannot read main's newest commit: wait for the next hour and run it again.
- It keeps nothing on the Mac.
- It takes only a commit on a branch of dod itself, and asks GitHub for those branches, whatever your clone fetched from others.
- It runs the commit's code under your account, so read a change that somebody else pushed before you start it.
- The branches go by themselves, with the next push to main after the merge.
- On each commit of main [GitHub's Mac](../.github/workflows/main.yml) runs the first stage and every test. When it fails there, mending main comes before the next change.

## Two builds judge each change to dod

From dod's first release on, [its own gate](../.github/workflows/gate.yml) judges each change twice on every system: with the dod that the change makes, and with dod's last release.
Both have to pass, so a change cannot loosen dod and be judged by the looser dod alone.
When no release is out, the page of the run says that only the change's own build judged it.

- Each gives its own answer over all systems with `dod join`, and [one script](../scripts/two-judges.sh) writes one comment for both.
- The comment reads Passed only when both passed. While they agree it says nothing of them. Where only the last release refuses, it says so and lists what that one asks to fix under its name.
- Where both refuse, what there is to fix leads. A judge that asks for something else has its own part below. Two that ask for the same read as one.
- The page of the run holds what each of them reported.
- A run that cannot learn which release is the last refuses.
- The last release shows what it refuses, and not what it lists. After a change to the standard's block it would list that block as changed for as long as the change is open, while the new build asks for the new words.
- A change that only the last release refuses is first rewritten so that it passes. Where no form can, only the owner may merge it ([decision 0005](decisions/0005-when-only-the-last-release-refuses.md)).
