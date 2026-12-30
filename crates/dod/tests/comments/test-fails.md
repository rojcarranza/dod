<!-- dod -->
### ❌ 1 to fix: a test fails

It fails on Linux and Mac. The checks that come after it wait until it passes.

**To fix**
1. `crates/dod/tests/prop_options.rs:40`: the test `run_8_no_words_after_dod_check_pass_a_refused_change` failed. Mend the code or the test.

**Next step:** fix it and push. The checks then start again by themselves. For a coding agent: run `dod check`, then `dod show handover`.

- ❌ **Tests:** 1 failed, 7 passed, none skipped
- ⏳ **Coverage:** starts once the tests pass
- ✅ **Code:** format, lint, types and file sizes are fine
- ✅ **Safety:** no new secret, no new silenced check
- ⏳ **Request:** starts once the tests pass
- ✅ **Project:** agent instructions in order, no new version
- ✅ **Merge:** holds all of main, and ran on Linux and Mac

11 of 14 rules met. Not judged: Lean (11% of the code) and TLA+ (1%).
[Full report](https://github.com/rojcarranza/dod/actions/runs/52102594973) · change 3ab5b66 beside main e3397af · checked in 1 minute
