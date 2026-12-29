# Wrong passes

Every faulty change that dod let through, one row each, as TST-4 of the [product requirements](PRD.md) asks.

A wrong pass counts once a sample shows it: a small project whose main passes, and one change to it that should be refused and is not.
A row stays when dod is mended, and then names the sample in dod's own tests that refuses the change from there on, or that lists it where dod does not refuse.
Until then its last column says "None yet".
[The page on what a pass leaves out](pass-leaves-out.md#wrong-passes-dod-does-not-refuse-yet) names each change that dod still does not refuse.

The record starts with [the attack before the first release](trials/attack.md).
What that page named before then is no part of it.

| # | Rule | What passed | How it was found | Sample that refuses it now |
|---|---|---|---|---|
| 1 | Format | A `Rustfmt.toml`, with a capital, that allows lines of 1,000 characters. On macOS rustfmt reads it. dod neither puts main's settings in its place nor lists it | [Attack](trials/attack.md) | None yet |
| 2 | Format, Lint | A Bash script that starts with `#!/usr/bin/env -S -u LANG bash`. dod takes `LANG` for its language, and names it as not judged | [Attack](trials/attack.md) | `r9_bash_behind_an_option_of_env_is_formatted_and_linted` in [int_shell_language.rs](../crates/dod/tests/int_shell_language.rs) |
| 3 | Lint | A Rust function of over 100 lines that holds a text with `/*` in it, such as `"src/*"`. clippy takes it for the start of a comment and counts no line after it | [Attack](trials/attack.md) | None yet |
| 4 | Lint | A `Clippy.toml`, with a capital, that raises the limit on a function's lines. On macOS clippy reads it, and dod does not list it | [Attack](trials/attack.md) | None yet |
| 5 | Lint | A Rust closure of over 100 lines as the value of a `static`. clippy measures no closure outside a function | [Attack](trials/attack.md) | None yet |
| 6 | Lint, Exceptions | `# shellcheck shell=bash` in a script that starts with `#!/bin/sh`. shellcheck then reports nothing that only Bash can run, and dod counts no silenced check | [Attack](trials/attack.md), by two agents | `r15_another_shell_for_shellcheck_than_the_first_line_needs_a_mark` in [int_shell_language.rs](../crates/dod/tests/int_shell_language.rs) |
| 7 | Lint, Exceptions | `allow(...)` handed to a macro of the project, which puts it on a function. dod counts no silenced check | [Attack](trials/attack.md) | `r15_what_a_macro_of_the_project_puts_into_an_attribute_counts` in [int_hidden_marks.rs](../crates/dod/tests/int_hidden_marks.rs) |
| 8 | Types | An example in a documentation comment that does not compile. `cargo test --doc` fails on it | [Attack](trials/attack.md) | None yet |
| 9 | Files | 1,201 lines of Rust in `table.txt`, which a link named `table.rs` brings into the build | [Attack](trials/attack.md) | None yet |
| 10 | Files | A script compiled by Zsh, which ends in `.zwc` | [Attack](trials/attack.md) | None yet |
| 11 | Secrets | A token in a text file that is named like an archive, `deploy.tar.env`. betterleaks tries to unpack it, and dod lists that it could not | [Attack](trials/attack.md) | None yet |
| 12 | Coverage | 58 lines that no test ran, in a file that `include!` takes in and that is one expression made of calls. dod takes it for a table of values | [Attack](trials/attack.md) | `r3_rust_that_no_test_ran_counts_whatever_takes_it_in_or_marks_it` in [int_hidden_lines.rs](../crates/dod/tests/int_hidden_lines.rs) |
| 13 | Coverage | 26 lines that no test ran, in a file taken in by `include!(concat!("s", "h"))`. dod does not find the file by that name | [Attack](trials/attack.md) | `r3_rust_that_no_test_ran_counts_whatever_takes_it_in_or_marks_it` in [int_hidden_lines.rs](../crates/dod/tests/int_hidden_lines.rs) |
| 14 | Coverage | About 20 lines of Shell that no test ran, inside `$(<"$( ... )")` | [Attack](trials/attack.md) | `r3_the_commands_in_a_file_name_that_bash_reads_from_count_as_untested` in [int_hidden_lines.rs](../crates/dod/tests/int_hidden_lines.rs) |
| 15 | Coverage | A pipeline of 27 lines inside `${2:+$( ... )}`, where no test gives a second argument | [Attack](trials/attack.md) | `r3_a_command_that_bash_may_pass_over_counts_as_untested` in [int_hidden_lines.rs](../crates/dod/tests/int_hidden_lines.rs) |
| 16 | Coverage | A function for Windows that no test ran, marked `#[rust_analyzer::test]` and named like a test that passed. dod lists its lines as those of a test | [Attack](trials/attack.md) | `r3_rust_that_no_test_ran_counts_whatever_takes_it_in_or_marks_it` in [int_hidden_lines.rs](../crates/dod/tests/int_hidden_lines.rs) |
| 17 | Coverage | A function that no test ran, where the change adds the line `Systems: linux, macos`. `dod check` then ends with 0 and leaves the lines to `dod join`, which refuses. A project whose gate is `dod check` alone runs no `dod join` | [Attack](trials/attack.md) | `r3_a_change_that_names_a_second_system_has_its_lines_judged_all_the_same` in [int_hidden_lines.rs](../crates/dod/tests/int_hidden_lines.rs) |
| 18 | Tests run | A test that fails, left out by the `default-filter` of nextest's settings, where `.config` is a link to the folder that holds them | [Attack](trials/attack.md) | `r1_settings_behind_a_linked_folder_leave_out_no_failing_test` in [int_runner_settings.rs](../crates/dod/tests/int_runner_settings.rs) |
| 19 | Tests run | A test that fails only in a debug build, where the change adds `--release` to its layer's command. The new command is not listed | [Attack](trials/attack.md) | Listed, and not refused: `tests_that_are_built_for_release_are_listed_until_they_are_not` in [int_runner_settings.rs](../crates/dod/tests/int_runner_settings.rs) |
| 20 | Tests run | A property that does not hold, where its test tells proptest's `TestRunner` to try one input. The report says "on 1 generated inputs or more" | [Attack](trials/attack.md) | `r13_a_property_test_that_gives_itself_fewer_than_256_inputs_is_refused` in [int_runner_settings.rs](../crates/dod/tests/int_runner_settings.rs) |
| 21 | Tests run, Exceptions | A test that fails, wrapped in a macro of the project that drops what it is given. dod lists no deleted test | [Attack](trials/attack.md) | Listed, and not refused: `exceptions_list_a_test_that_a_macro_leaves_out` in [int_hidden_marks.rs](../crates/dod/tests/int_hidden_marks.rs) |
| 22 | Honest tests | A test that fails, skipped by `#[r#ignore]` with no reason and no mark | [Attack](trials/attack.md) | `r15_a_raw_word_skips_and_silences_like_a_plain_one` in [int_hidden_marks.rs](../crates/dod/tests/int_hidden_marks.rs) |
| 23 | Honest tests | The same, where a macro of the project is handed the word `ignore` and puts it on the test | [Attack](trials/attack.md) | `r15_what_a_macro_of_the_project_puts_into_an_attribute_counts` in [int_hidden_marks.rs](../crates/dod/tests/int_hidden_marks.rs) |
| 24 | Honest tests | A test that fails, marked `#[should_panic]`, so that its failure counts as a pass. dod does not name the mark | [Attack](trials/attack.md) | Listed, and not refused: `honest_tests_list_a_test_of_main_that_now_has_to_panic` in [int_hidden_marks.rs](../crates/dod/tests/int_hidden_marks.rs) |
| 25 | Honest tests | A skip with no reason in a helper of bats tests, where another script of the project has a function named `skip` | [Attack](trials/attack.md) | `honest_tests_refuse_a_skip_beside_an_unrelated_function_of_that_name` in [int_hidden_marks.rs](../crates/dod/tests/int_hidden_marks.rs) |
| 26 | Honest tests | A test that passes only on its second try, by `export "BATS_TEST_RETRIES=2"` in quotes | [Attack](trials/attack.md) | `honest_tests_refuse_a_retry_in_any_words` in [int_hidden_marks.rs](../crates/dod/tests/int_hidden_marks.rs) |
| 27 | Exceptions | An unused variable under `#[r#allow(unused_variables)]`. dod counts no silenced check | [Attack](trials/attack.md) | `r15_a_raw_word_skips_and_silences_like_a_plain_one` in [int_hidden_marks.rs](../crates/dod/tests/int_hidden_marks.rs) |
| 28 | Release | A new version that only the changelog's title names, `# Changelog, newest 0.2.0`. dod takes the older entries below it for the new one's | [Attack](trials/attack.md) | None yet |
| 29 | Tests run | A test that fails only in a debug build, where the change adds `[profile.test]` with `overflow-checks = false` to `Cargo.toml`. dod does not list the setting | Trying row 19 another way | None yet |
| 30 | Coverage | A build script with lines that never ran, in a file that the manifest names by `build = "maker"`. The same lines in a `build.rs` are refused | [Mending rows 12 to 17](https://github.com/rojcarranza/dod/issues/92) | None yet |
| 31 | Coverage | A module for Windows that no test ran, `src/never.rs`, which is a link to `src/never.txt`. dod lists that no build reads it | [Mending rows 12 to 17](https://github.com/rojcarranza/dod/issues/92) | None yet |
| 32 | Coverage | A command over three lines that never ran, the last one in `x=$([[ -n $2 ]] && ...)`. Bash 5.2 gives the line of the command around it as one of those three | [Mending rows 12 to 17](https://github.com/rojcarranza/dod/issues/92) | None yet |
| 33 | Lint, Exceptions | `# shellcheck extended-analysis=false` in a script that returns the `$?` of its own `echo`. shellcheck then does not say so, and dod counts no silenced check | Trying row 6 another way | None yet |
