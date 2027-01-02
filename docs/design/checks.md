# The checks of the first version

Part of [ARCHITECTURE.md](../ARCHITECTURE.md).
What each rule refuses and lists is in section 5 of the [product requirements](../PRD.md).
This page adds the tool, the condition under which the rule does not apply, and how dod decides.

"Own code" is every tracked file that is code: by its extension, or by a `#!` first line.
No line a project writes about itself, such as a mark for vendored code, takes a file out.
Shell is a file that ends in `.sh`, `.bash`, `.bats` or `.ksh`, and one whose `#!` line names `sh`, `ash`, `bash`, `bats`, `dash` or `ksh`, whatever its ending.
A file that a script has a shell run is Shell too, whatever its name. [Below](#shell-under-another-name) stands how dod finds one.
Behind `env` that is the first word which is no option, no value of one and no variable, so `#!/usr/bin/env -S -u LANG bash` names `bash`. Behind `busybox` it is the word after it.
Fish and Zsh are languages of their own, which dod does not judge.
Swift is a file that ends in `.swift`.
Java ends in `.java`, Go in `.go`, and Python in `.py` or `.pyi` or a `#!` line that names `python` or `pypy`, or has `uv run --script` run the file.

What this page says of Swift, the stored proof, the push guard and a private project's unproven commits is not built yet. Pieces 30 to 36 of the [build plan](../BUILD-PLAN.md) build it.
What it says of Go, and of the tests, skips, silenced checks and coverage of Java, is not built yet either. Pieces 63, 68 and 69 build it.

## The 14 rules

| Rule | Rust | Shell | Swift | Does not apply when |
|---|---|---|---|---|
| Rule file | dod | dod | dod | Always applies |
| Tests run | cargo-nextest, proptest, TLC | bats, `dod prop`, TLC | `swift test`, `xcodebuild`, TLC | No own code is tracked |
| Honest tests | dod reads the source and the test settings | the same | the same | No own code is tracked |
| Fixes bring tests | dod reads the change | the same | the same | The change touches no own code |
| Coverage | cargo-llvm-cov | bashcov | llvm-cov and Xcode's coverage | The change adds no line of executable code |
| Format | rustfmt | shfmt | swift-format | No tracked file in a language dod judges |
| Lint | clippy | shellcheck, and dod's count of function lines | SwiftLint, and dod's count of function lines | No tracked file in a language dod judges |
| Types | `cargo check`, and rustdoc for the examples in the documentation | none | the compiler | No Rust, Swift, Java, Python or Go file is tracked |
| Files | dod | dod | dod | Always applies |
| Secrets | betterleaks | betterleaks | betterleaks | Always applies |
| Proven merge | dod and GitHub | the same | the same | Always applies |
| Exceptions | dod reads the source | the same | the same | Always applies |
| What was asked for | dod and the issue on GitHub | the same | the same | Always applies |
| Release | dod | dod | dod | No version file is tracked, on main or in the change |

The same rules for the work languages:

| Rule | Java | Python | Go |
|---|---|---|---|
| Tests run | JUnit by Maven or Gradle, TLC | pytest, TLC | `go test` and rapid, TLC |
| Coverage | JaCoCo | coverage.py | the cover profile |
| Format | Spotless with the project's formatter, else google-java-format | Black, else `ruff format` | gofmt |
| Lint | PMD, and Checkstyle for function length | `ruff check`, and dod's count of function lines | golangci-lint with `funlen`, and `go vet` |
| Types | the compiler | mypy | the compiler |

The other rules are judged as in the first table, and Secrets is betterleaks everywhere.

A missing tool, or one that differs from its pin, reads as not run and never as does not apply.

## Pins

A tool runs only when its version is the one the project pins. Otherwise its check reads as not run, with the pinned and the found version named, and dod installs nothing.

- Only tracked files pin. Each file that names an exact version has to allow the version found, so no file overrules another.
- A version is exact when it is three numbers, such as `1.97.0`, but for Xcode's, whose own two numbers, such as `27.3`, are exact. `stable`, `1.97` or a dated nightly pins nothing, and a tool with no exact pin reads as not run.
- A pin file that cannot be read leaves the tool not run.
- Rust is pinned in `rust-toolchain.toml`, `rust-toolchain`, `mise.toml`, `.mise.toml`, `mise.lock` or `.tool-versions`, at the root.
- shfmt, shellcheck, betterleaks, cargo-nextest, cargo-llvm-cov, bats and bashcov are pinned in the last four of those files, by their own names or by the place mise fetches them from, such as `aqua:mvdan/sh`. mise knows bashcov only as `gem:bashcov`.
- Nothing pins the Ruby that runs bashcov, the SimpleCov that counts for it or the Bash that runs the tests. That Bash has to be 4.3 or later for coverage.
- Java is pinned in those four too, by `java` or `core:java`, for the model layer. Its version is three or four numbers after the maker's name, as in `temurin-21.0.12.1+1.0.LTS`, and what follows a `+` does not count. A Java that calls itself `25` is `25.0.0`. A build that its maker numbers in another way than Java itself, such as Corretto's or Zulu's, is no exact pin or another version, so the layer reads as not run.
- TLC is pinned in `mise.toml`, `.mise.toml` or `mise.lock`, as `http:tla2tools` with a version and the SHA-256 of its `tla2tools.jar`. The file does not say which release it is, so dod compares the checksum of the one on the search path, and a version by itself pins nothing.
- `dod prop` needs no pin, since the dod that judges runs those tests itself.
- proptest is pinned by the `Cargo.lock` that the property layer's command reads.
- dod never runs the tool manager. Where the search path holds mise's stand-in for one of these tools, the check reads as not run and names `mise exec -- dod check`, which puts the tools themselves there.
- Swift is pinned in `.swift-version`, and Xcode in `.xcode-version`. swift-format is the one of the pinned toolchain. SwiftLint is pinned with mise, as shellcheck is.
- A project that needs Xcode reads as not run on Linux, and never as does not apply.
- rustfmt and clippy number themselves apart from Rust. Their release is that of the `rustc` on the same search path, and only when both name one commit. Cargo has to carry the release's own number.

### Pins of Java, Python and Go

The rules above hold for these too. Gradle's and Eclipse's own two numbers are exact.

| What | Pinned in | Pins nothing |
|---|---|---|
| The JDK | `mise.toml`, `.mise.toml`, `mise.lock` or `.tool-versions`, as Java is for the model layer | `maven.compiler.release`, a Gradle toolchain's version, `.java-version` and `.sdkmanrc` |
| Maven | those four files, or `.mvn/wrapper/maven-wrapper.properties` | |
| Gradle | those four files, or `gradle/wrapper/gradle-wrapper.properties` | |
| A library or plugin of Maven | the project's own `pom.xml` files: a plain version, or a property or managed version that they give | a range, `LATEST`, a snapshot, or a version that only a parent outside the project gives |
| A library or plugin of Gradle | `gradle.lockfile`, `buildscript-gradle.lockfile`, `gradle/libs.versions.toml`, or a plain version in a `plugins` block | a version that a script computes, or a range |
| google-java-format, PMD and Checkstyle where dod runs them itself | the four tool manager files | the version of a Maven or Gradle plugin, which is not the tool's |
| JaCoCo | the `jacoco-maven-plugin` version or Gradle's `toolVersion`, or the four tool manager files | |
| Spotless and its formatter | the build file that sets it up, which names both versions | a setup that leaves the formatter's version to Spotless |
| Python | `.python-version`, or the four tool manager files | `requires-python`, and a `.python-version` of two numbers, such as `3.12` |
| ruff, mypy and Black | the four tool manager files, `uv.lock`, `poetry.lock`, `Pipfile.lock`, or a `==` line of `requirements.txt` or `requirements-<name>.txt` at the root | `pyproject.toml`, `setup.py` and `setup.cfg`, which say what is asked and not what is installed |
| pytest, its plugins, coverage.py and Hypothesis | the lock and requirements files of the row above, and for a program that mise installs on its own, such as `pipx:pytest`, the tool manager files | the same |
| Go and gofmt | the four tool manager files | the `go` and `toolchain` lines of `go.mod`, which are minimums |
| golangci-lint | the four tool manager files | |
| rapid | the `go.mod` that the property layer's command reads | |

dod runs the Maven, Gradle and Go on the search path.
For Python, ruff, Black and mypy it first takes the project's own `.venv` at the root, whether or not the shell uses it, and then the search path. Where Git tracks anything in `.venv`, its programs are the change's own: dod starts no tool of Python, and each check of them reads as not run.
The tests run under the Python of that `.venv`, or else the one that the `pytest` program on the search path belongs to. dod asks that Python for each plugin that pytest loads by itself, and one without a pin leaves the layer not run.
It runs no wrapper script, installs no package and sets `GOTOOLCHAIN=local`, so Go downloads no other toolchain.

## Settings

A project sets no number: every limit is the standard's. What it can set is judged so:

| Setting | How the stricter one counts |
|---|---|
| Linter, formatter and scanner settings files | The tool runs under main's and under the change's, and the findings of both count. A file that the change only lays out anew is the one exception, as [Another layout](#another-layout) says |
| The `Systems:` line | The systems of main and of the change together |
| A layer's commands | Every test that main's commands find on the change must also run under the change's commands, and one that main runs in the gate must run in a layer of the gate. A test the change deletes is listed |
| A layer's Runs column | `gate` wins over `after merge`. A layer waits only once main names the same workflow for it |
| A test runner's settings | Retries and focus refuse wherever they stand |
| The gate's workflow file | Listed when it differs from main's. No program check holds it |

## Rule file

- The block's markers are `<!-- dod:standard start -->` and `<!-- dod:standard end -->`.
- One marker missing, doubled or out of order stops the run (R8). A rule file with neither marker reads as a missing block: it is listed with the block to add, and the other checks run.
- A marker is a whole line, with nothing before or after it. Any other line that holds `dod:standard`, in capitals or not, counts as a broken marker, so a slip in both markers cannot make the block read as missing. A byte order mark before the first line, as some Windows editors write, is no part of that line. Anywhere else it is a slip.
- A tracked rule file that cannot be read may hold a broken marker, so the rule reads as not run and the gate refuses. That covers a file that is not UTF-8 and a link to a file Git does not track.
- What is listed never refuses: a missing or changed block and the points below.
- The cap is 8,192 bytes for the whole file.
- A second rule file is a tracked file that a coding agent reads rules from, in any folder, such as `CLAUDE.md`, a nested `AGENTS.md` or a file in `.claude/rules/`, `.cline/rules/`, `.clinerules/`, `.cursor/rules/`, `.github/instructions/` or `.windsurf/rules/`. The hooks, skills and workflows that Cline keeps in `.clinerules/` are none. One that is a link to `AGENTS.md`, or whose one line imports it, as in `@AGENTS.md`, is none.
- Paths are read from links and code spans outside the block, and not from fenced code or plain text. A word is a path when it has the ending of a known kind of file or starts in a tracked top-level folder. It is there when a tracked file or folder has it, or a part of it, as in `main.rs` for `src/main.rs`.
- A word such as `src/main.rs:42` is listed for its line number wherever it stands outside the block. When its file is gone, that is listed too, also in plain text or fenced code.
- The setup command, the gate and the single-file command are the lines `- Setup:`, `- Gate:` and `- Single file:`, or rows of a table, each with its command in backquotes. The gate's has to hold `dod check`, and the block's own line does. One in an HTML comment does not count, since no reader of the page sees it. dod does not run them for this rule.

## Tests run

- The layers and their commands are in the rule file's table, as section 7 of the design shows.
- dod makes each runner write its report: a JUnit profile passed to cargo-nextest with `--tool-config-file`, the JUnit formatter for bats, and TLC's own output.
- dod starts the JUnit formatter of bats in the C locale. That formatter ends in `tr`, and in a UTF-8 locale the `tr` of macOS stops at a byte that is no UTF-8, which a test may print. The tests themselves run in a UTF-8 locale. bats takes a formatter by its path from version 1.9 on, so an older one reads as not run.
- A layer with no command, a command with another runner, or a report with no passed test is a fail.
- **Stages.** The first is the static layer, which stands for the other rules that need no test. Proven merge is none of them, because it asks GitHub and the tests have to run with no network too. The second is the unit layer, the third the integration and property layers, and the last all the others. Coverage is read before the last, so a test of that stage counts for no line of the product. Where the change edits lines of a test that no stage before ran, dod reads them again after the last one. In the last stage the end-to-end layer comes after the others. dod finishes a stage that fails, and the later ones read as not run. `dod check --static` judges the first stage alone and says that it is no gate.
- **The command.** dod starts the runner itself, with no shell, so a command that needs one refuses. For cargo-nextest it passes on the options that choose tests or say how they are built, and for bats those that choose tests or say how many run at once. Any other refuses, such as `--retries`. `tlc` and `cargo semver-checks` take no option, and `dod prop` none but `--bytes`. bats, `dod prop` and `tlc` need the files or folders of their tests by name, with no `*`, inside the project. `tlc` starts the model layer and no other, and that layer takes no other runner.
- **Several commands.** A layer may have a row for each command, as a project needs whose code stands in more than one Cargo workspace. dod judges each as it would the layer's only one: each needs a test that ran, and one that fails fails the layer. The report names the command beside the layer. Coverage counts the lines that the tests of all of them ran. The rows of one layer have to say the same in the Runs column, and none may choose the same tests in the same words as another. The static layer and `cargo semver-checks` have one row, since their one command judges the whole project.
- **This shell's settings.** dod takes out of the environment of bats and `dod prop` what would make bats or a shell run a test in another way: every `BATS_` variable but `BATS_LIB_PATH`, `BASH_ENV`, `ENV`, the options of bash, and functions that bash exports. It takes `CLASSPATH`, `JAVA_TOOL_OPTIONS`, `JDK_JAVA_OPTIONS` and `_JAVA_OPTIONS` out of that of TLC.
- **The project's settings.** dod runs each test once. It takes out of its copy, and lists, each setting of cargo-nextest or cargo that would leave out a test, start another program in its place or count one that ran out of time as passed. It looks for the settings where cargo-nextest and cargo do, so a link on the way hides none, and names the file that the link leads to.
- **Another build.** A debug build stops a test at an overflow and at a failed `debug_assert!`, and a release build does not. A project may need its tests built that way, so a command with `--release`, or with a `--cargo-profile` other than `dev` and `test`, is listed in every report and refuses nothing. The report says whether main has the same.
- **Settings of the build.** The same is listed for each setting of the project that takes from its tests what a debug build checks. In `Cargo.toml` and in cargo's configuration these are `overflow-checks = false`, `debug-assertions = false` and any `opt-level` but 0. They count under `[profile.test]`, `[profile.dev]` and each profile that `test` inherits, also for a single package, and so does the line that has one of them inherit `release` or `bench`. In cargo's configuration `-C overflow-checks=off`, `-C debug-assertions=off`, `-C opt-level` and `-O` count too. dod builds the tests with these settings all the same. It reads every such file by itself, so it also lists a setting that another file or profile turns back, and one of a package that no layer tests.
- **Main's commands.** A property or fuzz test that one of main's commands finds has to stay in its own layer. Another test may move to any layer that dod runs, whichever runner that layer has, but not from one that main runs in the gate to one that waits for the merge. Where the layer has several commands, the first one's check names what is left out. Where dod cannot start one of main's, that is listed.
- **A test that did not run.** bats marks a skipped test, and dod does not count it as one that ran. A layer of skipped tests alone fails in the gate.
- Unit tests that take over 60 seconds together are listed. The time is cargo-nextest's own and leaves out the build. bats leaves the setup of a file out of its own, so dod measures bats from start to end.
- **Property layer.** For Rust, dod has proptest try 256 cases from a fixed seed, and counts them in proptest's verbose output. A number that a test gives a `TestRunner` of its own wins over that, so a test that tried fewer than 256 is a fail. proptest reads a seed from version 1.7 on, so an older one reads as not run, and so does a project with no tracked `Cargo.lock`. For Shell, each test is a script, and `dod prop` runs it once for each of 256 texts from a fixed seed, so dod counts the cases itself. A bats test in this layer has no counted case, so it is a fail too.
- **What `dod prop` runs.** Of a folder it runs each file that starts with `#!`, and none of the folders below. The text is the script's first argument, `$1`. The first text is empty and the later ones grow to about 64 letters, with white space, marks that a shell reads, and letters of more than one byte among them. None holds a NUL, which no argument can. A script that ends with anything but 0 failed on that text. `dod prop` then stops running it, and prints a command that runs it on the same text again.
- dod does not judge whether a test in the property layer is written as a property test, beyond that count.
- **Model layer.** TLC comes from the tla2tools file that mise holds at a version and a checksum, run on a pinned Java. Each config declares the verdict it must give, and one must fail.
  - `tlc models` runs each file in the folder `models` that ends in `.cfg`, and none of the folders below. Each is one test.
  - A config holds one line `\* Verdict: holds`, or `\* Verdict: breaks <name>` with the invariant or property that breaks. `deadlock` names a state with no step out of it. It checks the spec of its own name, or the one that a line `\* Spec: <name>.tla` names, beside it.
  - TLC gave a verdict only when its exit code and its message agree. A spec it cannot read is none, and neither is a run that stopped with states left to look at.
  - A config that says it holds has to name an invariant or a property, and TLC has to find a state.
  - TLC may not say which property over time broke, so a config that must break one names that property and no other.
  - A config that declares another verdict than on main is listed, and so is an invariant or a property that main's config checks and the change's does not.
  - TLC runs from dod's own copy of the pinned file, with a fixed seed. dod sets it no time limit, so a model has to be small enough to end.
- **A layer that runs after the merge.** Only end-to-end and model may, with `after merge: <workflow>` in the Runs column. dod reads that workflow's run on main's newest commit from GitHub. It passes when the run passed and its JUnit artifact holds a passed test, and prints the commit it ran. When that run failed or is missing, the gate runs the layer itself on the change, so a repair can pass. GitHub gives an artifact only to a signed-in request, so this needs a token. With no token or no network the layer reads as not run.
  - The workflow is named by its file in `.github/workflows`, such as `after merge: e2e.yml`.
  - A run is main's when it ran on the project's own main and no pull request started it. The one that counts is the finished one on main's newest commit. When several finished there, one that failed counts before one that passed.
  - While the runs on that commit are still on their first try, the newest one that ended on an older commit of main counts. When the workflow did not run on that commit at all, no run counts. Else a workflow that someone took out would pass for ever by its last run.
  - Any run that did not end as a success counts as failed. So does one that someone started again, from that moment on, since a pass that needs a second try is none.
  - The artifact is named `end-to-end` or `model`, or starts with that and a `-`, as in `end-to-end-macos`. dod reads each `.xml` in it, and in all of them that belong to the run. A test that was skipped did not run, and one that passed only when it ran again failed.
  - A report with a failed test, one that dod cannot read, or none, has the gate run the layer. So does an artifact of over 64 MiB, packed or not, or a run that kept more than 100. The report says why the gate ran it.
  - The change still has to hold a test of the layer, and for the models a config that must fail. dod lists them without running them. A config that it cannot read leaves the layer not run.
  - The first change that has a layer wait still runs it in the gate, because main does not name the workflow yet.
  - The gate runs the end-to-end layer for a change that edits a line of a test that no other layer ran. Main's run says nothing of it, and Coverage counts only lines that ran. So dod asks after all the others, a fuzz, smoke or contract test included, and the report says why the gate ran the layer.
  - Until then the layer counts as one that waits. So a test that main runs in the gate cannot move into it, even beside an edited end-to-end test.
  - The layer's runner has to be the pinned one here too, because the gate may have to run the layer on any change.

### Swift tests

- The runners are `swift test` for a package and `xcodebuild` for a project of Xcode. dod writes their output to paths of its own, and counts the tests that passed. No exit code proves that a test ran.
- **A package.** Swift Testing tests are counted from the file of `--event-stream-output-path`, and XCTest tests from the console output, because that file leaves them out. The JUnit file names no cases and shows a skipped test as passed, so dod does not read it.
- **An app.** Every test and case is counted from Xcode's result bundle, at a path dod names. No bundle, or no passed test, is a fail.
- A test with arguments counts each case. A loop inside one test counts as one test.
- A project may name one command that goes before `xcodebuild`, to pick its simulator.
- **Property layer.** A property test is a Swift Testing test that takes a list of seeds with `@Test(arguments:)`. It runs the saved seeds of earlier failures first, then `DOD_CASES` seeds made from `DOD_SEED`. For `xcodebuild` dod sets both with the `TEST_RUNNER_` prefix. dod expects the asked cases and the saved ones, and fewer is a fail. A table written by hand counts for none. No library is required, and a failure names its seed.

### The three added kinds of test

| Kind | Rust | Shell | Swift | Does not apply when |
|---|---|---|---|---|
| Fuzz | bolero tests run by cargo-nextest, a fixed number of inputs | `dod prop` with raw bytes | a test that takes bytes made from dod's seeds | No own code is tracked |
| Smoke | a named test command that starts what ships | the same | a named test that starts the built app or program | No crate or target builds a program or is published, and no tracked script starts with `#!` |
| Contract | cargo-semver-checks for a published library. A named test command for a program | a named test command | `swift package diagnose-api-breaking-changes` for a published package. A named test command for a program | No library is published and no program or script is tracked |

A Swift app's UI tests are its end-to-end layer.

dod cannot prove that a program reads no outside input, so fuzz applies wherever there is code.
Their commands stand in the same table, under `fuzz`, `smoke` and `contract`.
A project with a published library and a program has two rows for `contract`: the one whose command is `cargo semver-checks`, and another.

- **What a project has.** cargo says which packages have a program or a library, and which of them `publish = false` keeps from every registry. A manifest that cargo cannot read leaves smoke and contract not run. A package that main lets a registry take still needs its tests in the change that stops that.
- **Fuzz in Rust.** bolero draws new inputs in each run, and one commit has to get one verdict. So dod tells it to draw none, through variables that win over what a test sets. It asks each test for the folder where bolero looks for inputs that a project keeps, and puts its own 256 there, in the copy it runs. It counts the inputs in the line that bolero ends a test with. bolero writes that line from version 0.13.2 on, so an older one reads as not run, and so does a project with no tracked `Cargo.lock`.
- **The inputs.** Half are the texts of `dod prop`, and half are bytes of any value. They grow to about 1,020 bytes, from the same fixed seed. In Shell the script gets them on its standard input, since an argument cannot hold a byte of zero.
- **bolero's own engines.** They need a nightly Rust or other programs, and run until someone stops them. A project may run them beside the gate and keep what they find as inputs, which the gate then runs too.
- **Smoke, and the contract of a program.** dod takes the runners of the other layers, and does not judge whether the test starts what ships.
- **The contract of a library.** dod has cargo-semver-checks compare each published library with main's copy, and with no release in a registry, so the check needs no registry to hold one. When the version is the same on both sides, a break refuses and an addition does not. When the change raises it, the tool judges whether the raise is far enough.
- dod takes what a manifest sets for cargo-semver-checks out of both copies and lists it, because a project may turn off a check there.
- A library that main does not publish is compared with itself, which shows that the tool can read it, and is listed. So is one that is gone. When the tool cannot read main's copy even by itself, the change passes and the report lists that nothing shows whether it keeps the contract. Else no change could mend main.

### Java, Python and Go tests

- **Counting.** dod counts each test case of a JUnit file and never its total, which for Maven said 1 where 257 ran. A `flakyFailure` element is a retry. Go's tests are counted from `go test -json`, run with `-count=1` so that no cached result counts.
- The same runners serve the unit, integration, end-to-end, smoke and contract layers.
- **pytest** runs with the plugins for retries off: pytest-rerunfailures, pytest-retry and flaky. dod adds a plugin of its own, which names each test that ran, each that failed and each file that pytest could not read. A file that could not be read leaves the layer not run. So does a test that pytest found and that its report does not hold, such as one behind a fixture that ends the run, unless another test failed.
- **Code from outside the copy.** A project installed in Python's editable mode is imported from the folder it was installed from, and not from dod's copy. dod puts a file of its own on `PYTHONPATH`, which each Python that the tests start reads first and which notes every file that runs. A tracked file of the project that ran from the project's own folder, from `site-packages` or from another folder that Python imports from leaves its layer not run, and never passes. What a test writes for itself in the temporary folder is none, and neither is a module of Python's own library with the name of a project's file.
- **pytest's command.** dod passes on `-k`, `-m`, `-s`, `-W`, `--import-mode`, `--tb`, `--capture`, `--strict`, `--strict-config`, `--strict-markers` and `--doctest-modules`. Any other option refuses, but for those that say how much it prints. The command starts with `pytest` and names files or folders. dod keeps the working folder off the search path, as the `pytest` program does and `python -m pytest` does not.
- **The variables of this shell.** Those that set pytest, Hypothesis or coverage.py are taken out.
- **The project's settings.** As for cargo-nextest, dod takes out of its copy, and lists, each setting that would leave out a test or count a failed one as passed. Among them are `-k`, `-x`, `--deselect` and `--ignore` in pytest's `addopts`, `norecursedirs`, and names for tests that leave out pytest's own. A test that a `conftest.py` takes out runs all the same and is listed. dod splits an ini file of pytest into lines, values and sections as pytest does, so a byte order mark, a comment inside a value or an unusual line end changes nothing. It also gives pytest an empty `-k` and `-m` ahead of the command's own, so no selection of the project's holds. A set of cases that is empty, a test that pytest passes over in a class with a constructor, and an `async def` test of a `unittest.TestCase` that runs its tests no other way, leave their layer not run. So does a test that a file writes out and pytest did not collect there, such as one that was deleted, replaced or made a fixture: dod holds the functions named `test...` in the file and in its test classes against the code of what pytest found, and by name alone where a decorator stands on one. A command that names one test with `::` is not held so. Others are the `excludes`, `skipTests` and `testFailureIgnore` of Surefire, a test filter or `ignoreFailures` of Gradle, and `-run` or `-skip` in `GOFLAGS`.
- **Property layer.** Java: a JUnit parameterized test whose arguments are dod's seeds. Python: a test that `parametrize` gives the seeds 1 to 256, or a Hypothesis test under a profile of 256 examples that dod sets, which makes the same ones each time. dod counts the examples that Hypothesis made and the test took, so a test whose `assume` turns many down has fewer, and so has one with fewer than 256 inputs to choose from. Of dod's seeds it counts those whose case ran, so a skipped one is none. Go: rapid, with 256 checks and a fixed seed. Fewer than 256 is a fail. jqwik is not used.
- **Fuzz.** Python: as in the property layer, with Hypothesis on `st.binary()` or with the seeds. One input is enough, as for Rust. Java: a test that takes bytes made from dod's seeds, which no trial has run yet. Go: dod writes its 256 inputs to `testdata/fuzz` in its own copy.
- **Smoke and contract.** A named test command. Contract applies wherever own code of the language is tracked. So does smoke for Java and Python, and for Go it is set aside where `go list` shows no `main` package and no tracked script starts with `#!`.

## Honest tests

- Focus markers, retry settings and skips are read from the source and settings of each runner: `#[ignore]` and nextest's retries for Rust, `skip` and `BATS_TEST_RETRIES` for bats.
- dod reads the tokens of Rust and shfmt's syntax tree of Shell, so a comment or a string never counts, and what a macro is given does. rustc reads `r#ignore` as `ignore`, and so does dod.
- **A macro of the project.** dod expands none. It reads where each `macro_rules!` writes what it is given. So `ignore`, `cfg(...)` or `allow(...)` in a call counts as that attribute when the macro puts it into one, under the condition that stands there. A test that a rule of the macro may leave out counts as deleted, and so does one in a macro that nothing calls. Where two macros have the same name, each may be the one that is meant.
- **A skip needs a condition and a reason.** One that lacks either refuses, and no mark makes up for it. `#[ignore]` stands on every system, so only `#[cfg_attr(<condition>, ignore = "<reason>")]` can hold. In bats an `if`, a `case`, `&&` or `||` around `skip "<reason>"` is its condition. A condition that is always true, such as `all()` or `true`, is none.
- A test that no build can hold, under `#[cfg(any())]` or `#[cfg(not(test))]`, counts as a skip with no condition. A `cfg` for a system or a feature is no skip, and Coverage counts such lines as untested.
- A skip that holds needs its mark too, as Exceptions says. An older skip with no condition, reason or mark is listed.
- **Focus.** bats has the tag `bats:focus`. Rust's test runners have none.
- **Retries.** They refuse on main's own too: `retries` in a profile or an override of cargo-nextest, `NEXTEST_RETRIES` in cargo's `[env]`, a `retry`, `flaky` or `flaky_test` attribute, and `BATS_TEST_RETRIES` in any script that bats may read, also in quotes, in `(( ))` or after `for`. A count of 0 is none.
- **A project's own `skip`.** In Shell the word means the skip of bats, unless a function of that name surely reaches the call. That is one that the script defines, or that a file holds which it loads at its top level, in `setup`, or earlier in the same test. A load in a condition, a loop, a pipeline or a subshell may not run, so it does not count. A script that does neither may still call the project's own when every file that loads it brings one.
- For Swift a skip is `XCTSkip`, `.disabled`, `.enabled(if:)` and `Test.cancel`, and an expected failure is `withKnownIssue` or `XCTExpectFailure`. A retry setting of `xcodebuild`, of `swift test` or of a test plan refuses.
- For Java a skip is `@Disabled`, each `@Disabled...` or `@Enabled...` with a condition and each assumption. A retry is Surefire's `rerunFailingTestsCount`, Gradle's `test-retry` plugin and a retrying test annotation.
- For Python a skip is `skip`, `skipif`, `importorskip` and a `__test__` set to anything but a plain true value, such as `False`, with those of `unittest` such as `skipIf`, `skipTest` and `SkipTest`, and an expected failure is `xfail` or `expectedFailure`. dod reads them through whatever name the file imports them as. The condition is that of `skipif`, or an `if`, an `except` or a `match` around the call. `importorskip` is its own condition and reason. An expected failure needs a reason and no condition, since such a test runs all the same.
- A retry of Python is a `flaky` mark, `--reruns`, `--retries` or `--force-flaky` in `addopts`, or the settings `reruns` and `retries`. A count of 0 is none.
- For Go a skip is `t.Skip`, and the `if` around it is its condition. A build constraint is no skip, and Coverage counts its lines as untested.
- Java, Python and Go have no focus marker.
- `#[should_panic]` checks that the code panics, so it is an assertion and no expected failure. It also makes a test pass that fails, so a test of main that the change marks with it is listed. Rust's and Shell's runners have no mark for a test that is expected to fail.
- **A test that checks nothing** is listed: one of Rust with no assertion, no `unwrap`, `?` or other word that fails it, and no call of a function in the project's tests that has one. A bolero test is none, since a crash is what it looks for. In Python it is one with no `assert`, no `raise`, no `pytest.raises` or method such as `assertEqual`, and no call of a function that has one. In bats every command ends the test when it fails, so only a test of nothing but `run`, `echo` and the like is listed.
- **A fixed sleep** in a test or its helpers is listed, but for one in a loop, which waits for something.
- **A unit test that starts a program** is listed twice over. dod reads `Command::new` in the tests of Rust that stand beside the code and in the helpers they call, in Python the calls of `subprocess`, `os` and `asyncio` that start one, and in bats a shell or a path that the test starts. Then the unit layer runs a second time with no program on the search path, once it passed, and a test that fails only then is listed. bats and its tests keep the most common programs there, such as `sed` and `grep`, or none of them would run.
- That second run counts for no coverage. One that goes on for 10 seconds longer than twice the first is stopped. For Rust dod adds twice what it takes to list the tests right before, since cargo-nextest's report gives the time of the tests alone and a busy computer starts them slowly. There is none when the first took over 60 seconds. The report lists that dod could not tell.

## Fixes bring tests

- A test changed when a file of tests did in more than its comments, when a config of a model did, or when a function under a test attribute beside the code is new or edited. A test that the change deletes is none.
- A file of tests is known by its path: a folder such as `tests` or `spec`, or a name such as `test_x`, `x_test`, `x.spec` or `x.bats`. That holds for every language, so a change to code that dod cannot judge counts too.

## Coverage

- dod reads each changed file's syntax itself and marks the lines that hold executable code: inside a function body for Rust, a statement for Shell from `shfmt --to-json`. Blank lines, comments and lines of braces alone are not code.
- Such a line counts as run only when a coverage file holds a hit for it. A line that the file does not hold counts as untested (R3). So an exclusion mark, `cfg(not(coverage))` and code for a system dod does not run on take no line out of the count.
- A line a coverage file of Rust reports counts too, even where dod's own reading did not mark it.
- **A line the compiler gives no place.** The coverage file of Rust lacks some lines of a statement that ran, such as the last call of a chain. Such a line counts neither way when another line of the smallest statement around it ran, and as untested when none did.
- **What a macro writes.** The compiler files the lines of a `macro_rules!` body where the macro is defined or called, or nowhere, and those of a test that a macro writes anew, such as `proptest!`, under the macro's own source. So the lines of a definition count only where the file holds them, and the lines of such a test count neither way once cargo-nextest says that it ran. Both are listed. An attribute that only a tool reads, such as `#[rust_analyzer::test]`, makes no test.
- **A table of values** in a file of its own, such as `[1, u32::MAX]`, is no code. One that holds calls, such as `[Some(1), None]`, is none where only statics and constants take it in, since the compiler works those out.
- **Lines that ran and still count as untested.** The coverage file never holds them, so dod cannot tell: the body of a function under `#[async_trait]`, what `include!` puts inside a function, what a macro takes apart token by token, and a `const fn` that only the compiler calls. Moved into a plain function that this code calls, they count as run.
- **One run.** The unit, integration and property tests that Tests run judges are the ones that note what they reached, each of Rust with the build of its own command. cargo-llvm-cov makes the build do so and reads the notes, so the tests run once. They run without `cfg(coverage)`, since the project ships the code without it. A test's own lines count like any other. bats and `dod prop` note no line of Rust, so one that only they reach counts as untested.
- With a cargo-llvm-cov, a bashcov or a coverage.py that is not the pinned one, the tests run without its notes. Their rule is judged, and coverage reads as not run. So it does when a layer did not pass.
- **The changed lines** are those Git shows between main's copy and the change's, found after renames. A file that the change only [lays out anew](#another-layout) has none. No attribute or setting of Git hides a file. A file that a build takes in is read as Rust whatever its name: by `include!`, by a `path`, as the build script that the manifest's `build` names, or behind a link that ends in `.rs` or is taken in so itself.
- **The name that `include!` is given** is read from the tokens, also where `concat!` puts it together or an import calls `include!` something else. Where a macro's caller or a build gives a part of it, each changed file whose name may fit counts as Rust when it reads as Rust.
- dod takes out of its copy, and lists, each setting of cargo that would send the notes elsewhere or file one source's lines under another's name, such as `--remap-path-prefix`.
- The whole project's figure covers the lines that the coverage file holds, and for Shell and Python the lines of code of every tracked script and file. It is printed and compared with nothing.
- The rule does not apply when no changed line is code: neither dod's reading nor the file says so. Where the change touches more than comments, only a coverage file can show that.
- Where main names several systems, `dod check` judges no line. It writes the changed lines of each language into its result file, with the hits of its own system, and `dod join` counts a line as run when any system's run hit it. A line that no file holds counts as untested, and so does one that no run reached. [Several systems](#several-systems) says more.
- Tests of the unit, integration and property layers count. The end-to-end, fuzz, smoke and contract layers count for the changed lines of their own tests alone, once the gate ran them and every layer passed. A line of the product that only these layers reach counts as untested.
- **A file of tests.** For Rust it is one in the folder `tests` of its package, helpers included. For Shell it is a `.bats` file, or a script in a folder named `test` or `tests`. For Python it is a `conftest.py`, a file whose name says so, such as `test_words.py`, or one in a folder such as `test` or `tests`. Where a manifest builds a program or library from a folder of tests, or code outside one takes in a file from there by `path` or `include!`, no Rust file of the project is a file of tests, because dod does not follow what the product then holds.
- The models and a comparison of libraries run no line of a test.
- A change that edits several languages gets a check for each, and each has to reach 95% by itself.

### Swift

- **Lines of code.** dod reads them from the text form of `swiftc -frontend -dump-parse`, given the target's language mode with `-swift-version`, with the lines of `#if` blanked first. Only a line inside a function body counts, computed properties and closures included, plus a line that a coverage file reports. A constant's value has no count in any coverage file. A file the parser cannot read leaves the rule not run.
- A line inside an `#if` block that the build left out counts as untested.
- **A package.** `swift test --enable-code-coverage`, read with `llvm-cov`.
- **An app.** dod builds it with `CLANG_COVERAGE_MAPPING=YES`, reads the app from Xcode's result bundle, and reads each framework in `PackageFrameworks` with `llvm-cov export` against `Coverage.profdata`. Without that, code of the project's own packages that only an app test runs would count as untested.

### Java, Python and Go

- **Java.** dod reads JaCoCo's XML. It takes the lines that hold code from the line table of each class file, because JaCoCo leaves out a method marked as generated. A changed file that no class came from leaves coverage not run.
- **Python.** coverage.py runs under dod's own settings file, so no exclusion mark and no setting of the project takes a line out. dod marks the lines that hold code from Python's `ast`, and a line the data lacks counts as untested.
- coverage.py is 7.11 or later, since an older one may lose the lines of a process that ends at once or turns into another program. An older one leaves coverage not run. It may stand in the tests' Python or be a program of its own.
- Each Python that a test starts notes its lines, whichever language the test is in. One started with `-I`, `-E` or `-S`, or with a `PYTHONPATH` that the test sets anew, notes none, so its lines count as untested.
- coverage.py names some lines of a statement and not others, so a line counts as run when any line of its own statement did. The body of a `lambda` on a line of its own is a statement of its own.
- A docstring, a type for a name with no value, `global`, `nonlocal`, the lines under `if TYPE_CHECKING:` and a `.pyi` file hold no code, since Python runs none of them.
- **Go.** dod reads the cover profile. It asks `go list` for the files that another system builds, and their changed lines count as untested.
- 94% refuses and 95% passes, as in every language. A coverage file that dod cannot read leaves the rule not run.

### Shell

- **Who notes what ran.** dod names a small file in `BASH_ENV`, which each Bash reads before its script. It has that Bash write each command it runs, with its file and line, to a file of its own process, apart from what the script prints. So a script counts whoever starts it: bats, `dod prop`, another script or a test of Rust. The notes take time and room: 400,000 commands made a layer of 4 seconds take 11, and wrote about 70 MB, which dod removes. Each Bash also opens one more file, so a virus scanner that reads every file makes short tests a few times slower.
- **What bashcov does.** It counts the hits in those notes. dod does not have it run the tests: under it each script would get other options, and it takes a line of a text of its own, such as that of `eval`, for one of the file. It reads no `.simplecov`, and no variable of this shell for it or for SimpleCov.
- **Bash 4.3 or later.** An older one cuts the notes short, and the Bash 3.2 of macOS writes them between what a script prints. With one of these first on the search path, coverage reads as not run.
- **Lines of code.** Only a line of a command counts. One that holds nothing but a comment, a brace, a word such as `fi`, the end of a here-document or a redirection alone does not, since Bash notes none of them.
- **A command over several lines.** Bash names one of its lines, and which one differs by release. So such a command counts as one line when it ran, or as two where it ends on a line that another command shares, and the others count neither way. When it did not run, each of its lines counts as untested.
- **Code in a text of its own.** Bash counts the lines of a `$(...)`, an `eval` or a trap by themselves, so their numbers say nothing about the file. dod tells them apart by how deep Bash is and counts none. A `$(...)` of one command or one pipeline ran when the command around it did. The lines of a longer one count as untested, and the fix names them. Bash may give the command around it the number of a line in there, so that number counts for no other line than those the two share. The first command of a longer one always runs, as in `$(first || true)`, so it counts with the command around it where Bash gives that one a line of it.
- **A `$(...)` that Bash may pass over** stands in `${...}`, in a later part of `[[ ... ]]` or in a pattern of `case`. Bash does not say whether it ran one, so its lines count as untested too. Those on the line where that part starts, or on the last line of the command around it, count with that command. So `"${1:-$(pwd)}"` needs nothing.
- **A script for another shell**, such as `sh`, notes nothing when that shell runs it. Its lines count as untested, unless a test starts it with `bash`.

## Format, lint, types and files

- Lint runs on the change and on main, and also under main's settings files on the change. A finding is matched by its lint's name, its file after renames, and the text of the flagged line with spaces trimmed. Findings that match are paired one to one, and each unpaired finding of the change is new (R5).
- Settings that a linter or formatter reads from a file are applied twice, main's and the change's, and the findings of both runs count (R2). For a number in dod's own settings, the stricter value counts.
- Types and Format judge the whole project. Lint judges the change against main. A function over 100 lines is a lint finding: clippy's `too_many_lines` and dod's own count for Rust, for Shell the lines of each function in shfmt's syntax tree, and for Swift dod's own count from the parser, because SwiftLint's passes over computed properties.
- For Swift, swift-format is the formatter, SwiftLint the linter and the compiler the type check. Lint leaves `.build` folders out, which hold generated code. A setting of either tool that turns a rule off or raises a limit is listed as looser.
- **The team's own formatter counts where the project pins it.** For Java it is the one that the project's Spotless setup names, such as google-java-format, Palantir's or Eclipse's with the team's settings file, run through Maven or Gradle. With no Spotless setup, google-java-format as the tool manager files pin it judges the layout. A build that sets up a formatter plugin other than Spotless leaves Format not run, so dod's own pick never overrules the team's. For Python it is Black where the project's own files name Black, and `ruff format` where they name no other formatter. A project that names another, such as yapf or autopep8, leaves Format not run. For Go it is gofmt.
- For Java, PMD is the linter, with the rule set that the project names, else its quickstart set. Checkstyle counts `MethodLength` at 100 lines, without blank lines and comments, under a config of dod's own. [Java under main's settings](#java-under-mains-settings) says how.
- For Python, `ruff check` is the linter, dod counts function lines from what `ast` gives each function, and mypy checks every tracked Python file. [Python under main's settings](#python-under-mains-settings) says how.
- For Go, golangci-lint runs with `funlen` at 100 lines, and `go vet` with it. Types is the compiler, on each package and its tests.
- Code has to be laid out as main's settings and the change's both ask, but for a file that the change only lays out anew.
- A code file over 1,000 lines refuses and one from 500 is listed. Files, below, says how dod counts.

### Another layout

A project moves its code to another layout, such as two spaces in place of four, in one change that sets the formatter anew and runs it.

- dod takes main's copy of each file that the formatter judges and lays it out with the pinned formatter under the change's settings, again where one run is not enough. A file of the change that equals the result byte for byte holds only main's code.
- Main's copy of a file that moved is the one that Git pairs with it. It has to be code in the same language on main, so a text that a change turns into code answers to main's settings too. A link counts as the file that it leads to.
- rustfmt follows a `mod` line to a file of any name, so in Rust such a file counts whatever its ending is.
- A Shell script counts as laid out anew only in the dialect that it has on main. shfmt reads `((a))` as arithmetic in one dialect and as two subshells in another, and then writes other code. So an edited script answers to main's settings too where the `.editorconfig` files name another dialect than main's, and one that moved also where they name any dialect or where its name has another ending.
- The change's settings alone judge the layout of such a file (R2), and Coverage counts none of its lines as changed. So old code that no test runs does not stop the move.
- Main's settings still judge every other file: one with a line of the change's own, a new one, and one that moved and that Git no longer pairs with main's. So a change that loosens the formatter for code of its own refuses, and a move with other work in it refuses for the files that hold that work. So does one where main's settings keep the formatter from reading a file.
- A file that the change leaves alone counts as laid out anew when the change's settings would not alter it. So a change can also name the settings that main's code already follows.
- It is the same whatever makes the layout differ: a setting, a newer release of the formatter, or a main that was never laid out.
- A looser layout, such as a wider line, can be moved to as well. Every report then lists the looser setting. shfmt's `minify`, which drops comments, is one of those.
- Every other rule judges the change as before. A lint finding on a line that now breaks elsewhere reads as new, and a narrower layout can take a function over 100 lines or a file over 1,000. Such code is mended on main first.

### The two sides

- For a project on another host, `git ls-remote --symref origin HEAD` stands for GitHub in the next line, as [Proven merge on another host](#proven-merge-on-another-host) says. Where it does not answer, main is found on this computer in the same way.
- Main is the project's default branch on GitHub, whatever its name and whatever branch the change is meant for. Where GitHub does not say, main is `origin/main`, `origin/master` or the default branch of `origin`, and without those the local `main` or `master`. dod takes GitHub's newest commit of it where the change holds that, and otherwise the newest commit known here that the change holds. With none, Format, Lint, Files and Secrets read as not run.
- Each side is a copy of its tracked files in the temporary folder, so a settings file that Git does not track counts for nothing. A link that leads out of the project is left out of the copy.
- Both sides run on the toolchain that the change pins. Each has a build folder of its own, because cargo takes two copies of one package for the same package.
- The change's build scripts and macros run, as they do in any build of it.
- The temporary folder is removed however the run ends, because a small process outlives a dod that is killed.
- A main that does not build gives the findings it can, and the report says so. Its other old findings then read as new.

### Rust under main's settings

A project sets clippy in `clippy.toml`, in the `[lints]` of a manifest and in the flags of cargo's configuration, and rustfmt in `rustfmt.toml`.
Where main's differ from the change's, the tool runs on the change a second time with main's in their place.

- A package that moved is judged by the settings it had on main. A new package has none there, so clippy's own count, or those of main's workspace when it asks for them.
- dod passes clippy its flags last, so no setting turns off the count of a function's lines or every warning at once. A `too-many-lines-threshold` that main holds does count, and is listed while it is over 100.
- dod asks the file system which tracked file a tool opens by one of these names. macOS opens `Clippy.toml` for `clippy.toml`, and takes the old letter `ſ` for an `s`, so there such a file counts like any other. Linux opens neither, and there it counts for nothing.
- A manifest has to be named `Cargo.toml`. On macOS cargo opens a `cargo.toml` too, which leaves Lint and Types not run, as it does on Linux, where cargo finds none.
- clippy's count of a function's lines ends at a `/*` in a text, such as `"src/*"`, and leaves out a closure outside every function, such as the value of a `static`. So dod counts too, in each Rust file that clippy read, and code that a `cfg` left out of the build counts as well. Such a closure is a function to dod. One inside a function counts as lines of that function.
- dod's count follows clippy's: no blank line and none with only a comment, the same limit from `clippy.toml`, and the same `allow` or `expect` of the lint, also where it stands on a module and the function in that module's file. What only dod finds has the name of clippy's lint, so it pairs with what clippy found on main.
- A denied lint is judged like any other, and stops no build.
- Flags in cargo's configuration that turn a lint on count. Those that turn one off, and variables there that clippy reads, are taken out of the copies and listed. A build script that sets such a variable leaves Lint not run.
- Listed as looser: each lint that a `[lints]` table allows and clippy has on by itself, a function limit over 100, any other key of `clippy.toml` that does not plainly add findings, and any key of `rustfmt.toml` but the editions, a `max_width` up to 100 and `disable_all_formatting`, which dod turns back.

### Shell under main's settings

A project sets shellcheck in `.shellcheckrc` or `shellcheckrc`, and in the keys of `.editorconfig` that start with `shellcheck.`. It sets shfmt in `.editorconfig`.
Where main's differ from the change's, the tool runs on the change a second time with main's in their place.

- A file under another spelling of one of these names counts where the file system opens it, as for Rust.
- A script that moved is judged by the settings that it had on main, and a new one by those that main has for its place.
- dod names every script to both tools, so no `ignore` in a settings file takes one out.
- Nothing from outside the project counts: no settings file in the home folder or above the copies, and no `SHELLCHECK_OPTS`.
- A script that shfmt cannot read refuses, and leaves Lint not run. So does one that shellcheck cannot read, such as a `.sh` file for Zsh. On main such a script gives the findings it can, and the report says so.
- Listed as looser: each shellcheck setting but `enable`, unless it holds shellcheck's own default, and for shfmt `keep_padding`, `minify` and a dialect that a file names.

### The lines of a Shell function

- dod counts the lines between a function's brackets, without blank lines and lines that hold a comment alone, as clippy does. A `#` in a here-document is text and counts.
- A function within another counts for both, and a `@test` of bats is a function.
- No setting moves the limit. shfmt splits statements joined by `;`, so Format refuses a function that hides its length on one line.

### Python under main's settings

A project sets ruff in `ruff.toml`, `.ruff.toml` or `pyproject.toml`, in any folder, and in a file that one of these names under `extend`. It sets Black in `pyproject.toml`, and mypy at the root in `mypy.ini`, `.mypy.ini`, `pyproject.toml` or `setup.cfg`.
Where main's differ from the change's, the tool runs on the change a second time with main's in their place.

- dod names every Python file to each tool, so no `exclude` in a settings file takes one out.
- Black takes one settings file for a whole run. dod gives it the nearest `pyproject.toml` above each file that speaks to Black. Where the path of the temporary folder is long, Black gets `/tmp` as its own, since its processes meet at a socket there and the system limits how long the path of a socket may be.
- Where the change goes from Black to ruff, Black still judges it under main's settings, so the pin of Black has to stay in that change and can go in the next one. Without it, or with another Black on the search path, Format reads as not run.
- A file that moved is judged by the settings of ruff and Black that it had on main, and a new one by those that main has for its place. mypy judges a moved file at its new place alone, since each file that imports it knows it by that place.
- Nothing from outside the project counts: no settings file in the home folder or above the copies, and no variable of the shell that sets Python, ruff, Black or mypy.
- A file that does not parse refuses, and leaves Lint not run. On main such a file gives the findings it can, and the report says so. A setting that a tool does not know or cannot read leaves its check not run, also where mypy or Black only says so and goes on without it. Under main's settings what those two go on without does not count, so that a change can mend it.
- The project's own files at its root choose the formatter of Python, and a lock only gives its version, since a lock also holds what other packages need. What they set comes first: `[tool.black]`, then `[tool.ruff.format]`, or `[format]` in ruff's own file, then the table of a formatter that dod does not run, such as `[tool.yapf]`. Next comes what they list, at whatever version: Black, then such another formatter. ruff is a linter too, so its name in a list chooses nothing. Where none of these files names a formatter and one of them cannot be read, Format reads as not run and names that file.
- The lists are those of `pyproject.toml` as Python's standards, uv and Poetry write them, the groups of a `Pipfile`, `requirements.txt` and `requirements-<name>.txt`, and the tool manager's files other than `mise.lock`. A requirements file that a program wrote counts as one too, so where it holds Black for another package, `[tool.ruff.format]` chooses ruff.
- Listed as looser: for ruff and Black a `line-length` over 88, for ruff each lint setting that may take a finding away, such as `ignore`, `per-file-ignores` or a `select`, and for mypy each that may take an error away, such as `ignore_errors`, `disable_error_code` or `follow_imports`, for all modules or for some.

### Python types

- mypy runs under the Python that the project pins, with the packages that this Python has. So it sees what the project installed, and one that is missing is an error of mypy. dod installs nothing.
- mypy takes one file for each module name. Where it stops at two files of the same one, such as `one/run.py` and `two/run.py`, dod starts it once more for all of the folder that one of them is imported from. A module with a stub beside it, such as `fast.py` with `fast.pyi`, comes in one more start for its folder. So each file finds the modules beside it before those of another folder. The names are mypy's own, as the project's settings have it make them.
- Where another Python than the pinned one is found, Types reads as not run.
- mypy runs in one process, whatever `num_workers` the project sets, since it runs in parallel only beside its cache, and dod turns the cache off.
- mypy's defaults hold, so the body of a function with no types is not checked unless the project sets `check_untyped_defs`.

### The lines of a Python function

- dod counts the lines of a function's body without its docstring, blank lines and lines that hold a comment alone. A `#` within a text over several lines is text and counts.
- A function within another counts for both. An `async` function and a `lambda` are functions, and a class is none.
- The pinned Python reads the syntax. No setting moves the limit, and a statement that `;` joins to another is split by the formatter.

### Java under main's settings

- The build is the one whose files stand at the root: a `pom.xml` for Maven, and a `settings.gradle` or `build.gradle`, also with `.kts` behind it, for Gradle. Where both stand there, it is the one that the project pins. With neither, Types reads as not run.
- dod starts Maven or Gradle on a copy of its own, so the project's folder stays as it is. What an account keeps for them in its home folder counts, since a company's package server and the sign-in to it are set there. No variable of the shell that sets Maven, Gradle, PMD or Checkstyle does.
- **Spotless.** A setup counts as one when it holds a section for Java with one of the steps `googleJavaFormat`, `palantirJavaFormat`, `eclipse` and `princeOfSpace`. dod reads it from the tracked build files and runs Spotless in the build, which lays out a copy, and compares. A setup of which dod cannot tell the release of Spotless or of the formatter leaves Format not run. So does a Gradle script that sets Spotless up in another form than a block with a section for Java, such as `extensions.configure<SpotlessExtension>("spotless")`, one that names Spotless where no script says what it does, and a plugin with another name that lays code out, such as `formatter-maven-plugin`.
- Where main's setup differs from the change's, Spotless runs on the change a second time under main's. Every file of the build counts as a whole, since a setup may take a value from any of them: each `pom.xml` and Gradle script, `gradle.properties`, a version catalog, `gradle/verification-metadata.xml`, and what stands in `.mvn`, also where that is a link. So does the Kotlin and Groovy code in `buildSrc` and in a folder that a settings script with an `includeBuild` names, the files under `META-INF/gradle-plugins/` that name a build's own plugins, and each tracked file whose name one of these files holds, such as `config/eclipse.xml`, or a file found in this way. Of a name that the build computes in part, dod reads what is written before or behind a value, as in `${team}-format.xml` and `format-$team`. Where a script joins parts, as in `team + "-format.xml"`, it reads an end that starts with a sign or holds a dot, and a start that ends with `-` or `_`. What it does not read stands in [What a pass leaves out](../pass-leaves-out.md). Where main sets up no Spotless that dod can run, or its setup reads no file of the change, as after a module got another name, the change's own judges alone. Where the change takes the setup out, main's still counts beside google-java-format. Main's setup is looked up in main's own build and run by it, so it also counts where the change goes from Maven to Gradle or back, and that build has to be at its pin there too. Where it is not, dod says to take that build's files out in this change and its pin in the next one.
- Java code is no setting, also where a build is made of it, as in `buildSrc`: it is judged itself, and the change's own stands in both runs. So a value that main's script takes from Java code is the change's.
- Where main's build files cannot run with what the change holds, such as another pin of Gradle, Format reads as not run and says that it was under main's settings: change the build files first, and the pin in the next change.
- A setting that leaves files out, such as `targetExclude`, is listed as looser. One that checks changed files alone, as `ratchetFrom` does, keeps no note of what was read, as `upToDateChecking` may, or sets `skip` for Spotless is taken out of dod's copy and listed. A file that the setup does not reach is listed. So is one whose Spotless task a Gradle script turned off, and where no file is left, Format reads as not run.
- **PMD.** The rule set is the one that the `maven-pmd-plugin` or the `pmd` block of Gradle names for the module of a file, where it is a tracked file or one that PMD holds. One at an address on the network, or that a script computes or sets outside the first `pmd` block, as on a task, leaves Lint not run. Where main's rule sets differ from the change's, PMD runs on the change under both.
- A rule set counts with every file that it reaches. dod follows each `ref` to the tracked file that PMD opens, beside the set first and then from the root. It does the same for a tracked file that PMD opens before its own of that name, such as `rulesets/java/quickstart.xml`, and lists that one. Everything under `category/` and `rulesets/` at the root counts too. A `ref` that leads to no tracked file or to the network leaves Lint not run, and so does a file that Git tracks under another name, as behind a link.
- Main's rule sets judge the change from the places that they have on main, and a link or another file of the change there gives way to them. dod then reads what they reach in that copy. Where that is more than on main, such as a file that the change put where PMD looks first, Lint reads as not run.
- Where PMD cannot take main's rule sets on main itself, the change's own judge main's code too, so that a change can mend them, and the report lists the files. Of a set with one rule that is set up wrongly, the others still count. Where main pins another PMD than the change, a rule set of main's that the new one cannot take is not set aside, and Lint reads as not run: change the rule set first, and pin another PMD in the next change. One that the new PMD takes judges as always.
- dod names every Java file to PMD, so no setting of the plugin takes one out. An `exclude-pattern` in a rule set is taken out of dod's copy and listed. A rule set other than quickstart is listed as looser.
- PMD gets no class path, so a rule that needs the types of other packages finds less.
- A file that does not parse refuses, and leaves Lint not run.

### Java types

- The compiler is the one of the pinned Java, which Maven or Gradle starts on the code and its tests. A setting that lets an error pass, such as `failOnError`, `maven.test.skip` or a compile task that is off, does not count. dod takes what a `pom.xml` sets so for the compiler plugin out of its copy.
- A build that takes another compiler, by a toolchain, a `fork` with an `executable` or a `proc` of `only`, leaves Types not run. dod takes this from what Maven and Gradle themselves say of each compile step, so it holds wherever that is set: in a `pom.xml`, a property, `.mvn/maven.config` or a parent outside the project. There a setting that lets an error pass leaves Types not run as well, since dod cannot take it out.
- The copy is a Git repository with one empty commit of dod's own, so a build that reads the last commit finds one. It holds no branch, tag or older commit of the project.
- A build that stops before the compiler, such as on a package that it cannot fetch, leaves Types not run.
- A Java file that no build compiles is listed, since Types did not judge it.

### The lines of a Java method

- Checkstyle counts the lines of a method or constructor from its first bracket to its last, both included, without blank lines and lines that hold a comment alone. Those of a class or lambda within it count for it too. So a body of 98 lines passes, and one of 99 refuses.
- It measures no lambda, `static` block or other code outside a method by itself.

### Rust types

- Every tracked `Cargo.toml` has to build, with all its targets, in `cargo check`. A Rust file that no build reads is listed, since neither Types nor Lint judged it.
- With a tracked `Cargo.lock`, cargo runs with `--locked`.
- The examples in the documentation of each Rust library have to compile too, once the rest does. dod has `cargo test --doc` build them for the target that the project's cargo configuration names, and hands each program to one that does nothing. So no example runs: the first stage runs no test, and an example may need a server or a file that only its reader has.
- An example keeps its mark: `ignore` and `text` leave it out, `no_run` and `should_panic` ask only that it compiles, and `compile_fail` that it does not.
- A manifest's `doctest = false` leaves none out. dod takes out of its copy what a cargo configuration sets in rustdoc's place, and the flags in its `rustdocflags` that start with `--test-`, such as a `--test-args` that leaves an example out. Those flags are listed.
- rustdoc is often a line or more off, so the report names the nearest line that holds the code of the error. An example in a page that `include_str!` takes in is named by the file that takes it in, with no line.

### Shell under another name

- A file that a script has a shell run is Shell whatever its name, for every rule that judges Shell and for the limit on a file's length. A script reads it by `.`, `source` or `load` of bats, or starts it: as `bash started.txt`, as `bash <started.txt`, or as `./started` where it is marked as a program and has no `#!` line. `command`, `env`, `exec`, `run` of bats and the like may stand before that. Such a file may bring in the next one.
- dod follows the path from the project's root and from the script's folder, and passes over all of it up to the last part that only a run tells, as in `. "$folder/lib.txt"`.
  - A file where the path leads counts whatever it holds, since a shell runs one up to the first line that it cannot read. One that is started by its own path counts when shfmt reads it as Shell, because a built program is started so too.
  - Where the path leads to no file of the project, each file with the same last part counts when shfmt reads it as Shell.
  - Any other file of that name counts only when it holds a function, a loop, an `if` or a `case`, since a document or data can read as plain commands. The same goes for a name that dod knows in part, as in `. "./parts/$1.conf"`, for `load` outside a test of bats, where the project may have a function of that name, and for a shell behind a command that dod does not know, as in `timeout 5 bash lib.txt` or `echo bash notes.txt`.
  - A name that only a run tells, as in `. "$1"`, brings in nothing.
- A file that says it is Rust, Fish or Zsh is left to that language. One that says it is another language counts where the path leads to it.
- Main's own scripts say which files those are on main. So a finding of shellcheck in a file that a script first runs in this change is new, as one in a new script is.
- shellcheck asks such a file for a line that names its shell, as it asks a `.sh` file with no `#!` line: `# shellcheck shell=bash`.

### Files

- dod reads what Git holds for each tracked file, and the working copy only for an edit that is not committed. So no filter or line-ending setting of one computer changes the result.
- A file whose line endings alone differ from what is staged is no edit, whichever rule asks. Its text is the same when each line feed, with or without one carriage return before it, reads as the end of a line. A file with a zero byte is compared byte by byte. A file that Git writes through a filter or in another encoding, by `working-tree-encoding`, is no edit when Git finds it as staged. Any other difference is an edit, and so is another mode: the file as it stands then counts whole.
- In dod's copies of the change and of main, each file with the text that Git writes for it gets the line endings that the project's tracked `.gitattributes` asks for, those of the change on both sides, and Git's own bytes where it asks for none. The settings of a clone, a user or a computer count for none of it: `core.autocrlf`, `.git/info/attributes`, a user's own attributes file, an untracked `.gitattributes` or the shell's `GIT_ATTR_SOURCE`. So a commit that changes line endings shows as the change it is.
- Every line of a code file counts, blank lines and comments too, whether it ends as on Linux, on Windows or on an old Mac. Bytes that are zero are passed over, so the two bytes that some Windows programs write for each letter change nothing for English text. A letter such as `上` holds the byte of a line end in such a file, which can then count for more lines than it has, and never for fewer. Saved as UTF-8, it counts for what it has. A document or a data file has no limit.
- Capitals in a file's name do not keep it from being code for this rule.
- A link with the name of a code file counts the lines of the tracked file it leads to, since the compiler reads that file as code: `table.txt` behind `table.rs`, also over other links and folders. Main's link counts so for main. A file that is code or built by its own name is judged there alone. A link to anything else, such as a file outside the project, counts for nothing.
- A file that Rust takes in as code counts whatever its name: one that a `path` names, in an attribute or in a `Cargo.toml`, or that `include!` puts in place, also from another such file. dod finds it by the last part of the path, so a document of the same name in another folder could be the one. It therefore counts only when its text reads as Rust. Where a macro's caller or the build gives the name, plain values alone do not count, since a list of numbers in JSON reads as Rust too. Main's own sources say which files those are on main.
- A file that a script has a shell run counts too, as [said above](#shell-under-another-name).
- A code file over 1,000 lines on main, under the same name or the one it moved from, is listed even when it grows. A copy of it is a new file.
- A built file is told by the bytes it starts with, whatever its name: programs and libraries of Linux, macOS and Windows, Java classes, WebAssembly, library archives, LLVM bitcode, Android programs, RPM packages and Rust metadata.
- Another file is a built one when it holds a zero byte and has a name that only built files have, such as `.jar`, `.pyc`, `.zwc` or `.so.1`. After `.so.` only a version counts.
- A built file that main has too is listed, even when its content changed.

## Secrets

- betterleaks scans each content that the change's commits wrote, so a secret that a later commit takes out still refuses. A merge commit counts for what none of its parents had.
- The working copy counts too, and so does what is staged where the working copy has something else.
- A shallow clone that is cut off at a commit of the change leaves the check not run, unless the commits it has hold a secret already.
- dod has Git show what the commits hold, whatever `git replace` or a graft puts in its place on one computer.
- A finding is matched with main's as a lint finding is: by its rule, its file after renames and the text of its lines. Each commit is judged beside the commit of main that it was written on.
- A rule may ask for several parts, such as the two halves of a key. Each part counts as a finding, so a change that writes one beside a half that main has refuses. A part that only names something does not count, by the last word of its rule's name: a user name, an id, a host, an address or a public key.
- dod writes those contents to its temporary folder and has betterleaks scan them there. A link is written as the path it holds, so nothing outside the project is read.
- `.betterleaks.toml` at the root is the one settings file that counts. Under main's and under the change's, the findings of both count.
- A mark in the code, a list of known secrets and the variables of the shell take no finding out. betterleaks asks no issuer whether a secret works.
- Listed as looser: each rule of betterleaks that the file turns off or changes, and a `prefilter` or `filter` of its own.
- Settings of the change that betterleaks cannot read leave the check not run. When it cannot read main's, that is listed, and betterleaks' own count in their place.
- The report names a secret by its file, line and rule.
- betterleaks does not name each half of a key, and a tool may print a piece of a secret. So where a tool's log names a file that holds a secret, the report leaves out the whole log and says so. The same goes for the text that the rule file's check quotes.
- That holds for the files as the tools read them, in the working copy, for a link to such a file, and for a script under the name it had on main.
- The lines that dod writes itself may name a setting or a version of such a file. In every line of the report, each run of 12 characters from a secret that betterleaks found reads `[secret]`. So does one from another word of 16 or more characters in the same file that may be the other half of a key: it has small and capital letters, with a digit or at least 32 characters, or it has letters and digits and none of `+`, `/`, `-` and `_`.
- A run that stands in the name of a tracked file, in main's newest commit on GitHub or in the address of its merge rule is printed. The path of a file that is missing can read `[secret]` in part, where a link in such a file holds it.
- An error that the compiler gives no code is named so, since its words quote the code.
- A file or a program whose name holds a secret is named with `[secret]` in its place.
- An error in a TOML file names the line and quotes none of it.
- betterleaks takes a file for an archive by its name too, such as `deploy.tar.env` or `keys.zip`, and then reads nothing of a text file. So dod has it scan each file that it could not read a second time under a plainer name, such as `deploy_tar.env`. The report has the file's own name, and only a rule of betterleaks that goes by the name sees the other one.
- What betterleaks still could not read, such as a broken archive, is listed.
- Listed as an `.env` file: `.env` and `.env.<name>`, tracked or not, that no `.gitignore` of the project ignores. One with `example`, `sample`, `template`, `dist` or `defaults` in its name is there to be shared.

## Exceptions

- The line above a skip, expected failure or silenced check reads `// dod: #123 until 2027-03-01`, or `# dod: #123 until 2027-03-01` in Shell and Python. It stands right above, with no blank line and no other word.
- In a project that is not on GitHub, the mark may name an issue key, such as `ABC-123`, in place of the number. dod does not ask whether the issue exists.
- One mark covers all that its line silences or skips. dod judges each of them by itself.
- The date is compared with the commit date, in UTC, of the main commit judged against (R7).
- A date may lie at most 180 days after that commit date. A later one refuses.
- A change that moves an end date later is listed with both dates.
- **Which one is old.** An exception is old when it pairs one to one with one of main's that has the same words, mark, file and item around it. Its line may move. One whose mark the change edits or takes out is new, so an ended mark cannot be cut off to have it read as older than the rule.
- **What silences a check.** For Rust: `#[allow]` and `#[expect]`, on an item or handed to a macro of the project that puts them there, one exception for each lint they name, `rustfmt::skip`, a `cfg` that names clippy or rustfmt, and `clippy::msrv` or `clippy::cognitive_complexity`, which move a limit. For Shell: `# shellcheck disable=`, one for each check, a `# shellcheck shell=` that names another shell than the `#!` line, a `# shellcheck extended-analysis=` that turns some of its analysis off, and a `# shellcheck source=` that keeps it from a script of the project. For Swift: `swift-format-ignore` and `swiftlint:disable`, one for each rule they name. Its mark is written as in Rust, with `//`.
- For Java: `@SuppressWarnings`, `NOPMD`, `CHECKSTYLE:OFF` and `spotless:off`. For Python: `noqa` and ruff's own comments, one for each check they name, `type: ignore`, one for each error it names, a `mypy:` comment that loosens, `@no_type_check`, `fmt: off` and `fmt: skip`, and the comments of isort that ruff obeys: `isort: skip_file`, `isort: off`, `isort: split` and `isort: skip`. `fmt:` counts after a `;` too, as Black reads it. Two more need a mark, since mypy says nothing of them: a branch that runs and that mypy passes over because of `TYPE_CHECKING` or `MYPY`, where it does more than give names a value, and a `.pyi` file beside the `.py` file of the same name that leaves a type open: a `__getattr__`, `Any`, `Incomplete`, or a function whose types are not all written. `pragma: no cover` silences nothing, because dod reads no such mark. For Go: `//nolint` and `//lint:ignore`.
- **Which `shell=` is one.** shellcheck judges the whole script for the shell that the first `shell=` above every command names, and passes over the later ones. Where the `#!` line starts another shell, no finding is about what that one cannot run. `ash` counts as `dash`, `bats` as `bash`, and a version number is no part of a name. With no `#!` line, or with one that names no shell, there is nothing to compare it with. shellcheck asks for the directive in both, and behind `env -u LANG` too, where it does not find the shell itself.
- **Which `extended-analysis=` is one.** shellcheck follows what a script does with its values, and the first `extended-analysis=` above every command says how far. `false` and `none` turn that off, and `local` stops it at a sourced file. `true` and `full` are shellcheck's own setting. It counts for the whole script, so an edit of the first command does not make an old one new.
- **Which `source=` is one.** shellcheck follows a script into each one that it takes in with `.` or `source`, and finds what they do wrong together. A `source=` names the file that it reads there. The nearest one around the command counts, the first where several stand together, and one above every command counts for the whole script. dod asks the file system which scripts of the project the command may open, [whatever their names](#shell-under-another-name): each one that its path leads to from some folder of the project, since a script may go to another folder first or start the path with a variable. It is a silenced check where there is such a script and the directive leads to none of them. Where there is none, or only a run tells the whole name, shellcheck asks for the directive itself, so it silences nothing. Each command that it hides a script from is an exception of its own, so one that a later change adds under an old directive is new.
- A deleted test is one that main has and the change lacks, by its name and the modules around it. One of the same name that is new in another file moved. Where a macro may leave it out, the report names the macro. A whole file of tests in a language that dod does not read is named by its path, and so is a config of a model. A script that main's `dod prop` ran and the change's does not is named too, with why: it moved out of the folder, or its first line does not start with `#!`.
- Looser settings and stated claims are named one by one under the rules that find them. This rule counts them and says where.
- When a source cannot be read, or the pinned shfmt is missing, this rule and Honest tests read as not run.

## What was asked for

- A commit message of the branch names the issue with `Closes #123`, `Fixes #123` or `Refs #123`.
- dod reads the issue from GitHub. Each acceptance line is a task-list line that ends with `Test: <name>`. A full stop after the name ends the sentence. It belongs to the name only inside the name's own backquotes, or where the name has none and a test that ran is called so.
- It refuses a change that names no issue, an issue with no acceptance line, a line with no test, and a named test that did not run and pass.
- With no network the check reads as not run.
- For a project on another host it reads as not run, and says that dod reads no issue there. Its commits are not asked to name one.
- The report records a checksum of the issue's text, since an issue can be edited after a commit.

Which issues count:

- The commits are those that main's newest commit on GitHub lacks. A commit of main that the branch merged names nothing for the change. On main itself no commit is left, so the rule refuses.
- Proven merge refuses a branch that lacks that commit of main. The commits are then those that the main known on this computer lacks, which may be older and leave some of main's own among them.
- The word may be in any capitals and may end in a colon. The number stands right after it, as in `Closes #123`. An issue's address, or a number of another project such as `owner/name#123`, names none.
- Every issue that a commit names counts, so an easy one named beside a hard one takes nothing away.
- A pull request is no issue, though GitHub numbers both alike. Its number is passed over, and a change that names nothing else refuses.

Which lines and tests count:

- An acceptance line is an item of a list with a box, ticked or not. Its words are its first paragraph, without the marks for code or emphasis. An item in a comment or in fenced code is none.
- The name is what follows the last `Test:` of those words. It is the test's name as the report prints it, such as `sample tests::doubles_two`, or a part that ends it and starts at a module, such as `tests::doubles_two` or `doubles_two`. For bats it is the sentence of the test, with or without its file before it, and for `dod prop` or TLC the path of the script or the config, or the end of that from a folder on. A part of a word names nothing.
- When several tests have the name, every one of them has to pass.
- The test has to run on the change. One that is skipped or marked to be left out did not run. Nor did one in a layer that main's run stands for, so a line that names it refuses.
- A test that no layer ran refuses. While a layer has not run, the test may be in that one, and the check reads as not run.
- A test that failed is listed under tests run alone, so that it is one thing to fix. The rule waits for it.

What leaves the check not run, beside the network: a main that is not known, an issue that GitHub does not show or that moved to another project, and a clone that is cut off at a commit of the change.

A project of documents alone has no test to name, so this rule refuses each of its changes.

Anyone may write an issue. So the report prints at most 100 characters of a line or a name, and a space for each character that a terminal takes for an order.

## Release

- A change that raises the version in `Cargo.toml`, or in a `VERSION` file, is a release change.
- It refuses a version that an earlier tag names, a missing heading in `CHANGELOG.md`, missing notes in `docs/releases/<version>.md` and missing text under `## Roll back` in those notes.
- On a tag, the host runs `dod release <tag>`: the tag names the files' version, and a program that ships prints it.
- Crash reports are a rule for agents. A line in the notes about them prints as stated.

Which versions count:

- The files at the root give the project's version: `VERSION`, and by language:

| Language | Version file and place |
|---|---|
| Rust | `Cargo.toml`, under `[package]` and `[workspace.package]` |
| Java with Maven | `pom.xml`, the project's `<version>`, with a property that the project's own files give it |
| Java with Gradle | `gradle.properties`, `version` |
| Python | `pyproject.toml`, `version` under `[project]` or `[tool.poetry]` |
| Go | none of its own: `VERSION` |
| Shell | `VERSION` |

- A Maven snapshot and a Python development release, such as `1.2.0.dev1`, are no release, so raising to one refuses nothing.
- A version that a build computes, such as one a Gradle script sets or one that `pyproject.toml` leaves to a program with `dynamic = ["version"]`, cannot be read and leaves the rule not run.
- The files at the root are read first. Only where they give none does each such file in a folder below count, so a crate's own number beside the project's is no release.
- Each version is held against main's version in the same file, or against all of main's where main has no such file. A renamed file keeps its version.
- A version that differs from main's and is not plainly lower counts as raised. So two pre-releases of one version count as a raise, whichever came first. A lower one is no release, so a revert passes.
- Where main gives no version, nothing is raised. `dod release` judges a project's first one.
- A version file that cannot be read leaves the rule not run, and so does a main that cannot be found.

Which parts count:

- A tag names a version alone, after a `v`, or after a name, as in `tool-v1.2.3`. A name that is another package's leaves the tag to that package. An earlier tag is one that holds neither the commit judged nor a later one.
- A copy with no tag at all cannot show that a version is new, so the report lists that.
- The heading in `CHANGELOG.md` may hold more than the version, such as a date. An entry starts at a heading whose first word is a version or `Unreleased`, or that has a version after `Version`, `Release` or the name of a package. A heading that names the version in other words, above the entry of another one, is the changelog's title and no entry.
- Text has to stand under it, and in the notes beside the way to roll back. A comment is no text, and a heading in fenced code is no heading.

What `dod release <tag>` adds:

- The tag has to name the version that the files at the root give, all of them. Where only packages have versions, it names one package's.
- It judges the commit that is checked out, and refuses when the tag is on another. A copy without the tag is judged and listed.
- dod builds the programs of each package with that version by the pinned Rust, in its copy of the project, and runs each with `--version`. The first version it prints has to be the package's. One that does not build, end well or end in ten seconds reads as not run.
- Listed, and not run: a program of another version, one behind a feature that is off by default, and the scripts of a Shell project, since one that knows no `--version` would do its work.
- Listed, and not run: each program of a Java, Python or Go project.
- A dod that is older than its newest release judges no tag, and neither does one that cannot learn which that is.
- It prints the release rule alone, with no verdict, and exits as `dod check` does.

## Proven merge on another host

A project whose `origin` is not on github.com is read with plain Git ([decision 0013](../decisions/0013-bitbucket.md)).

- `git ls-remote --symref origin HEAD` gives main's name and newest commit, with the user's own Git sign-in. dod starts it with no terminal and with the questions of Git, SSH and Git Credential Manager turned off, and gives it 20 seconds. A sign-in helper that opens a window of its own in spite of that is not held back.
- A sign-in that Git has saved is used. One stays unread: a sign-in in a GnuPG store that would need its passphrase typed in the terminal, or that Git Credential Manager keeps there on a computer with no display and no SSH session, since dod does not hand on `GPG_TTY`.
- A checked-out commit that lacks that commit refuses.
- A commit that holds it reads as not run: nothing dod can read stops a merge there. It never reads as a pass.
- Only the line for `HEAD` itself counts, with the full name of a commit. A pushed branch whose name ends in `/HEAD` is in the same answer and is not taken for main.
- With no answer, Proven merge reads as not run, and the other checks take main from this computer. dod does not repeat Git's own words, since they may hold a password. The report then has a line `· unknown`, which says that dod could not tell whether the branch holds main's newest commit, and `dod show proven merge` gives the reason and the way to mend it. The hand-over leaves that line out.
- The merge rule is listed as not known.
- dod's newest release is still read from GitHub.
- With Proven merge and What was asked for not run, `dod check` refuses every change there and the verdict is never done. Such a project runs `dod report`.
- Where either reads as not run, the hand-over names it as not read on this host, with no fix to make. A branch that lacks main's newest commit is refused with its fix, which is to take in main. The hand-over names no `gh` command.
- A layer with `after merge` in the Runs column reads as not run, since dod reads such a run on GitHub alone. The report says to run it in the gate.
- The report lives where the user keeps it. dod posts nothing.
- A project that is not on GitHub has no host run, so it names one system, as a private project does.

## Proven merge and Exceptions on the host

- The project is the one that the remote `origin` names on github.com, and main is its default branch there. A pushed branch that is named main is not taken for it.
- The address that counts is the one Git fetches from. A second address of `origin`, which only takes pushes, decides nothing. An address counts as it is written, and otherwise as Git's settings rewrite it. dod does not read SSH's settings, so a short name for GitHub counts only where Git's `url.<address>.insteadOf` spells it out. With no remote `origin`, Proven merge reads as not run. Any other remote is on another host and is read as [Proven merge on another host](#proven-merge-on-another-host) says. Its not-run words still name `git remote set-url origin` with the address on github.com, for a short name of GitHub.
- A checked-out commit that lacks main's newest commit on GitHub refuses. One that holds it is judged beside that commit, whatever `origin/main` says on this computer. A parent that `git replace` or a graft gives a commit on this computer alone does not count.
- On GitHub, a run may check out a merge of the change and main that GitHub made. That merge holds main, and is then what dod judges.
- With a history that is cut short, dod cannot tell, and Proven merge reads as not run.
- A failed check refuses under its own rule, and does not count a second time here.
- dod reads GitHub's active rulesets on the main branch with no sign-in. The rule has to require a check and an up-to-date branch, and to block deletions and force pushes. What is missing is listed, with the settings to add.
- dod cannot know which required check runs it, so the report names those that a merge needs.
- Where classic branch protection holds the branch and the rulesets lack something, the report says that dod cannot read it and how to move to a ruleset. A token changes nothing, because only an administrator's could read it, and two computers would then print two reports.
- A merge rule that GitHub does not give is listed, with the reason.
- Why GitHub could not be read is told in dod's own words, since a report is read by others. Curl's words may hold a proxy's password, and GitHub's the address of the computer.

### dod's newest release

- The newest release is the highest version among dod's releases on GitHub. A draft or a prerelease is none, and with no release yet none is newer.
- An older dod judges nothing: every rule reads as not run.
- When the releases cannot be read, or one names no version, the report says so, Proven merge reads as not run, and no missing or changed block is listed. The other checks run.

## Several systems

`Systems: linux, macos` below the heading `## Test layers` names the systems that the gate has to pass on.

- main's line and the change's count together, each system once. A line that names no system, or one that dod does not run on, refuses.
- `dod check` runs whole on one system. Where main names two it leaves coverage waiting, and its own words say that the gate is `dod join`.
- Where only the change names a second system, `dod check` judges coverage by the lines that ran on its own. The project may run no `dod join` yet, and no change may leave its lines to one that nobody runs.
- **What `dod join` reads.** Each file it is given, and each `.json` in a folder it is given, at any depth. It asks GitHub for main's newest commit by itself, builds nothing and runs no test.
- **Which file counts.** One that this same version of dod wrote in a whole `dod check`, on the checked-out commit beside main's newest one, with no uncommitted change. One that does not count refuses, even beside one of the same system that does, since nothing says which came last.
- **A system with no file refuses** (R11). A job that was skipped or cancelled, or that broke off, leaves none, so `dod join` never reads how a job ended.
- **A system with no job.** `dod join --own <system>` says that its result comes from a computer of the project's own. That changes no verdict. A missing file then reads as one that this computer did not send, and GitHub is not asked about a job.
- **Each rule has to be met by each run by itself.** The verdict in a file counts for nothing. `dod join` makes its own from the results of the checks, and a result in words that dod does not write reads as not run.
- **Coverage is judged once,** over the lines of every file together (R3, R4). A line counts as run only by the hit of a run. The files name each changed file by its path, with any secret in it masked.
- What every system says is told once. What only some say stands beside the name of the system, as in `on macos`.
- **Documents alone, in dod's own gate.** Before it waits, `verdict` asks [one script](../../scripts/documents-alone.sh) whether the change needs the Mac. It needs none only where all of this holds, and then no `dod join` runs (R11, [decision 0017](../decisions/0017-documents-alone.md)):
  - Both judges passed it on Linux. Each result is a whole pass of the head commit beside main's newest, which the head holds, and leaves no line to `dod join`.
  - Git's plumbing, with no renames, names at least one path between main and the head. Each is `README.md`, `CHANGELOG.md`, `VISION.md`, `SECURITY.md` or a `.md` file under `docs/`, and on each side a plain file or none.
  - Anything that cannot be read counts as no, and the change waits like any other.
- With no `Systems:` line, one file of any system is enough, and `dod check` judges its coverage by itself.
- **In the workflow** the job `gate` runs with `if: always()`, because GitHub counts a skipped job as a success. It builds nothing of the change. In dod's own gate the job `verdict` waits for the Mac and runs `dod join`, and `gate` only reads how the jobs before it ended. GitHub lets a job with `always()` run on in a run that it cancels, so a wait there would hold up the gate of a newer push. The job that comments holds the one token that may write, and checks nothing out.

## The stored proof

Only a private project has one, because GitHub refuses no merge there on a free plan.

- `dod check` stores it when the gate passed on a commit with no uncommitted change, in `dod/` in Git's common folder of the clone, one file for each commit. Linked working copies share it, and no tracked file changes.
- It holds the commit, its tree, the main commit judged against, dod's version, each result and the checksum of each log.
- It is written whole or not at all.
- A system the project names that did not run reads as not run, because no host runs it. So no passing proof is stored, and such a project names one system for now.
- A layer that runs after the merge stores a proof of its own. GitHub runs no job for a private project.

## The push guard

`dod guard` is the command a project puts in Git's pre-push hook. It reads what Git gives the hook on its standard input.

- A branch push passes only when the newest commit of each branch it sends has a stored proof of a passed check for that very commit. A missing, failed or partial proof, one of another commit and one that cannot be read each refuse (R16).
- It passes the delete of a branch and a release tag on to the project's own hook rules.
- It does not ask whether main moved since the check.
- A push with `--no-verify` or another hooks path skips it. A cc-safety-net rule refuses the plain form for agents, and [what a pass leaves out](../pass-leaves-out.md#a-private-project) lists what stays.

## Proven merge in a private project

- dod reads GitHub with a token from `GH_TOKEN` or `GITHUB_TOKEN`, and posts nothing. With no token the check reads as not run.
- It passes only when the guard is set up in the push hook, since no rule on GitHub holds the branch.
- The report lists each way round, and each commit on main whose tree no stored proof holds. A squashed merge of a branch that held all of main keeps the tree, so its proof counts.

## Rules for agents

Outside the verdict, shown in their own section as not checked: a failing test before the code, evidence before a claim, the cause before a fix, a lesson as a lint step or test before a written rule, secrets in a named store, and crash reports.

The report names them. The hand-over holds what each asks.

## The hand-over

`dod show handover` tells a coding agent how to close the gaps of the last report. It judges nothing.

- **Order.** The gaps stand in the order and under the numbers of the list. A broken rule file comes first and Proven merge second, since a branch that takes in main's newest commit can bring more to fix. The rules of the first stage follow, then the tests, the coverage and what was asked for.
- **Done when.** Each gap names the quickest command that lists it while it stands: `dod check` for the tests, the coverage and what was asked for, and `dod check --static` for any other. That one refuses nothing for Proven merge, and lists it all the same. A tag's gaps name `dod release <tag>`. The gaps of several systems name `dod join`, since no single system can show that they are closed.
- **What this host cannot answer.** A rule that reads as not run because the host is not GitHub is no gap. It is named after the gaps, with no number and no command, and the verdict still reads not done.
- **The end.** The rules for agents come after the gaps, each with what it asks. The never list of [the standard](../../standard/rules.md#never) comes last, also when nothing is left to fix.
- A bounded check in [issues.rs](../../crates/dod/src/issues.rs) holds dod to one place for each gap, in order and with its command, and to the never list as the end.
- A report that dod cannot keep has no `dod show`. `dod check` then prints the hand-over before the report.

## The comment

`dod show comment` writes the last report for a person, as Markdown.

- **The heading** is one of three. Passed, when the gate passes. A number to fix, when an issue is more than a system with no result. Not finished, for the rest. A report of the first stage alone never reads Passed.
- **A system with no result** is not counted as something to fix, and the gate refuses for it all the same.
- **Why it gave none** comes from GitHub's own record of the jobs of the run, which `dod join` asks for only then and which needs `actions: read`. No computer took the job, a condition skipped it, or it ended before dod did. Where GitHub does not say, or two jobs of that system differ, the comment says that there was no result. With `--own <system>` it says that no result came from the own computer. A result file cannot say it, since a job that ran the change's code wrote it.
- **What to fix** is a list of at most ten, each with its place, the tool's words and the fix. The rest is a number, with a link to the page of the run.
- **Words of a change** stand in code marks on one line, and are cut at 240 letters. So a test, a file or a tool's words never mention a person, link, close an issue or become HTML.
- **An old report** gives no comment and exit code 2, because nobody sees the files beside a comment. The report of a release gives none either.
- **A mail.** GitHub mails a new comment and not an edit. So the workflow edits the comment while its heading stays of one kind. When the kind changes it posts a new one and then deletes the old one.
- **In dod's own project** Passed needs both judges. The comment is that of the change's own build, and names the last release only where that one refuses for something else. Where only the last release found something to fix, its words lead. [Releasing](../releasing.md#two-builds-judge-each-change-to-dod) says more.

## Verdict and score

- A listed item does not leave its rule unmet, so the gate's status and the verdict never differ.
- A stated line never counts. A rule is met when its program checks passed, and a rule with nothing but stated lines is not met.
- The score is the rules met, out of the rules that applied and were checked.
- The verdict is done when every applying rule is met (R6). Older gaps are listed beside it.
- A language dod cannot judge is named with its share of the tracked code lines. So is one that dod judges in part, with what it leaves out. Neither counts among the languages that the verdict calls done.
- An older gap, for a tool that keeps no list, is a finding that the run on main has too.
