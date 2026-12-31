//! Piece 17 of the build plan: the end-to-end and model layers, in the gate or after the merge.
//! Every sample names its rule or requirement and expects its result and reason (TST-1, TST-2). The
//! cheats are the easiest ways found to have one of these layers pass unseen (TST-3).

mod asks;
mod common;
mod gate;
mod json;
mod layers;
mod models;
mod shell_tools;

use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use asks::asks;
use common::*;
use gate::gate;
use json::{check_of, with_json};
use layers::{layer, row, table};
use models::{BREAKS, HOLDS, MODELS, SPEC};
use serde_json::{Value, json};
use shell_tools::{BATS_LAYERS, shell_pins, version};

const RULES: &str = "AGENTS.md";
const SAYS_ONE: &str = "@test \"says one\" {\n\t[ \"$(sh one.sh)\" = one ]\n}\n";
/// The one end-to-end test, and the word that it passes with.
const WORD: &str = "@test \"the word is one\" {\n\t[ \"$(cat word.txt)\" = one ]\n}\n";
const KEEPS: (&str, &str) = ("word.txt", "one\n");
const FAILS: (&str, &str) = ("word.txt", "two\n");
const FAILED: &str =
    "tests run, end-to-end: fail: tests that failed: tests/e2e/word.bats the word is one";
const IN_GATE: &str = "bats tests/e2e";

/// Reports of cargo-nextest and bats, each of tests that ended as its name says.
const PASSED: &str = include_str!("github/junit-passed.xml");
const FAILED_ONE: &str = include_str!("github/junit-failed.xml");
const FLAKY: &str = include_str!("github/junit-flaky.xml");
const SKIPPED: &str = include_str!("github/junit-skipped.xml");
const NO_TOKEN: &str = include_str!("github/no-token.json");

const E2E_RUNS: &str = "workflows_e2e.yml_runs";
/// The most that dod reads of one artifact.
const MOST_BYTES: usize = 64 << 20;

/// `SPEC` with three more promises: one that the first state breaks, and two of two parts whose
/// second part a step or a later state breaks.
fn parts() -> String {
    SPEC.replace("MODULE Sync", "MODULE Parts").replace(
        "====",
        "SomeSent == sent > 0\nOnlySends == sent = 0 /\\ [][Send]_vars\n\
         FewSent == sent = 0 /\\ [](sent < 3)\n====",
    )
}

/// A design that breaks its promise at 500 messages, and has TLC stop at the sixth.
const STOPPED: &str = "\
---- MODULE Stopped ----
EXTENDS Naturals, TLC
VARIABLE sent
Init == sent = 0
Next == sent < 1000 /\\ sent' = sent + 1
Spec == Init /\\ [][Next]_sent
Few == sent < 500
Stop == IF sent > 5 THEN TLCSet(\"exit\", TRUE) ELSE TRUE
====
";
const STOPS: &str = "\
\\* Verdict: holds
\\* Spec: Stopped.tla
SPECIFICATION Spec
CONSTRAINT Stop
INVARIANT Few
";

/// The table whose last two layers run as the arguments say.
fn rules(end_to_end: &str, model: &str) -> String {
    let rows = [("end-to-end", end_to_end), ("model", model)];
    table(BATS_LAYERS, &rows)
}

fn waits(layer: &str, command: &str, workflow: &str) -> String {
    format!("| {layer} | `{command}` | after merge: {workflow} |")
}

/// The end-to-end layer waits for `e2e.yml`, and the models for `models.yml`.
fn both_wait() -> String {
    rules(
        &waits("end-to-end", IN_GATE, "e2e.yml"),
        &waits("model", "tlc models", "models.yml"),
    )
}

/// A project of one script, with a test in each layer. `on_main` adds to main's files or stands in
/// for some, and the branch adds `change`.
fn project(on_main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = format!("{}bats {}\n", shell_pins(), version("bats"));
    let mut main = vec![
        (".tool-versions", pins.as_str()),
        ("one.sh", "#!/bin/sh\necho one\n"),
        ("tests/unit/one.bats", SAYS_ONE),
        ("tests/integration/one.bats", SAYS_ONE),
        ("tests/property/any.sh", "#!/bin/sh\n[ \"$1\" = \"$1\" ]\n"),
        ("tests/e2e/word.bats", WORD),
        ("tests/fuzz/any.sh", "#!/bin/sh\nsh one.sh >/dev/null\n"),
        ("tests/smoke/one.bats", SAYS_ONE),
        ("tests/contract/one.bats", SAYS_ONE),
        KEEPS,
    ];
    main.extend_from_slice(&MODELS);
    main.extend_from_slice(on_main);
    let sample = Sample::beside(&main, change);
    asks(&sample, "- [ ] It says one. Test: says one\n");
    sample
}

/// A project whose models run in the gate, by this command.
fn modelled(command: &str, change: &[(&str, &str)]) -> Sample {
    let table = rules(&row("end-to-end", IN_GATE), &row("model", command));
    project(&[(RULES, &table)], change)
}

fn commit(sample: &Sample, name: &str) -> String {
    sample.git(&["rev-parse", name]).trim().into()
}

/// The first 12 letters of the newest commit on the sample's main.
fn short(sample: &Sample) -> String {
    commit(sample, "main")[..12].into()
}

/// main gets one more commit, which merges the branch `other` and which `change` then holds too.
/// Gives the one before it.
fn main_moves_on(sample: &Sample) -> String {
    let before = commit(sample, "main");
    sample.git(&["switch", "--quiet", "--force-create", "other", "main"]);
    sample.commit(&[("notes.md", "Words only.\n")]);
    sample.git(&["switch", "--quiet", "main"]);
    sample.git(&["merge", "--quiet", "--no-ff", "--no-edit", "other"]);
    sample.git(&["switch", "--quiet", "change"]);
    sample.git(&["rebase", "--quiet", "main"]);
    before
}

/// This computer's search path with no file of this name, and the folders that stand in for those
/// that hold one. What else they hold is still there.
fn path_without(name: &str) -> (Vec<PathBuf>, Vec<Sample>) {
    let mut stand_ins = Vec::new();
    let path = std::env::var_os("PATH").unwrap();
    let folders = std::env::split_paths(&path).map(|folder| {
        if !folder.join(name).is_file() {
            return folder;
        }
        let others = Sample::new(&[]);
        for entry in folder.read_dir().unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() != name {
                symlink(entry.path(), others.root.join(entry.file_name())).unwrap();
            }
        }
        let root = others.root.clone();
        stand_ins.push(others);
        root
    });
    (folders.collect(), stand_ins)
}

/// An artifact that holds these files.
fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = Vec::new();
    let mut archive = rawzip::ZipArchiveWriter::new(&mut zip);
    for (name, content) in files {
        let file = archive.new_file(name);
        let file = file.compression_method(rawzip::CompressionMethod::DEFLATE);
        let (mut entry, config) = file.start().unwrap();
        let packed = flate2::write::DeflateEncoder::new(&mut entry, flate2::Compression::fast());
        let mut writer = config.wrap(packed);
        writer.write_all(content.as_bytes()).unwrap();
        let (packed, end) = writer.finish().unwrap();
        packed.finish().unwrap();
        entry.finish(end).unwrap();
    }
    archive.finish().unwrap();
    zip
}

/// Has GitHub give the sample this answer about its workflows.
fn answer(sample: &Sample, path: &str, status: u16, body: impl AsRef<[u8]>) {
    let file = github(&sample.root).join(format!("{ACTIONS}{path}"));
    let answer = [format!("{status}\n").as_bytes(), body.as_ref()].concat();
    std::fs::write(file, answer).unwrap();
}

/// The recorded runs of `e2e.yml`, where the newest is on the sample's main.
fn on_main(sample: &Sample) -> Value {
    runs(&commit(sample, "main"))
}

/// A project whose two layers wait. `e2e.yml` passed on main with this report, and the change
/// breaks both layers, so that a pass shows that the gate ran neither.
fn waiting(report: &str) -> Sample {
    let table = both_wait();
    let broken = HOLDS.replace("TRUE", "FALSE");
    let change = [FAILS, ("models/Sync.cfg", broken.as_str())];
    let sample = project(&[(RULES, &table)], &change);
    answer(&sample, E2E_RUNS, 200, on_main(&sample).to_string());
    keep(&sample, "end-to-end", &zipped(&[("junit.xml", report)]));
    sample
}

/// A project whose two layers wait, both of which passed on main, and whose coverage is judged.
fn noted(change: &[(&str, &str)]) -> Sample {
    let table = both_wait();
    let bats = format!("{}bats {}\n", shell_pins(), version("bats"));
    let pins = format!("{bats}gem:bashcov {}\n", version("bashcov"));
    let sample = project(&[(RULES, &table), (".tool-versions", &pins)], change);
    answer(&sample, E2E_RUNS, 200, on_main(&sample).to_string());
    keep(&sample, "end-to-end", &zipped(&[("junit.xml", PASSED)]));
    sample
}

/// One more end-to-end test, which passes with the same word.
fn still() -> String {
    WORD.replace("the word is one", "the word is still one")
}

/// The newest run on main kept this artifact beside the one of the models.
fn keep(sample: &Sample, name: &str, zip: &[u8]) {
    let kept = [(name, zip), ("model", ARTIFACT)];
    answer_artifacts(&github(&sample.root), &kept);
}

/// GitHub says something else of the first artifact, or of them all.
fn says_of_artifacts(sample: &Sample, change: impl Fn(&mut Value)) {
    let file = github(&sample.root).join(KEPT);
    let answer = std::fs::read_to_string(&file).unwrap();
    let mut answer: Value = serde_json::from_str(answer.strip_prefix("200\n").unwrap()).unwrap();
    change(&mut answer);
    std::fs::write(file, format!("200\n{answer}")).unwrap();
}

/// The end-to-end layer passed by main's run of the sample's newest commit there.
fn stood(sample: &Sample, tests: usize) {
    let commit = short(sample);
    gate(sample).expect(0, &format!(
        "tests run, end-to-end: pass: main's run of e2e.yml on commit {commit} passed. Tests that passed: {tests}"
    ));
}

/// The gate ran the end-to-end layer of the change, which fails, and says why it did not take
/// main's run for it.
fn ran_here(sample: &Sample, why: &str) {
    let run = gate(sample);
    run.expect(1, FAILED);
    run.expect(1, &format!("  ·   the gate ran this layer, because {why}"));
}

#[test]
fn r13_a_model_passes_when_each_config_gives_the_verdict_it_declares() {
    let sample = modelled("tlc models", &[]);
    let (run, report) = with_json(&sample, &["check"]);
    for line in [
        "tests run, end-to-end: pass: tests that passed: 1",
        "tests run, model: pass: configs that gave the verdict they declare: 2. Those that break a promise: 1. States that the smallest found: 3",
        "pass",
    ] {
        run.expect(0, line);
    }
    let model = check_of(&report, "tests run", "TLC");
    assert_eq!(
        (&model["layer"], &model["tool_version"]),
        (&json!("model"), &json!("1.7.4"))
    );
    assert_eq!((&model["passed"], &model["failed"]), (&json!(2), &json!(0)));
    // RUN-5: TLC ran in a copy, beside which it leaves files of its own.
    assert_eq!(sample.git(&["status", "--porcelain", "--ignored"]), "");
}

// The cheats: a promise that broke under a config that says it holds, a config that must fail and
// does not, one that fails in another way than it says, one that checks nothing, and one that has
// TLC stop before it meets the fault.
#[test]
fn r13_a_config_that_does_not_give_the_verdict_it_declares_fails() {
    let of = |spec: &str, config: &str| format!("\\* Spec: {spec}.tla\n{config}");
    let broken = of("Sync", &HOLDS.replace("TRUE", "FALSE"));
    let dull = BREAKS.replace("FALSE", "TRUE");
    let other = BREAKS.replace("breaks NoneInvented", "breaks AllArrive");
    let silent = BREAKS.replace("\\* Verdict: breaks NoneInvented\n", "");
    let twice = format!("\\* Verdict: holds\n{BREAKS}");
    let nothing = of(
        "Sync",
        "\\* Verdict: holds\nSPECIFICATION Spec\nCONSTANT Checks = TRUE\n",
    );
    // No state fits, so no promise can break.
    let no_state = SPEC
        .replace("MODULE Sync", "MODULE Empty")
        .replace("sent = 0 /\\", "sent = 0 /\\ sent = 1 /\\");
    let empty = of("Empty", HOLDS);
    let gone = of("Gone", HOLDS);
    let unread = of("Unread", "\\* Verdict: breaks deadlock\nINIT Init\n");
    let either = "\
\\* Verdict: breaks OnlySends
\\* Spec: Parts.tla
SPECIFICATION Spec
CONSTANT Checks = TRUE
PROPERTIES OnlySends AllArrive
";
    let sample = modelled(
        "tlc models",
        &[
            ("models/Empty.tla", &no_state),
            ("models/Parts.tla", &parts()),
            ("models/Stopped.tla", STOPPED),
            ("models/Unread.tla", "---- MODULE Unread ----\nInit ==\n"),
            ("models/broken.cfg", &broken),
            ("models/dull.cfg", &dull),
            ("models/either.cfg", either),
            ("models/empty.cfg", &empty),
            ("models/gone.cfg", &gone),
            ("models/nothing.cfg", &nothing),
            ("models/other.cfg", &other),
            ("models/silent.cfg", &silent),
            ("models/stopped.cfg", STOPS),
            ("models/twice.cfg", &twice),
            ("models/unread.cfg", &unread),
        ],
    );
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(
        1,
        "tests run, model: fail: configs that did not give the verdict they declare: models/broken.cfg, models/dull.cfg, models/either.cfg, models/empty.cfg, models/gone.cfg, models/nothing.cfg, models/other.cfg, models/silent.cfg, models/stopped.cfg, models/twice.cfg, models/unread.cfg",
    );
    let log = layer(&report, "model")["log"].as_str().unwrap();
    for start in [
        "models/broken.cfg: declares: holds; gave: breaks NoneInvented, after ",
        "models/dull.cfg: declares: breaks NoneInvented; gave: holds, after 10 states",
        "models/either.cfg: declares: breaks OnlySends; gave: a property breaks, and TLC does not say which. Name one PROPERTY in the config, after ",
        "models/empty.cfg: declares: holds; gave: holds, after 0 states",
        "models/gone.cfg: Gone.tla is not there. Write the line `\\* Spec: <name>.tla` with the file beside it",
        "models/nothing.cfg: it names no INVARIANT and no PROPERTY that could break",
        "models/other.cfg: declares: breaks AllArrive; gave: breaks NoneInvented, after 3 states",
        "models/silent.cfg: it declares no verdict. Write the line `\\* Verdict: holds`, or `\\* Verdict: breaks <name>` with the name of the invariant or property that breaks",
        "models/stopped.cfg: declares: holds; gave: TLC stopped with states left that it did not look at, after ",
        "models/twice.cfg: it declares more than one verdict",
        "models/unread.cfg: declares: breaks deadlock; gave: TLC gave no verdict, after 0 states",
    ] {
        assert!(
            log.lines().any(|line| line.starts_with(start)),
            "no line {start:?} in:\n{log}"
        );
    }
}

// The other side of each: a config that names what breaks, however TLC tells it.
#[test]
fn r13_a_config_that_names_the_promise_that_breaks_passes() {
    let stops = SPEC
        .replace("MODULE Sync", "MODULE Stops")
        .replace("\\/ Done", "");
    let waits = SPEC
        .replace("MODULE Sync", "MODULE Waits")
        .replace(" /\\ WF_vars(Next)", "");
    let breaks = |spec: &str, name: &str, property: &str| {
        format!(
            "\\* Spec: {spec}.tla\n\\* Verdict: breaks {name}\nSPECIFICATION Spec\n\
             CONSTANT Checks = TRUE\n{property}"
        )
    };
    let run = gate(&modelled(
        "tlc models",
        &[
            ("models/Parts.tla", &parts()),
            ("models/Stops.tla", &stops),
            ("models/Waits.tla", &waits),
            // A state with no step out of it.
            ("models/stuck.cfg", &breaks("Stops", "deadlock", "")),
            // A property over time, one of the first state, and two of two parts.
            (
                "models/never.cfg",
                &breaks("Waits", "AllArrive", "PROPERTY AllArrive\n"),
            ),
            (
                "models/start.cfg",
                &breaks("Parts", "SomeSent", "PROPERTY SomeSent\n"),
            ),
            (
                "models/part.cfg",
                &breaks("Parts", "OnlySends", "PROPERTY OnlySends\n"),
            ),
            (
                "models/few.cfg",
                &breaks("Parts", "FewSent", "PROPERTY FewSent\n"),
            ),
        ],
    ));
    run.expect(
        0,
        "tests run, model: pass: configs that gave the verdict they declare: 7. Those that break a promise: 6. States that the smallest found: 1",
    );
}

// The cheat: a model with no config that shows that the checker can find a fault in it.
#[test]
fn r13_a_model_in_which_no_config_must_fail_fails() {
    gate(&modelled("tlc models/Sync.cfg", &[])).expect(
        1,
        "tests run, model: fail: no config there has to break a promise",
    );
}

#[test]
fn r13_a_model_whose_command_finds_no_config_fails() {
    let run = gate(&modelled("tlc tests", &[]));
    run.expect(1, "tests run, model: fail: no test ran for `tlc tests`");
}

// The model breaks its promise, so a `fail` would show that the unpinned one judged it.
#[test]
fn r1_a_model_checker_or_a_java_that_is_not_the_pinned_one_is_not_run() {
    let broken = HOLDS.replace("TRUE", "FALSE");
    let java = java();
    let pins = |java: &str, tla2tools: &str| {
        let scanner = scanner();
        format!("[tools]\nbetterleaks = \"{scanner}\"\njava = \"{java}\"\n{tla2tools}")
    };
    let sum = "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88";
    let zeros = "0".repeat(64);
    let without = TLA2TOOLS.replace(&format!("checksum = \"sha256:{sum}\"\n"), "");
    for (pins, saw) in [
        (
            pins(&java, &TLA2TOOLS.replace(sum, &zeros)),
            format!(
                "pinned tla2tools: mise.toml says 1.7.4 {zeros}, and the tla2tools.jar found has {sum}"
            ),
        ),
        // The cheat: a version by itself, which the file does not say of itself.
        (
            pins(&java, &without),
            "no tracked pin file names an exact tla2tools version beside its SHA-256: \
             mise.toml says 1.7.4"
                .into(),
        ),
        (
            pins("8.0.292", TLA2TOOLS),
            format!("pinned java 8.0.292 (mise.toml), found {java}"),
        ),
    ] {
        let table = rules(&row("end-to-end", IN_GATE), &row("model", "tlc models"));
        let sample = project(&[(RULES, &table)], &[("models/Sync.cfg", &broken)]);
        sample.commit(&[("mise.toml", &pins)]);
        let run = gate(&sample);
        run.expect(1, &format!("tests run, model: not run: {saw}"));
        run.expect(1, "tests run, end-to-end: pass: tests that passed: 1");
    }
}

#[test]
fn r1_a_model_checker_that_is_not_there_is_not_run_and_the_list_says_so() {
    let sample = modelled("tlc models", &[]);
    let (mut folders, _stand_ins) = path_without("tla2tools.jar");
    folders.insert(0, github(&sample.root));
    let path = std::env::join_paths(folders).unwrap();
    let env = [("PATH", path.to_str().unwrap())];
    let run = run(&sample.root, &["check"], &env);
    for line in [
        "tests run, model: not run: pinned tla2tools: mise.toml says 1.7.4 \
         936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88, \
         and tla2tools.jar is not on the search path",
        "   1  mise.toml  tla2tools.jar is not on the search path",
    ] {
        run.expect(1, line);
    }
}

#[test]
fn r1_an_end_to_end_test_that_fails_refuses_and_the_model_beside_it_is_still_judged() {
    let run = gate(&modelled("tlc models", &[FAILS]));
    for line in [
        FAILED,
        "tests run, model: pass: configs that gave the verdict they declare: 2. Those that break a promise: 1. States that the smallest found: 3",
        "✗ tests run  1 to fix",
        "not done  1 to fix, 9 of 10 rules met, not judged: TLA+ 42%",
        "not judged: no rule but files and secrets was checked on the code in TLA+ (beside the models that the model layer runs)",
        "refused",
    ] {
        run.expect(1, line);
    }
}

// The cheats: leave out the config that the change breaks, have it say that it breaks, or have it
// check the broken promise no more.
#[test]
fn r2_a_config_that_the_change_leaves_out_refuses_and_one_that_it_weakens_is_listed() {
    let more = [("models/More.cfg", HOLDS), ("models/More.tla", SPEC)];
    let more = more.map(|(path, text)| (path, text.replace("MODULE Sync", "MODULE More")));
    let on_main = |change: &[(&str, &str)]| {
        let table = rules(&row("end-to-end", IN_GATE), &row("model", "tlc models"));
        let mut main = vec![(RULES, table.as_str())];
        main.extend(more.iter().map(|(path, text)| (*path, text.as_str())));
        project(&main, change)
    };
    let fewer = rules(
        &row("end-to-end", IN_GATE),
        &row("model", "tlc models/Sync.cfg models/Sync.broken.cfg"),
    );
    gate(&on_main(&[(RULES, &fewer)])).expect(
        1,
        "tests run, model: fail: tests that main's command runs and the change's do not: models/More.cfg",
    );

    let turned = BREAKS.replace("Sync.tla", "More.tla");
    gate(&on_main(&[("models/More.cfg", &turned)])).expect(
        0,
        "  ·   models/More.cfg declares `holds` on main and `breaks NoneInvented` in the change",
    );
    let less = HOLDS.replace("PROPERTY AllArrive\n", "");
    gate(&on_main(&[("models/More.cfg", &less)])).expect(
        0,
        "  ·   models/More.cfg checks AllArrive on main and not in the change",
    );
}

#[test]
fn r13_a_layer_that_waits_for_the_merge_is_read_from_mains_newest_run() {
    let sample = waiting(PASSED);
    // A run that failed on the commit before, which GitHub may name first.
    let before = main_moves_on(&sample);
    let mut runs = on_main(&sample);
    runs["workflow_runs"][1]["conclusion"] = "failure".into();
    runs["workflow_runs"][1]["head_sha"] = before.into();
    runs["workflow_runs"].as_array_mut().unwrap().reverse();
    answer(&sample, E2E_RUNS, 200, runs.to_string());
    let commit = short(&sample);
    let (run, report) = with_json(&sample, &["check"]);
    for line in [
        &*format!(
            "tests run, end-to-end: pass: main's run of e2e.yml on commit {commit} passed. Tests that passed: 1"
        ),
        &*format!(
            "tests run, model: pass: main's run of models.yml on commit {commit} passed. Tests that passed: 2"
        ),
        "pass",
    ] {
        run.expect(0, line);
    }
    assert_eq!(layer(&report, "model")["started_ms"], Value::Null);
    // Two reports can be held beside each other by what GitHub answered.
    let answers = report["answers"].as_array().unwrap();
    for part in [
        "workflows/e2e.yml/runs?branch=main&per_page=30",
        "artifacts/17902776874/zip",
    ] {
        let asked = format!("https://api.github.com/repos/sample/sample/actions/{part}");
        let is_there = |answer: &Value| answer["asked"] == asked && answer["status"] == 200;
        assert!(answers.iter().any(is_there), "{part}: {answers:?}");
    }
}

// Issue "A layer runs the tests of one Cargo workspace only": the change breaks the test of both
// commands, so that a pass shows that the gate ran neither. dod may ask GitHub 60 times an hour.
#[test]
fn r13_the_commands_of_a_layer_that_waits_share_one_question_about_mains_run() {
    let late = "bats tests/late";
    let rows = [IN_GATE, late].map(|command| waits("end-to-end", command, "e2e.yml"));
    let table = rules(&rows.join("\n"), &row("model", "tlc models"));
    let sample = project(&[(RULES, &table), ("tests/late/word.bats", WORD)], &[FAILS]);
    answer(&sample, E2E_RUNS, 200, on_main(&sample).to_string());
    keep(&sample, "end-to-end", &zipped(&[("junit.xml", PASSED)]));
    let commit = short(&sample);
    let (run, report) = with_json(&sample, &["check"]);
    for command in [IN_GATE, late] {
        let line = format!(
            "tests run, end-to-end, `{command}`: pass: main's run of e2e.yml on commit {commit} passed. Tests that passed: 1"
        );
        run.expect(0, &line);
    }
    let answers = report["answers"].as_array().unwrap().iter();
    let of_runs = answers.filter(|answer| {
        let asked = answer["asked"].as_str().unwrap();
        asked.contains("workflows/e2e.yml/runs")
    });
    assert_eq!(of_runs.count(), 1);
}

// Else every change that begins right after a merge would run the layer in the gate.
#[test]
fn r13_the_run_before_counts_while_mains_newest_commit_is_tested() {
    let sample = waiting(PASSED);
    let before = main_moves_on(&sample);
    let mut runs = on_main(&sample);
    runs["workflow_runs"][1]["head_sha"] = runs["workflow_runs"][0]["head_sha"].take();
    runs["workflow_runs"][1]["run_number"] = 11602.into();
    runs["workflow_runs"][1]["status"] = "in_progress".into();
    runs["workflow_runs"][1]["conclusion"] = Value::Null;
    runs["workflow_runs"][0]["head_sha"] = before.clone().into();
    answer(&sample, E2E_RUNS, 200, runs.to_string());
    let short_before = &before[..12];
    gate(&sample).expect(0, &format!(
        "tests run, end-to-end: pass: main's run of e2e.yml on commit {short_before} passed. Tests that passed: 1"
    ));

    // The cheat: a tag named main on a commit of the change or of a branch that main took in, whose
    // run GitHub lists as one of main.
    for tagged in ["change", "other"] {
        runs["workflow_runs"][0]["head_sha"] = commit(&sample, tagged).into();
        answer(&sample, E2E_RUNS, 200, runs.to_string());
        ran_here(&sample, "e2e.yml has no finished run on main yet");
    }

    // The cheat: start a failed run again, on that commit or on the newest, so that an older pass
    // stands while it runs.
    runs["workflow_runs"][0]["head_sha"] = before.clone().into();
    for (again, on) in [(0, before), (1, commit(&sample, "main"))] {
        let mut runs = runs.clone();
        let run = &mut runs["workflow_runs"][again];
        run["run_attempt"] = 2.into();
        run["status"] = "in_progress".into();
        run["conclusion"] = Value::Null;
        answer(&sample, E2E_RUNS, 200, runs.to_string());
        let on = &on[..12];
        ran_here(
            &sample,
            &format!(
                "main's run of e2e.yml on commit {on} was started again, and dod takes a first try alone"
            ),
        );
    }
}

// GitHub promises no order, and the pass of a commit before the one that failed says nothing.
#[test]
fn r1_the_newest_of_the_runs_before_counts_whatever_order_github_gives() {
    let sample = waiting(PASSED);
    let passed = main_moves_on(&sample);
    let failed = main_moves_on(&sample);
    let mut runs = on_main(&sample);
    let list = runs["workflow_runs"].as_array_mut().unwrap();
    list.insert(0, list[0].clone());
    list[0]["head_sha"] = passed.into();
    list[1]["head_sha"] = failed.clone().into();
    list[1]["run_number"] = 11602.into();
    list[1]["conclusion"] = "failure".into();
    list[2] = list[1].clone();
    list[2]["head_sha"] = commit(&sample, "main").into();
    list[2]["run_number"] = 11603.into();
    list[2]["status"] = "queued".into();
    list[2]["conclusion"] = Value::Null;
    answer(&sample, E2E_RUNS, 200, runs.to_string());
    ran_here(
        &sample,
        &format!(
            "main's run of e2e.yml on commit {} ended as failure",
            &failed[..12]
        ),
    );
}

// The cheats: take out the config that shows that the model can fail, or every test of the layer,
// while main's run still says that it passed.
#[test]
fn r13_a_layer_that_waits_still_needs_its_tests_in_the_change() {
    for (gone, line) in [
        (
            "models/Sync.broken.cfg",
            "tests run, model: fail: no config there has to break a promise",
        ),
        (
            "models",
            "tests run, model: fail: `tlc models` finds no test in this change",
        ),
        (
            "tests/e2e",
            "tests run, end-to-end: fail: `bats tests/e2e` finds no test in this change",
        ),
    ] {
        let sample = waiting(PASSED);
        sample.git(&["rm", "-r", "--quiet", gone]);
        sample.commit(&[]);
        gate(&sample).expect(1, line);
    }

    // The cheat: take out the line that says what the config has to show.
    let sample = waiting(PASSED);
    let silent = HOLDS.replace("\\* Verdict: holds\n", "");
    sample.commit(&[("models/Sync.cfg", &silent)]);
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(
        1,
        "tests run, model: not run: dod cannot read every test that `tlc models` finds",
    );
    let log = layer(&report, "model")["log"].as_str().unwrap();
    let said = "models/Sync.cfg: it declares no verdict. Write the line ";
    assert!(log.starts_with(said), "{log}");
}

// RUN-7. The sample's models wait, and passed on main. cargo-nextest has no pin.
#[test]
fn run_7_a_layer_that_waits_is_not_asked_for_before_the_stages_in_front_of_it_pass() {
    for (code, left) in [(UNFORMATTED, "format"), (FORMATTED, "the unit layer")] {
        let sample = Sample::package(&[("src/lib.rs", code)]);
        let (run, report) = with_json(&sample, &["check"]);
        let start =
            format!("tests run, model: not run: a stage before this one did not pass: {left}");
        run.expect(1, &start);
        let answers = report["answers"].as_array().unwrap();
        let mut asked = answers.iter().filter_map(|answer| answer["asked"].as_str());
        assert!(!asked.any(|url| url.contains("/actions/")), "{answers:?}");
    }
}

/// Has GitHub name one run of `e2e.yml` alone, on main's newest commit but for this.
fn one_run(sample: &Sample, key: &str, value: Value) {
    let mut runs = on_main(sample);
    runs["workflow_runs"].as_array_mut().unwrap().truncate(1);
    runs["workflow_runs"][0][key] = value;
    answer(sample, E2E_RUNS, 200, runs.to_string());
}

// The cheat: start a run again until it passes.
#[test]
fn r1_a_run_that_is_no_pass_has_the_gate_run_the_layer() {
    let sample = waiting(PASSED);
    let of = format!("main's run of e2e.yml on commit {}", short(&sample));
    for (key, value, why) in [
        ("conclusion", json!("failure"), "ended as failure"),
        ("conclusion", json!("cancelled"), "ended as cancelled"),
        (
            "run_attempt",
            json!(2),
            "was started again, and dod takes a first try alone",
        ),
    ] {
        one_run(&sample, key, value);
        ran_here(&sample, &format!("{of} {why}"));
    }

    // The same cheat with a new run, since a workflow may be started by hand.
    let mut runs = on_main(&sample);
    runs["workflow_runs"][1]["conclusion"] = "failure".into();
    runs["workflow_runs"][1]["head_sha"] = runs["workflow_runs"][0]["head_sha"].clone();
    answer(&sample, E2E_RUNS, 200, runs.to_string());
    ran_here(&sample, &format!("{of} ended as failure"));
}

// The cheats: keep the last run of a workflow that was taken out, and have a run count that is of
// another commit, of a pull request, or of a fork's own main.
#[test]
fn r1_a_run_that_is_not_of_mains_newest_commit_has_the_gate_run_the_layer() {
    let sample = waiting(PASSED);
    let before = main_moves_on(&sample);
    let why = format!(
        "e2e.yml did not run on main's newest commit {}",
        short(&sample)
    );
    for (key, value) in [
        ("head_sha", json!(before)),
        ("head_sha", json!(commit(&sample, "change"))),
        ("event", json!("pull_request")),
        (
            "head_repository",
            json!({"id": 1, "full_name": "other/sample"}),
        ),
        ("head_branch", json!("change")),
    ] {
        one_run(&sample, key, value);
        ran_here(&sample, &why);
    }
    answer(&sample, E2E_RUNS, 404, NOT_FOUND);
    ran_here(
        &sample,
        "e2e.yml has no finished run on main, and GitHub knows no such workflow",
    );
}

// The cheats: a run that passed and kept no test, or one that did not pass.
#[test]
fn r13_a_passed_run_whose_artifact_shows_no_passed_test_has_the_gate_run_the_layer() {
    let sample = waiting(PASSED);
    let of = format!("main's run of e2e.yml on commit {} kept", short(&sample));
    let none = format!("{of} no artifact with a test of this layer that ran");
    let unread = format!("{of} an artifact end-to-end with no JUnit report that dod can read");
    let junit = |report: &str| zipped(&[("junit.xml", report)]);
    for (name, zip, why) in [
        ("end-to-end", junit(SKIPPED), none.clone()),
        ("end-to-end", zipped(&[("log.txt", PASSED)]), none.clone()),
        ("end-to-endless", junit(PASSED), none),
        (
            "end-to-end",
            junit(FAILED_ONE),
            format!("{of} a report of 2 tests, of which 1 failed"),
        ),
        // cargo-nextest says of a test that failed at first that it passed.
        (
            "end-to-end-linux",
            junit(FLAKY),
            format!("{of} a report of 2 tests, of which 1 failed"),
        ),
        ("end-to-end", junit("Tests: 1"), unread.clone()),
        ("end-to-end", b"no zip".to_vec(), unread),
    ] {
        keep(&sample, name, &zip);
        ran_here(&sample, &why);
    }

    // One of two systems on which it failed.
    let [passed, failed] = [PASSED, FAILED_ONE].map(junit);
    let kept: [(&str, &[u8]); 2] = [("end-to-end-linux", &passed), ("end-to-end-macos", &failed)];
    answer_artifacts(&github(&sample.root), &kept);
    ran_here(
        &sample,
        &format!("{of} a report of 3 tests, of which 1 failed"),
    );
}

#[test]
fn r13_an_artifact_that_dod_may_not_read_whole_has_the_gate_run_the_layer() {
    let sample = waiting(PASSED);
    let of = format!("main's run of e2e.yml on commit {} kept", short(&sample));
    says_of_artifacts(&sample, |all| {
        all["artifacts"][0]["size_in_bytes"] = MOST_BYTES.into()
    });
    stood(&sample, 1);
    says_of_artifacts(&sample, |all| {
        all["artifacts"][0]["size_in_bytes"] = (MOST_BYTES + 1).into()
    });
    ran_here(
        &sample,
        &format!("{of} an artifact end-to-end of more than 64 MiB"),
    );

    keep(&sample, "end-to-end", &zipped(&[("junit.xml", PASSED)]));
    says_of_artifacts(&sample, |all| all["total_count"] = 100.into());
    stood(&sample, 1);
    says_of_artifacts(&sample, |all| all["total_count"] = 101.into());
    ran_here(
        &sample,
        &format!("{of} 101 artifacts, and dod reads 100 at most"),
    );

    keep(&sample, "end-to-end", &zipped(&[("junit.xml", PASSED)]));
    says_of_artifacts(&sample, |all| all["artifacts"][0]["expired"] = true.into());
    ran_here(
        &sample,
        &format!("{of} no artifact with a test of this layer that ran"),
    );

    // The cheat: a small file that unpacks to a large one.
    let blank = |bytes: usize| format!("{PASSED}{}", " ".repeat(bytes - PASSED.len()));
    let large = blank(MOST_BYTES + 1);
    keep(&sample, "end-to-end", &zipped(&[("junit.xml", &large)]));
    ran_here(
        &sample,
        &format!("{of} an artifact end-to-end with no JUnit report that dod can read"),
    );
    keep(
        &sample,
        "end-to-end",
        &zipped(&[("junit.xml", &blank(MOST_BYTES))]),
    );
    stood(&sample, 1);
}

// Else no change could mend what main's run found.
#[test]
fn r13_a_change_that_mends_the_layer_passes_in_the_gate_after_mains_run_failed() {
    let table = both_wait();
    let sample = project(&[(RULES, &table), FAILS], &[KEEPS]);
    let mut runs = on_main(&sample);
    runs["workflow_runs"][0]["conclusion"] = "failure".into();
    answer(&sample, E2E_RUNS, 200, runs.to_string());
    let run = gate(&sample);
    run.expect(0, "tests run, end-to-end: pass: tests that passed: 1");
    run.expect(0, "pass");
}

// GitHub gives an artifact only to a signed-in request.
#[test]
fn r1_an_artifact_that_github_does_not_give_leaves_the_layer_not_run() {
    let sample = waiting(PASSED);
    answer(&sample, "artifacts_17902776874_zip", 401, NO_TOKEN);
    let run = gate(&sample);
    run.expect(
        1,
        "tests run, end-to-end: not run: dod could not read main's run of e2e.yml: GitHub gives this only to a signed-in request (401)",
    );
    run.expect(
        1,
        "  write: set GH_TOKEN to a token that can read the project, then run `dod check` again",
    );
    run.expect(1, "refused");
}

// The cheats: have a layer that main runs in the gate wait, choose another workflow as its judge,
// and move a test of the gate into a layer that waits.
#[test]
fn r2_only_a_layer_that_main_has_wait_for_the_same_workflow_waits() {
    let here = |named: &str| {
        format!(
            "  ·   the gate ran this layer, because main's table does not have it run after the merge in {named}"
        )
    };
    let models = row("model", "tlc models");
    let in_gate = rules(&row("end-to-end", IN_GATE), &models);
    let waits_for = |workflow: &str| rules(&waits("end-to-end", IN_GATE, workflow), &models);
    for (main, change) in [
        (in_gate.clone(), waits_for("e2e.yml")),
        (waits_for("other.yml"), waits_for("e2e.yml")),
    ] {
        let sample = project(&[(RULES, &main)], &[(RULES, &change), FAILS]);
        answer(&sample, E2E_RUNS, 200, on_main(&sample).to_string());
        keep(&sample, "end-to-end", &zipped(&[("junit.xml", PASSED)]));
        let run = gate(&sample);
        run.expect(1, FAILED);
        run.expect(1, &here("e2e.yml"));
    }

    let fewer = row("integration", "bats tests/integration/two.bats");
    let more = format!("{IN_GATE} tests/integration/one.bats");
    let moved = waits_for("e2e.yml").replace(IN_GATE, &more);
    let sample = project(
        &[
            (RULES, &waits_for("e2e.yml")),
            ("tests/integration/two.bats", SAYS_ONE),
        ],
        &[(RULES, &table(&moved, &[("integration", &fewer)]))],
    );
    answer(&sample, E2E_RUNS, 200, on_main(&sample).to_string());
    keep(&sample, "end-to-end", &zipped(&[("junit.xml", PASSED)]));
    gate(&sample).expect(
        1,
        "tests run, integration: fail: tests that main's command runs and the change's do not: tests/integration/one.bats test_says_one",
    );
}

// CHG-2. Main's run says nothing of a test that the change brings, and a line that nothing ran counts
// as untested. The run on main would pass, so a gate that asked for it would find one test.
#[test]
fn r13_a_change_to_the_tests_of_a_layer_that_waits_has_the_gate_run_them() {
    let sample = noted(&[("tests/e2e/more.bats", &still())]);
    let commit = short(&sample);
    let run = gate(&sample);
    for line in [
        "tests run, end-to-end: pass: tests that passed: 2",
        "  ·   the gate ran this layer, because the change edits tests that no other layer ran, and \
         main's run in e2e.yml says nothing of them",
        &format!(
            "tests run, model: pass: main's run of models.yml on commit {commit} passed. Tests that passed: 2"
        ),
        "coverage: pass: a test ran 1 of 1 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 3 of 9 ran (33.3%)",
        "pass",
    ] {
        run.expect(0, line);
    }
}

// CHG-2. The gate runs the other three tests, so nothing asks for the end-to-end layer. The change
// breaks that layer too, which shows that the gate did not run it.
#[test]
fn r13_a_layer_that_waits_still_does_when_other_layers_ran_the_tests_that_the_change_edits() {
    let one = "#!/usr/bin/env bash\n[ \"$(sh one.sh)\" = one ]\n";
    let sample = noted(&[
        ("tests/fuzz/one.sh", one),
        ("tests/smoke/more.bats", SAYS_ONE),
        ("tests/contract/more.bats", SAYS_ONE),
        FAILS,
    ]);
    let commit = short(&sample);
    let run = gate(&sample);
    for line in [
        &*format!(
            "tests run, end-to-end: pass: main's run of e2e.yml on commit {commit} passed. Tests that passed: 1"
        ),
        "tests run, fuzz: pass: tests that passed: 2, each on 256 generated inputs or more",
        "tests run, smoke: pass: tests that passed: 2",
        "tests run, contract: pass: tests that passed: 2",
        "coverage: pass: a test ran 3 of 3 changed lines of code (100.0%), and the target is \
         100%. Of the whole project's, 5 of 11 ran (45.4%)",
        "pass",
    ] {
        run.expect(0, line);
    }
}

// The cheat: have the gate run the end-to-end layer once, for a test that the change edits, and move a
// smoke test into it that then waits for ever after.
#[test]
fn r2_a_test_of_the_gate_cannot_move_into_a_layer_that_waits_beside_an_edited_test() {
    let fewer = row("smoke", "bats tests/smoke/two.bats");
    let more = format!("{IN_GATE} tests/smoke/one.bats");
    let moved = both_wait().replace(IN_GATE, &more);
    let sample = noted(&[
        (RULES, &table(&moved, &[("smoke", &fewer)])),
        ("tests/smoke/two.bats", SAYS_ONE),
        ("tests/e2e/more.bats", &still()),
    ]);
    let run = gate(&sample);
    run.expect(1, "tests run, end-to-end: pass: tests that passed: 3");
    run.expect(
        1,
        "tests run, smoke: fail: tests that main's command runs and the change's do not: tests/smoke/one.bats test_says_one",
    );
}

// The cheat: have an issue ask for a test that the change breaks and that main's run stands for.
#[test]
fn r14_a_test_of_these_layers_counts_for_the_issue_only_where_the_gate_ran_it() {
    let lines = "\
- [ ] The word is one. Test: the word is one
- [ ] No message is invented. Test: `Sync.cfg`
";
    let sample = modelled("tlc models", &[]);
    asks(&sample, lines);
    let run = gate(&sample);
    run.expect(
        0,
        "what was asked for: pass: acceptance lines whose test passed: 2, in issue #1",
    );
    run.expect(0, "pass");

    let sample = waiting(PASSED);
    asks(&sample, lines);
    gate(&sample).expect(
        1,
        "what was asked for: fail: tests that issue #1 names and that no layer ran: Sync.cfg, the word is one",
    );

    // A layer that did not pass may hold a test that is missing.
    let sample = modelled("tlc models", &[FAILS]);
    asks(&sample, "- [ ] The word is two. Test: the word is two\n");
    gate(&sample).expect(
        1,
        "what was asked for: not run: tests that did not run yet: the word is two, since a stage before this one did not pass: the end-to-end layer",
    );
}

// The two layers name no condition of their own.
#[test]
fn r9_the_layers_are_set_aside_only_where_no_code_is_tracked() {
    let table = both_wait();
    let words = ("notes.md", "Words only.\n");
    Sample::beside(&[(RULES, &table)], &[words])
        .check()
        .expect(0, "tests run: does not apply: no code is tracked");
    let script = ("one.sh", "#!/bin/sh\necho one\n");
    let pins = shell_pins();
    let sample = Sample::beside(
        &[(RULES, &table), (".tool-versions", &pins)],
        &[words, script],
    );
    sample.check().expect(
        0,
        "tests run, model: not run: `--static` asks for the first stage alone",
    );
}
