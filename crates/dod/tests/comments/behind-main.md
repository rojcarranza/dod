<!-- dod -->
### ❌ 1 to fix: the branch lacks the newest main

Main moved on after this branch began. The Mac check also never started, since GitHub had no free Mac for 22 minutes.

**To fix**
1. Bring the branch up to date with main (`dc4b8ef`). Two changes that pass alone can fail together.

**Next step:** do that and push. Every check then starts again, the Mac check too.

- ✅ **Tests:** 443 passed on Linux, none skipped
- ⏳ **Coverage:** waits for the Mac
- ✅ **Code:** format, lint, types and file sizes are fine
- ✅ **Safety:** no new secret, no new silenced check
- ✅ **Request:** all 7 points of #98 have a test that passed
- ✅ **Project:** agent instructions in order, no new version
- ❌ **Merge:** lacks the newest main, and waits for the Mac

12 of 14 rules met. Not judged: Lean (10% of the code) and TLA+ (1%).
[Full report](https://github.com/rojcarranza/dod/actions/runs/52593267111) · change 0a6fa69 beside main 80eb480 · checked in 8 minutes
