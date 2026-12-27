# Trial: the six test layers on roj

Status: draft

A trial by hand for [issue 11](https://github.com/rojcarranza/dod/issues/11), run on Dec 25, 2026. It is not product code.
It is not the pilot of section 7 of the [product requirements](../../PRD.md) either: dod has no program yet, so no verdict here counts towards that section's 30.

[roj](https://github.com/rojcarranza/roj) was read and run at commit 5152b56, in a throwaway clone on a Mac. Nothing in roj was changed.

## Does the standard help?

**Yes, on this one project.** The property and model layers, which its ordinary tests do not replace, each led to faults those tests had let through.

- **Model.** 6 of the 14 fixes on roj's main repair a bad order of steps that its models found. roj's other tests had not caught them.
- **Property.** roj had no property test. Eleven were written in the trial. One reproduces a fault that had only been found by reading. One fails on the code from before a recent fix, so it would have caught that fault. A third led to a new fault that deletes history the user did not name. Of 311 faults planted on purpose, 16 were noticed by a property and by no other test.
- **The map.** Placing each test in a layer showed that 16 of roj's 132 tests inside its crates need Git, so they are integration tests that nobody had named.

In four places its words are not enough yet, as [What it means for the design](#what-it-means-for-the-design) lists. A program that followed them would give a wrong pass there, or could not judge.

## What was asked

The issue asks for a pilot in four steps, as a testing proposal says that this repository does not hold. The steps were read from their names:

1. **Map.** Which of the six layers does roj have, and does each one run and pass?
2. **Fill.** What does a missing layer find when it is added?
3. **Model.** Does each model give the verdict it declares, and can it fail?
4. **Hold.** When a fault is planted, which layer refuses it, and does anything stop the merge?

## Map

| Layer | What roj has | Result |
|---|---|---|
| Static checks | rustfmt, clippy with warnings refused, shellcheck, cargo-deny and a script that checks each test file's stated intent | All pass, each in under 10 seconds |
| Unit | 132 tests inside the two crates, 16 of which need Git | All pass, in under 1 second together |
| Integration | No layer of its own. Those 16 tests are one in fact | All pass |
| End-to-end | 331 tests that start the real program in a scratch home | All pass |
| Property | None | Missing |
| Model | 7 TLA+ models with 22 setups, run each night | All 22 give their declared verdict |

The 16 were found by running the 132 with no Git on the search path: 16 failed.
The end-to-end tests are 71% of all 463.

Against the standard's own controls:

| Control | On roj |
|---|---|
| T1, one command in the gate | Met: `cargo nextest run --workspace` |
| T2, skips are counted | Met by the runner's count, which is 0. It misses 37 tests that are not compiled on Windows |
| T3, no retry | Met |
| T4, every test asserts, no fixed sleep, unit tests start no program | No fixed sleep was found. 16 tests inside the crates start Git. Whether every test asserts was not checked |
| T5, unit tests apart and under 60 seconds | Fast enough, but no command runs them apart |
| T9, six layers named with a command each | Not met: the rule file names one test command, a quick check and the model command |
| T10, an end-to-end test | Met |
| T12, a fix changes a test | Met by all 14 fixes on main |
| T13, a property test | Not met |
| T14, a model with a run that must fail | Met: 7 of the 22 must fail, and do |
| C1, the gate writes a coverage file | Not met |
| C3, whole-project coverage | 90.4% of lines with every test, and 34.7% with only the tests inside the crates |
| X5, the host protects main | Half met: no force push and no deletion, but no required check |

T8 was tried under [Hold](#hold). T15 and C2 were not tried. The [coverage trial](../coverage/README.md) has C2 on ten older changes.

One fault in roj's own tests came up. 7 tests of its registry fail when Git sits in a folder whose name holds a space, because the script they write does not quote the path.

## Fill

Only the property layer was missing. Eleven properties were written with proptest 1.12, each from a sentence that roj's comments or documents already promise.
Ten are in [roj_core_props.md](roj_core_props.md), and one runs the real program, in [roj_cli_props.md](roj_cli_props.md). Both compile only inside roj's crates.
Eight pass and three fail. The whole layer takes about 4 seconds.

| Property that fails | What it means |
|---|---|
| `a_description_holds_no_control_character` | It reproduces [roj issue 74](https://github.com/rojcarranza/roj/issues/74): a skill's description could send escape codes to the terminal. roj fixed that during the trial, in what it prints. The property asks one level deeper, so it would have to move to the printed text |
| `no_date_text_makes_the_parser_panic` | A year far out of range overflows. Only a debug build stops there. The released program refuses the date with an error |
| `a_time_of_day_past_the_clock_reads_as_none` | The date reader takes 24:60 as a time. The two commands that take a date refuse such text, so no user meets it there |

- **A new fault.** Following the date failures by hand led to `roj forget --before 2026-02-31 --yes`. That date does not exist. roj accepts it, reads it as March 3 and deletes the runs of March 1 and 2 with no warning. roj's main at bddb4d9, the newest on the day of the trial, still does. The property did not find this alone: it pointed at the date reader, and a person tried the command.
- **A fault it would have caught.** `no_argument_makes_roj_panic` passes today. On the commit before the fix of [roj issue 91](https://github.com/rojcarranza/roj/issues/91), it fails.
- **A property can be wrong too.** The first form of the date property refused every date that is not in the calendar, and failed on the year 10000, which roj never promised to refuse. It was replaced.

## Model

- All 22 setups gave their declared verdict: 15 hold, and 7 fail on purpose.
- Each of the 15 was then run with its fix switched off. All 15 failed, so none of them passes for lack of anything to find.
- The largest has 11,896,766 states. All 22 take about 80 seconds one after another.
- 6 of the 14 fixes on main came from these models: in setup, the ledger, sync, the registry, the hand-off and the tool command.
- roj's page on its models still calls the tool command's design intended, five days after it was built.

## Hold

**One known fault put back.** The lock around roj's registry was taken out of the code.

| Layer | What it said |
|---|---|
| Static checks | Pass |
| Tests inside the crates | 1 fails |
| End-to-end | 1 fails |
| Model | Pass, 7 of 7 |

The model stayed green because it describes the design, and nothing ties it to the code.

**Many small faults.** cargo-mutants 27.1.0 planted faults in chosen functions that the passing properties reach: dates, text differences, merging, notes and forgotten runs. It made 346, of which 35 did not compile and 311 were run.

| Caught by | Faults |
|---|---|
| Both the tests inside the crates and the properties | 211 |
| Only the tests inside the crates | 56 |
| Only the properties | 27 |
| Neither | 15 |
| Not judged, out of time | 2 |

The 27 that only the properties caught were then run against the end-to-end tests, after a run with no fault that passed.
Those caught 11. The other 16 are faults that no other test in roj notices, and 10 of them are in the date code.
One of these makes roj read every date in February 367 days early.

The 56 show the other side: a property layer does not replace the unit tests.

**What stops a merge.** roj's gate runs on Linux, Windows and macOS for each pull request, and the 16 merged pull requests that were read had no failed check. But main requires no check, so nothing on the host would refuse a red one. The models run at night, after the merge.

## What it means for the design

Each point is a place where the standard's words are not enough for a program. None of them changes a rule the owner chose.

1. **A property test that ran no case looks like a pass.** SET-6 refuses one. With `PROPTEST_CASES=0`, proptest ran nothing, the test passed, and the runner's report held no number of cases. dod has to get that number another way, or set the number of cases itself.
2. **A test that is not compiled is not a skip.** T2 counts skips from the run. 37 of roj's tests exist only on Unix. A Windows build leaves them out, so its runner has nothing to report as skipped. Comparing the test names of each system's run would show them.
3. **A green model says nothing about today's code.** T14 asks that each run gives its declared verdict, and that held with the registry's lock gone. The report should say that a model proves a design, on the page of RPT-9.
4. **The runner's report does not say which layer a test is in.** Nothing marked the 16 tests that need Git, and a property test looks like any other test. T9 needs a separate command for each layer, and running the unit command with no program on the search path would check T4.

Two smaller ones:

- Model runs side by side need a temporary folder each. Sharing one made a run stop with an error that was not a verdict.
- proptest writes a new failure to a file on the computer that found it, and T13's replay needs that file committed. After a failure on the host, someone has to copy the line it prints.

## What roj would need

This is a list, not a change. roj's owner decides.

1. A property layer. The eleven properties here are a start.
2. An integration layer with a name, which the 16 tests that need Git could begin.
3. One command for each of the six layers in its rule file.
4. A coverage file from the gate, and a required check on main.

## What this does not show

- One project, in Rust, on one Mac. A Swift app follows after the first version, as section 8 of the [product requirements](../../PRD.md) says.
- Whoever wrote the properties also chose the functions to plant faults in, so the 27 say what a property layer can add and not what it adds on average.
- The faults that only the models found were counted from roj's history. The trial did not find them again.
- The times are from a busy computer and are rough.
- The logs of roj's own runs on the host were not read, only their results.
- Nothing here judged a change. That needs the program.
