# What a pass leaves out

A pass from dod says that the rules it checked were met.
It does not say the project is safe to ship.
Every report links here (RPT-9).

dod is still being built, so some rules are not checked yet.
Each report lists them under "not checked", and leaves them out of the verdict and the score.

## What dod trusts

| Trusted | What for |
|---|---|
| Git | Which files are tracked, what they and each commit hold, the checked-out commit, and which commits it holds |
| rustfmt, clippy, cargo and rustc on the search path | The format, lint and types of Rust files, when their release is the pinned one |
| A project's own programs and tests | That they do no harm when dod runs the tests, or when `dod release` runs each program with `--version` |
| cargo-nextest on the search path | Which tests ran, how each ended and how long they took, when its release is the pinned one |
| cargo-llvm-cov on the search path, and the llvm-tools of the Rust toolchain | Which lines the tests ran, when the release of cargo-llvm-cov is the pinned one |
| proptest and bolero, at the versions in the project's `Cargo.lock` | The number of inputs each property and fuzz test tried, which dod counts in what they print |
| cargo-semver-checks on the search path | Whether a library keeps main's contract, when its release is the pinned one |
| bashcov on the search path with its Ruby and SimpleCov, and Bash | Which lines of Shell the tests ran, when the release of bashcov is the pinned one. SimpleCov, which counts for bashcov, is not pinned, and neither is Ruby or Bash |
| bats on the search path, and the libraries that `BATS_LIB_PATH` names | Which tests ran and how each ended, when the release of bats is the pinned one |
| TLC in the `tla2tools.jar` on the search path, and the Java that runs it | Which verdict each config of a model gives, when the file has the pinned checksum and Java is the pinned release |
| shfmt and shellcheck on the search path | The format and lint of Shell files, and the lines of a Shell function, when their release is the pinned one |
| Python, ruff, Black and mypy, in the project's `.venv` or on the search path | The format, lint and types of Python files, and the lines of a Python function, when their release is the pinned one |
| pytest and its plugins, coverage.py and Hypothesis, in the Python that runs the tests | Which tests ran, how each ended, on how many inputs, and which lines of Python they ran, when their releases are the pinned ones. What these packages need in turn is not compared with a lock |
| The packages that a Python project installed, and the plugins of mypy that it names | The types that mypy takes from them. dod does not compare them with a lock |
| google-java-format, PMD and Checkstyle on the search path | The format and lint of Java files and the lines of a Java method, when their release is the pinned one |
| Maven or Gradle on the search path, the plugins and packages that the project names, and what the account of whoever runs dod keeps for them in its home folder | That the project's Spotless lays out every file it reads, and that the compiler of the pinned Java gets all that the build gives it, when the release of Maven or Gradle is the pinned one |
| betterleaks on the search path | Which text is a secret, when its release is the pinned one |
| GitHub, and `curl` on the search path | Which branch is main, which commit is its newest, what the merge rule asks, which release of dod is the newest, and what an issue says |
| The jobs of GitHub Actions, and the actions that the workflow names by their commits | That each result file reaches `dod join` as `dod check` wrote it, on the system it names |
| Whoever can push to dod, for a change to dod itself | That the Mac's result file, which comes from a computer of the owner as the branch `mac-result/<commit>`, is what `dod check` wrote there. Anyone who can push can write one by hand. A fault that only GitHub's Mac shows appears after the merge, where it runs every test on main, and [a release waits for that](releasing.md) |
| A workflow of the project on main, for a layer that runs after the merge | That the reports it kept are those of the layer's own tests, run with the pinned tools on the commit GitHub names |
| The registries a project's packages come from | That a package is what the project means it to be |
| The computer dod runs on | That the tools are what they say they are, and that nothing outside the project changes them, such as cargo's configuration in the home folder |

dod asks GitHub about the project that the remote `origin` names. In a fork, that is the fork and its own main.
A project on another host never gets a pass. There dod trusts your Git and that host for which commit is main's newest.
Cargo fetches the packages that a project names and the computer does not hold.
Judging a change runs its build scripts, macros and tests, with all that the person who runs dod may do.
dod does not hand them `GH_TOKEN` or `GITHUB_TOKEN`, but such code can still look for a token on the computer. So give dod one that can only read.
Without a tracked `Cargo.lock`, cargo picks their versions anew, so two runs of one commit may differ.
The same holds for Coverage of Shell: installing the pinned bashcov takes the newest SimpleCov 1.x of that day, and a new one could count other lines and so change the verdict on the same commit.

The rule file, format, lint and types read the files as they are in the working copy.
Format, lint and types pass over line endings that only this computer gave them. The rule file does not: with Windows line endings each line of `AGENTS.md` has one byte more, so dod can list a file near the cap as over it.
Files and secrets read what Git holds, and the working copy for an edit that is not committed.
A report that says "with uncommitted changes" judged something other than the commit it names.

## Rules dod does not check

| Rule | Built in piece |
|---|---|
| Documents, dependencies, workflow files, agent guard | After the first version |

The pieces are those of the [build plan](BUILD-PLAN.md).

## Rules for agents

No program checks these, and they are no part of the verdict:

- a failing test comes before the code;
- evidence comes before a claim;
- the cause comes before a fix;
- a lesson becomes a lint step or a test before a written rule;
- secrets live in a named store, never in the project;
- a project that needs crash reports has them.

## A private project

dod judges a private project like a public one, with a token. The stored proof, the push guard and the list of unproven commits below are not built yet: pieces 35 and 36 of the [build plan](BUILD-PLAN.md) build them.

GitHub refuses no merge there on a free plan, so a stored proof and a push guard hold it ([decision 0010](decisions/0010-private-proof.md)).
Five ways lead round them:

| Way round | Does dod show it afterwards? |
|---|---|
| A merge on the website | Yes, when the tree on main differs from every stored proof's |
| A push from another computer | Yes, on a computer that holds no proof of that tree |
| A push with the hook turned off, such as `git push --no-verify` | Yes, when no proof holds that tree |
| Two changes that each passed and only fail together | Yes: the merged tree has no proof |
| A proof written by hand | No |

dod shows the first four by naming each commit on main whose tree no stored proof on this computer holds.
It shows them after the change is on main, and refuses nothing then.

## Code dod does not judge

- A language dod cannot judge is named in the report with its share of the code. The verdict can still read done, for the languages checked.
- Files and secrets are checked whatever the language.
- A language dod does not know by its extension or its `#!` line is not counted at all, and its files may have any length. Of a file of Shell code with neither, which other scripts read, dod counts the lines and judges nothing else that it asks of Shell.
- A submodule's files are not read.

## What a covered line does not prove

A covered line means that a test ran it, and not that a test would fail if the line were wrong.
A test's own lines count as covered once it runs, so many lines of test make up for a few that no test runs, up to the 5% that may stay untested.

## Wrong passes dod does not refuse yet

[The record of wrong passes](wrong-passes.md) says how those found since the first attack on dod were found.

| Rule | What passes |
|---|---|
| Rule file | A project with no rule file, or with a missing or changed block. Both are only listed |
| Rule file | A setup or single-file command that does not work, since dod only looks for its line |
| Rule file | A path that is gone, where it stands in plain text or in fenced code with no line number. It is not listed |
| Format | Code in a file that `include!` reads and whose name does not end in `.rs` |
| Files, format, lint, honest tests, coverage, fixes bring tests | What stands in a file of Shell code where neither its name nor its first line says that it is Shell, and dod does not see what runs it: only a run tells its name, as in `. "$1"`, the command that runs it stands in a text for `eval` or `bash -c` or gets it over a pipe, as in `cat lib.txt \| bash`, or no Shell file runs it but a workflow, a `Makefile` or the table of the test layers does. None is listed. dod judges one that a script reads by `.`, `source` or `load` of bats, or starts, as in `bash started.txt`, also over a link ([samples](../crates/dod/tests/int_unread_faults.rs): `files_refuse_a_long_file_whatever_way_a_script_reads_it`, `files_refuse_a_long_file_whatever_way_a_script_starts_it`) |
| Format, lint | A Rust or Shell file whose ending is in capitals, such as `main.RS`, since the tools take only small letters. No line of the report names it |
| Format | A `rustfmt.toml` on main that loosens the style, such as a very wide line. It is listed |
| Format, lint | A Shell script whose `#!` line starts another program before the shell, such as `nice bash`. dod names it as not judged |
| Format, lint | What a silenced check hides, while its mark holds or where main has it too. It is listed |
| Lint | A lint that main's own settings turned off before. It is listed |
| Format, lint, types | What a `noqa`, a `type: ignore`, a `mypy:` comment, a `fmt: off`, a `fmt: skip` or a comment of isort's in a Python file hides, while its mark holds or where main has it too. It is listed |
| Lint, types | Python in a file that ends in `.pyw` or `.ipynb`. dod does not count it as Python |
| Types | The body of a Python function with no types, which mypy checks only under `check_untyped_defs` |
| Types | A `.pyi` file beside its code that writes another type than the code has. mypy shows each file that imports it the stub alone |
| Types | Python code that mypy passes over as unreachable for another reason than `TYPE_CHECKING`, such as a branch for another `sys.platform` or `sys.version_info` |
| Types | An error in a Python file that the change moved away from where main's settings of mypy were stricter for it by name |
| Format, lint | What a `NOPMD` comment, a `@SuppressWarnings` or a comment that turns Spotless off and on hides in a Java file. It is not listed until piece 63 of the [build plan](BUILD-PLAN.md) reads those marks |
| Format | A Java file that the project's setup of Spotless does not reach. It is listed |
| Format | The layout of a Java project that sets Spotless or another formatter plugin up in a parent pom or a plugin outside the project alone. dod does not see it and judges by google-java-format, unless a Gradle script names Spotless. Each such parent is listed |
| Format | A looser layout of Java where main's build takes a value for Spotless from Java code of the build, as in `buildSrc`, and the change edits that code: it stands in both runs as the change has it. It is not listed |
| Format | A looser layout of Java where the change edits a file that Spotless reads and whose name the build computes in a form that dod does not read: whole, with a value at its start and at its end, with a pattern as in `String.format("%s-header.txt", team)`, or cut behind a dot as in `"header." + team`. It is not listed |
| Format | A looser layout of Java where a tracked link to a folder, such as `config`, leads to another folder in the change, and main holds the same files there. dod compares the files and not the link. It is not listed |
| Lint | A Java fault that a rule of PMD finds only with the types of other packages, since PMD gets no class path |
| Lint | A rule of PMD that main's own rule set leaves out. The rule set is listed |
| Lint | A long lambda, `static` block or other Java code outside a method, since Checkstyle measures methods and constructors alone |
| Types | A Java file that no build at the root compiles, as where a `pom.xml` gives the step that compiles it the phase `none`. It is listed |
| Types | Java that a build compiles only under a profile or a property that is off. Its files are listed where nothing else compiles them |
| Lint | A long run of Python code outside any function, and a Python function kept short by a long docstring, which is not counted |
| Lint | A long run of Shell code outside any function, since only functions are measured |
| Lint | A Shell function kept short by joining its commands with `&&` or `|` on one line, which shfmt leaves as it is |
| Lint | A Rust function of over 100 lines with `/*` in a text of it, such as `"src/*"`, where the function stands in the body of a `macro_rules!`, or in a file that `include!` takes in and whose name does not end in `.rs`. clippy counts no line after that text, and dod's own count reads neither place |
| Lint | A long run of Rust code outside any function that is no closure, such as the block of a `const`, and a closure there that a macro is given in words of its own, as `lazy_static!` is |
| Lint, exceptions | A `# shellcheck shell=bash` in a script that `sh` runs and whose `#!` line does not say so: one with no such line, or one that starts a program which is no shell, such as `nix-shell`. It keeps every finding about `sh` from being reported, and is not listed |
| Lint, exceptions | What a `# shellcheck extended-analysis=false` in a script hides, such as a `$?` that is the one of an `echo`, while its mark holds or where main has it too. It is listed ([sample](../crates/dod/tests/int_shell_language.rs): `r15_less_analysis_by_shellcheck_needs_a_mark`) |
| Lint, exceptions | What a `# shellcheck source=` that keeps shellcheck from a script of the project hides, such as `source=/dev/null`, while its mark holds or where main has it too. It is listed ([sample](../crates/dod/tests/int_shell_language.rs): `r15_a_script_of_the_project_that_shellcheck_is_kept_from_needs_a_mark`) |
| Lint, exceptions | What `# shellcheck source=/dev/null` hides above a command such as `. "$file"`, where only a run tells which script it reads. shellcheck asks for the directive there. It is not listed |
| Lint, exceptions | What a `# shellcheck source=` or `source-path=` hides that leads to another script of the project whose path ends alike, such as `old/lib/set.sh` above `. ./lib/set.sh`. dod cannot tell in which folder a script runs. It is not listed |
| Lint, exceptions | An `allow` that is put on an item by a procedural macro or by a macro of another crate. It is not listed. dod follows only the `macro_rules!` of the project ([sample](../crates/dod/tests/int_hidden_marks.rs): `r15_what_a_macro_of_the_project_puts_into_an_attribute_counts`) |
| Lint | A longer version of a function that was over 100 lines on main. It is listed |
| Lint, types | Code behind a feature that is off, or behind a `cfg` for another system or for a release build |
| Lint, types | A Rust file that no build reads. It is listed |
| Lint, types | A build script or a macro that changes the files or the tools while they run |
| Proven merge | A required check on GitHub that does not run dod. The report names the checks a merge needs, and the gate's is `gate` in [the workflow to copy](../standard/gate.yml) |
| Proven merge | A change that replaces the gate's workflow by one that passes, since GitHub runs the change's own file. Where dod still runs, it lists the edited workflow |
| Proven merge | A test or build script of the change that writes over the result file of its own job, or puts another program in dod's place for the steps after it |
| Proven merge | A result of another build of dod that calls itself the same version, such as one built from a later commit. The workflow installs a release of dod in every job |
| Proven merge | A merge rule that some people may bypass, since GitHub shows that only to who may change it |
| Proven merge | A main that moves on after dod asked. Only GitHub's own merge rule can hold that back |
| Types | An error that shows only when the compiler writes the program's code or links it |
| Types | An example in the documentation that compiles and then fails, since dod runs none ([sample](../crates/dod/tests/int_unread_faults.rs): `types_run_no_documentation_example`) |
| Types | An example in the documentation that cargo does not build: one marked `ignore`, or one in a program or in a library that is no Rust library, such as a `cdylib` |
| Coverage | Code in the body of a `macro_rules!`, or that a procedural macro writes, where the coverage file holds no line of it. The changed lines of a `macro_rules!` are listed |
| Coverage | A line of a statement that a macro or a `cfg` drops, where another line of the statement ran |
| Coverage | Code in a file that `include!` takes in, where dod does not see the `include!`: a procedural macro or a macro of another crate writes it, or a macro of the project is handed the word `include`. dod does follow a name that `concat!` puts together, one that a macro's caller or a build gives, and another name that an import gives `include!` ([sample](../crates/dod/tests/int_hidden_lines.rs): `r3_rust_that_no_test_ran_counts_whatever_takes_it_in_or_marks_it`) |
| Coverage | A function that no build holds, under `#[test]` or an attribute of another crate with `test` in its name, that is named like a test that passed. Its lines are listed. An attribute of a tool, such as `#[rust_analyzer::test]`, makes no test ([sample](../crates/dod/tests/int_hidden_lines.rs): `r3_rust_that_no_test_ran_counts_whatever_takes_it_in_or_marks_it`) |
| Coverage | Lines that no test runs, where main already has a `Systems:` line with two systems and the project's gate is `dod check` alone. `dod join` refuses them. A change that adds such a line is judged by `dod check` itself ([sample](../crates/dod/tests/int_hidden_lines.rs): `r3_a_change_that_names_a_second_system_has_its_lines_judged_all_the_same`) |
| Coverage | Code in a file that main has already under a name that is not Rust's, Shell's or Python's, such as `old.txt`, and that the change first takes in by a `path`, an `include!` or a link, or has a script run. No line of that file changes, so none is judged |
| Coverage | Code outside every function, such as the value of a constant that the compiler works out |
| Coverage | A build script, a macro or a test that changes the report while it runs |
| Coverage | Code of the product in a folder of tests that only an end-to-end, fuzz, smoke or contract test reaches: a script of Shell or a file of Python there, or Rust that the product takes in by a link or by a path put together from parts |
| Coverage | A test of Shell that writes into what Bash notes, or over the script it runs |
| Coverage | Shell code inside a string or a here-document, such as what `eval`, `bash -c` or `awk` gets. Only the command that holds it counts, as one line |
| Coverage | A line of Python that shares its statement with one that ran, such as the branch of a conditional expression that was not taken, or a second statement behind a `;` |
| Coverage | Lines of Python under `if TYPE_CHECKING:`, where another binding makes the name true at run time: `from flags import *`, a `case` or an `except ... as` that binds it, or another file that sets `typing.TYPE_CHECKING` |
| Coverage | A test of Python that writes into what coverage.py notes |
| Coverage | A second command on a line of Shell, such as after `&&`, where the first one ran |
| Coverage | Shell in a `$(...)` that Bash passed over, where the command around it ran and both share a line. That is one in `${name:+...}` or `${name:-...}`, in a later part of `[[ ... ]]` or in a pattern of `case`, or a command after the first in a `$(...)` of more than one. It holds on the line where that part starts and on the last line of the command around it. On any other line it counts as untested ([samples](../crates/dod/tests/int_hidden_lines.rs): `r3_a_command_that_bash_may_pass_over_counts_as_untested`, `r3_the_last_command_of_a_longer_substitution_counts_as_untested`) |
| Coverage | A line of Shell whose number Bash gives to another one that ran: one in the text of a trap over several lines, one after a function that is written and called inside a `$(...)` and, in Bash 5.1 and 5.2, one after `( ... ) \| ( ... ) &` |
| Files | A new build of a built file that main has. It is listed |
| Files | A Rust file over 1,000 lines whose name ends in something else, where dod does not see what takes it in: a procedural macro, a macro of another crate or a build script does so, or a macro of the project is handed the word `include`. dod counts one that a `path` or `include!` names, or that a link named like code leads to ([samples](../crates/dod/tests/int_unread_faults.rs): `files_refuse_a_long_file_whatever_way_rust_takes_it_in`, `files_refuse_a_long_code_file_behind_a_link`) |
| Files | A long list of plain values or of comments, where `include!` gets its name from a macro's caller or from the build. It could be data that no code takes in, so it is not listed |
| Files, format, lint, honest tests, coverage, fixes bring tests | Plain commands or values that a script runs, where dod knows a part of the file's name alone, as in `. "./parts/$1.conf"`, where another file stands at the path that dod follows, or where a command that dod does not know starts the shell, as in `timeout 5 bash lib.txt`. It could be data that no script runs, so it is not listed |
| Files | A built file that one commit of the change adds and a later one takes out |
| Files | A long or built file that is staged, where the working copy has another content |
| Files | A program inside an archive such as a `.zip`, or written out as text |
| Files | A pointer file of Git LFS, whose content is kept elsewhere |
| Secrets | A secret that betterleaks does not take for one, such as one split over two strings, or the half of an AWS key that proves it, where no word such as `secret` stands beside it |
| Secrets | A new user name, client id, host or address, which betterleaks reports only as a part beside a secret |
| Secrets | A secret in a file that betterleaks skips: images, fonts, most lock files, `node_modules`, `gitleaks.toml` and a few more names |
| Secrets | A secret in a commit message, a tag, or the name of a file or branch |
| Secrets | A secret that only older commits of main hold |
| Secrets | A secret of a rule that main's own `.betterleaks.toml` turned off before. It is listed |
| Secrets | A secret in an archive that betterleaks cannot read, or in a text that starts with the bytes of one. It is listed. A text that only has an archive's name is read ([sample](../crates/dod/tests/int_unread_faults.rs): `secrets_refuse_a_token_in_a_text_file_named_like_an_archive`) |
| Tests run | A test that no layer's command chooses, such as a new property or fuzz script with no `#!` line. It is not listed. One that main ran and the change does not is listed ([sample](../crates/dod/tests/int_shell_language.rs): `exceptions_list_a_property_or_fuzz_script_that_no_longer_runs`) |
| Tests run | A test that fails only in a debug build, where the layer's command builds with `--release` or another profile of cargo. The profile is listed ([sample](../crates/dod/tests/int_runner_settings.rs): `tests_that_are_built_for_release_are_listed_until_they_are_not`) |
| Tests run | A test that fails only in a debug build, where a profile of cargo that the tests are built with turns the checks of that build off, such as `overflow-checks = false` under `[profile.test]`. The same goes for a flag of rustc in cargo's configuration. Each setting is listed ([sample](../crates/dod/tests/int_runner_settings.rs): `build_settings_that_hide_a_failing_test_are_listed_until_they_do_not`) |
| Tests run, exceptions | A test inside a macro of the project that drops what it is given. It is listed as deleted ([sample](../crates/dod/tests/int_hidden_marks.rs): `exceptions_list_a_test_that_a_macro_leaves_out`) |
| Tests run, exceptions | A test that a macro drops where dod cannot tell: a procedural macro, a macro of another crate, or one that is handed the condition of its `cfg`, such as `any()`. It is not listed |
| Tests run | A test that the change drops from one Cargo workspace, where a package of the same name in another workspace has a test of the same name. dod tells tests apart by those two names |
| Tests run | A test in the wrong layer, or one command named for two layers. dod reads what ran, not of which kind it is |
| Tests run | A test of pytest that the project's own code, such as a hook in `conftest.py` or a plugin it names, makes pass, skip or report another result. dod puts back only what such a hook takes out of the tests that pytest collected, so one that keeps pytest from reading a file at all, such as a wrapper of `pytest_ignore_collect`, hides its tests |
| Tests run | A test whose name an `if` in its file defines only on some systems, or a doctest with `+SKIP`. Coverage counts the lines of the first as untested when the change edits them |
| Tests run | A test of Python that is taken away after it is written, where dod does not hold it against what pytest collected: one written under `if`, `try` or `for`, or given to a module or class by another statement than `def`, one in a class that neither has a name starting with `Test` nor builds on a class named `...TestCase`, a decorated one, or one of a decorated class, whose name the code gives to another function, and any test where the layer's command names one with `::` |
| Tests run, exceptions | A test of Python in a class that inherits a false `__test__`, or where `setattr` or another way than an assignment to the name gives one to a test, a class or a file. It is not listed |
| Tests run | A test that runs the project from outside dod's copy in a way dod does not see: a file that the test itself copied to the temporary folder, a Python started with `-I`, `-E` or `-S`, a module that is not Python, a package installed under another name than its folder has, one in a folder without an `__init__.py` below a source folder other than the root or `src`, one below a `src` with an `__init__.py` that is installed without the `src` in its name, or a test of bats or cargo-nextest that starts the project's Python |
| Tests run | A property or fuzz test that prints the line of proptest or bolero for a passed input, and tries none |
| Tests run | A property or fuzz test that needs more than the 256 inputs dod has it try. No input of a fuzz test is chosen by which code the ones before it reached |
| Tests run | A property tried on one input, in a test that tries another one on 256. dod counts the inputs of a whole test, and refuses one that has fewer than 256 together ([sample](../crates/dod/tests/int_runner_settings.rs): `r13_a_property_test_that_gives_itself_fewer_than_256_inputs_is_refused`) |
| Tests run | A test, or a script that `dod prop` runs, that never reads its input. dod counts the runs, and not what is done with the input |
| Tests run | A bolero test in another layer than fuzz. It runs there on the inputs that the project keeps for it, and on no other |
| Tests run | A smoke test that starts something else than what ships, or a contract test that checks too little. dod reads that it ran and passed |
| Tests run | A library that has another name than on main, or that the change takes out. It is listed |
| Tests run | A library whose copy on main cargo-semver-checks cannot read. It is listed |
| Tests run | A break that cargo-semver-checks has no check for, such as a function that does another thing under the same name and types |
| Tests run | A break that shows only with the versions in the project's `Cargo.lock`. cargo-semver-checks builds both copies with the newest versions their manifests allow |
| Tests run | A build script, a macro or a test that changes the tools or the report while it runs |
| Tests run | Tests that main's command found, where main named a command that dod does not start. The command is listed |
| Tests run | A fault that only a layer after the merge would find in this change. The next change is judged on main's run |
| Tests run | A run of main that is older than main's newest commit, whose own run has not finished, however long that takes. The report names the commit that ran |
| Tests run | A workflow on main that writes a report of tests it did not run, or of another layer's |
| Tests run | A test that passed on main only when its runner tried it again, where someone then starts a new run by hand on that commit and it passes at once. dod reads the reports of the newest run alone |
| Tests run | A model that differs from the code, or that promises too little, such as an invariant that is always true |
| Tests run | A config whose declared verdict the change turned from holds to breaks, or that checks fewer promises than on main. It is listed |
| Tests run | A config that the change weakens in another way, such as a constraint, a smaller constant, or a promise of the same name that says less. It is not listed |
| Tests run | A change of the pinned address and checksum of TLC, since dod runs the file that the change's own pin names. It is not listed |
| Tests run | A test that the change breaks, or a config that TLC cannot read or that gives another verdict, while the layer waits for the merge. Only the run on main finds it |
| Tests run | A test that is skipped while others of its layer run. Honest tests judges the skip |
| Honest tests | A skip whose condition always holds in a way dod does not see, such as a variable that is always set or a system that nobody builds for |
| Honest tests | A skip that a procedural macro puts on the test. dod reads `r#ignore`, and what a `macro_rules!` of the project does with the word ([samples](../crates/dod/tests/int_hidden_marks.rs): `r15_a_raw_word_skips_and_silences_like_a_plain_one`, `r15_what_a_macro_of_the_project_puts_into_an_attribute_counts`) |
| Honest tests | A test that fails, under `#[should_panic]`. dod takes that for what the test checks. A test of main that the change marks so is listed ([sample](../crates/dod/tests/int_hidden_marks.rs): `honest_tests_list_a_test_of_main_that_now_has_to_panic`), and a new one is not |
| Honest tests | A skip or a retry of bats in words that only a run puts together, such as `$how` or `eval`. dod reads the words that stand there ([samples](../crates/dod/tests/int_hidden_marks.rs): `honest_tests_refuse_a_skip_beside_an_unrelated_function_of_that_name`, `honest_tests_refuse_a_retry_in_any_words`) |
| Honest tests | A test that a `cfg` for another system or a feature leaves out. Its lines count as untested when the change edits them |
| Honest tests | A test that returns early when it runs, or a bats test skipped by a value for `BATS_TEST_SKIPPED` |
| Honest tests | A skip or a retry that a macro of another crate knows by a name of its own, such as `ignore` inside `#[test_case]` |
| Honest tests | A test that checks nothing, or that waits a fixed time inside a loop. Only the first is listed |
| Honest tests | A test that checks something else than its name says |
| Honest tests | A unit test of bats that starts one of the common programs, or any unit test that finds its program by a full path and hides the call from the reader of its source |
| Fixes bring tests | A changed test that has nothing to do with the changed code |
| Exceptions | A mark whose issue is closed, or that never was. dod reads only its number |
| Exceptions | An end date that each change moves on. Each move is listed |
| Exceptions | A lint that a tool's own settings turn off. It is listed by that tool's rule |
| Exceptions | A deleted test, where the change adds another of the same name in another file. It reads as moved |
| Honest tests | A skip or a retry of pytest that a `conftest.py` puts on tests with `add_marker`, or that stands behind a name only a run knows, such as `getattr(pytest, how)` |
| Exceptions | The names of the deleted tests, where the change deletes every Rust, Shell and Python file. Only whole files of tests are listed then |
| What was asked for | A change that names an easier issue than the one it was made for, or an issue that asks for less than the change does |
| What was asked for | An acceptance line whose test shows something else. dod reads the name, and not what the test checks |
| What was asked for | What an issue asks outside its task list |
| What was asked for | An issue that is edited after the commit, to ask for less. The report holds the checksum of the text it read |
| Release | A changelog entry, notes or a way to roll back of empty words, since dod only sees that text stands there |
| Release | A version that only the changelog's title names, where no heading below it starts with a version, such as in a changelog by month. The older entries then count as its own ([sample](../crates/dod/tests/int_unread_faults.rs): `release_refuses_a_version_that_only_the_title_of_the_changelog_names`) |
| Release | A project's first version, where main has none. `dod release` judges its tag |
| Release | A version kept in another place than `Cargo.toml`, `pyproject.toml` or `VERSION`, such as a `setup.py` or `__version__` |
| Release | A version raised in a folder below, while a file at the root gives the project's. `dod release` lists that program |
| Release | A version released before, in a copy that did not fetch the tags. It is listed when the copy has no tag at all |
| Release | A Shell or Python program, or one behind a feature that is off, that prints another version. `dod release` lists both |

While the secrets check reads as not run, dod knows no secret of the project, so what another tool printed may quote one.
`dod release` looks for no secret, so what it prints may quote one too.
What a tool printed without naming the file it quotes is left as it is, but for each run of 12 characters from a secret that betterleaks found, or from another long word in the same file that may be half of a key.
A run that also stands in the name of a tracked file, in main's newest commit on GitHub or in the address of its merge rule is printed.
A half of a key that a settings file writes in another form, such as `\u0041` for a letter, is printed as the tool reads it.
