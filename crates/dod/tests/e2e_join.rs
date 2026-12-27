//! Piece 16 of the build plan: `dod join`, which answers once for every system that the rule file
//! names (RUN-3, MRG-1), and judges the lines that their runs reached together (CHG-2, CHG-3). Every
//! sample names its rule or requirement and expects its result and reason (TST-1, TST-2). The
//! cheats are the easiest ways found to have a system that did not pass read as one that did
//! (TST-3).
//!
//! One computer stands in for each system here: a sample's code reads `SAMPLE_SYSTEM` where a
//! project's would ask which system it is on.

mod asks;
mod common;
mod json;
mod models;
mod refused;
mod scripts;
mod shell_tools;
mod tested;

use std::path::PathBuf;

use common::*;
use json::{check_of, with_json, with_json_in};
use refused::Refused;
use scripts::scripts_beside;
use serde_json::{Value, json};
use shell_tools::BATS_LAYERS;
use tested::{DOUBLE, tested, tested_beside};

const PASSES: &str = "this system passes. The gate is `dod join`, over every system";
/// The first stage of a document names no test for its issue, and nothing else is left of it.
const ALL_BUT_ASKED: &[&str] = &["what was asked for"];
const LEFT: &[&str] = &["proven merge", "what was asked for"];
const WAITS: &str = "· waiting  coverage is judged by dod join, over the runs on linux and macos \
                     together";
/// Builds the code of the system that the sample stands in for.
const BUILD: &str = "\
fn main() {
    println!(\"cargo::rerun-if-env-changed=SAMPLE_SYSTEM\");
    println!(\"cargo::rustc-check-cfg=cfg(system, values(\\\"linux\\\", \\\"macos\\\", \\\"none\\\"))\");
    if let Ok(system) = std::env::var(\"SAMPLE_SYSTEM\") {
        println!(\"cargo::rustc-cfg=system=\\\"{system}\\\"\");
    }
}
";

/// A rule file's table of tests, below a line that names the systems.
fn on_systems(systems: &str, layers: &str) -> String {
    let heading = "## Test layers\n";
    layers.replace(heading, &format!("{heading}\nSystems: {systems}\n"))
}

/// The gate as the job of a system runs it, with the result file that it leaves.
fn gate_on(sample: &Sample, system: &str) -> (Run, Value) {
    let (run, report) = with_json_in(sample, &["check"], &[("SAMPLE_SYSTEM", system)]);
    (run, as_on(system, &report))
}

/// The result as a computer with this system writes it.
fn as_on(system: &str, report: &Value) -> Value {
    let mut report = report.clone();
    report["system"] = format!("{system}-aarch64").into();
    for check in report["checks"].as_array_mut().unwrap() {
        if let Some(whole) = check.pointer_mut("/lines/whole/0/system") {
            *whole = system.into();
        }
    }
    report
}

/// Each file in a folder of its own, as GitHub's action unpacks what the jobs kept.
fn unpacked(sample: &Sample, files: &[(&str, String)]) -> PathBuf {
    let folder = github(&sample.root).join("results");
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir(&folder).unwrap();
    for (name, text) in files {
        let file = folder.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    folder
}

/// `dod join` on what the jobs of these systems kept.
fn join(sample: &Sample, results: &[&Value]) -> Run {
    let files = results.iter().enumerate();
    let files = files.map(|(at, report)| (format!("gate-{at}/result.json"), report.to_string()));
    let files: Vec<(String, String)> = files.collect();
    let files: Vec<_> = files.iter().map(|(name, t)| (&**name, t.clone())).collect();
    join_files(sample, &files)
}

fn join_files(sample: &Sample, files: &[(&str, String)]) -> Run {
    let folder = unpacked(sample, files);
    run(&sample.root, &["join", folder.to_str().unwrap()], &[])
}

/// Where a file of `join` was read, as the report names it.
fn place(sample: &Sample, at: usize) -> String {
    let folder = github(&sample.root).join("results");
    format!("{}/gate-{at}/result.json", folder.display())
}

fn commit(sample: &Sample, name: &str) -> String {
    sample.git(&["rev-parse", name]).trim().into()
}

fn no_result(system: &str) -> String {
    format!("no result of the gate on {system} was given to dod join")
}

/// A project of documents whose gate runs on both systems.
fn documents() -> Sample {
    let rules = on_systems("linux, macos", LAYERS);
    Sample::beside(&[("AGENTS.md", &rules)], &[("notes.md", "# Notes\n")])
}

// The order that proofs/tla/R11.broken.cfg finds: a check that only looks for a job that failed is
// green where a job was skipped or cancelled, or ran on an older commit, since none of them says
// that it failed.
#[test]
fn replay_r11_a_system_with_no_passing_result_for_the_commit_refuses() {
    let rules = on_systems("linux, macos", LAYERS);
    let sample = tested_beside(&[("AGENTS.md", &rules)], &[("notes.md", "# Notes\n")]);
    let (run, older) = gate_on(&sample, "macos");
    run.expect(0, "pass");
    sample.commit_as("more\n\nCloses #1\n", &[("more.md", "# More\n")]);
    let (_, linux) = gate_on(&sample, "linux");
    let macos = as_on("macos", &linux);

    let run = join(&sample, &[&linux, &macos]);
    run.expect(0, "pass");
    run.expect(
        0,
        "proven merge: pass: the gate ran on this commit on linux-aarch64 and macos-aarch64",
    );
    // The change edits no code, so no test has to come with it and no line has to run.
    run.expect(0, "done  12 of 12 rules met");

    let run = join(&sample, &[]);
    run.refuses(1, &["proven merge"]);
    for line in [
        &format!("   1  {}", no_result("linux")),
        &format!("   2  {}", no_result("macos")),
        "· waiting  the other 13 rules start once that is fixed",
        "refused",
    ] {
        run.expect(1, line);
    }
    let run = join(&sample, &[&linux]);
    run.refuses(1, &["proven merge"]);
    for line in [
        &format!("   1  {}", no_result("macos")),
        "  cause: the gate has to pass on each system that `Systems:` names in AGENTS.md, on main or \
         in the change. A job that was skipped or cancelled, or that ended before dod did, leaves \
         no result",
        "  write: open the job for macos. Run it again where it was cancelled, mend what ended it, \
         and take out any condition that skips it",
    ] {
        run.expect(1, line);
    }
    let run = join(&sample, &[&linux, &older]);
    run.refuses(1, &["proven merge"]);
    let (judged, here) = (commit(&sample, "HEAD~1"), commit(&sample, "HEAD"));
    let saw = format!(
        "the result of macos-aarch64 in {} does not count: it judged {}, and {} is checked out here",
        place(&sample, 1),
        &judged[..7],
        &here[..7]
    );
    run.expect(1, &format!("   1  {saw}"));
    // Nothing says which of two results of one system is the later one.
    join(&sample, &[&linux, &macos, &older]).refuses(1, &["proven merge"]);

    // The cheat: a file whose verdict was edited, beside the check that failed.
    let mut edited = macos.clone();
    edited["checks"][0]["result"] = "fail".into();
    assert_eq!(edited["checks"][0]["rule"], "rule file");
    assert_eq!(edited["verdict"], "done");
    let run = join(&sample, &[&linux, &edited]);
    run.expect(1, "refused");
    assert!(
        run.out.contains("\nrule file on macos: fail: "),
        "{}",
        run.out
    );
}

// R11, and TST-7's twin of it in the core.
#[test]
fn r11_a_result_that_is_no_whole_run_of_this_dod_on_this_commit_refuses() {
    let sample = documents();
    let (run, linux) = gate_on(&sample, "linux");
    run.refuses(1, ALL_BUT_ASKED);
    let macos = as_on("macos", &linux);
    join(&sample, &[&linux, &macos]).refuses(1, ALL_BUT_ASKED);

    let edited = |edit: fn(&mut Value)| {
        let mut report = macos.clone();
        edit(&mut report);
        report
    };
    let here = commit(&sample, "HEAD");
    let main = commit(&sample, "main");
    let another = "1111111111111111111111111111111111111111";
    for (result, why) in [
        (
            edited(|report| report["dod"] = "0.0.1".into()),
            "dod 0.0.1 wrote it, and this is dod 0.0.0".to_string(),
        ),
        (
            edited(|report| report["stages"] = "static".into()),
            "it is of `dod check --static`, which is no gate".into(),
        ),
        (
            edited(|report| report["uncommitted"] = true.into()),
            "files differed from the commit while it ran".into(),
        ),
        (
            edited(|report| report["commit"] = Value::Null),
            "it judged no commit".into(),
        ),
        (
            edited(|report| report["main"] = Value::Null),
            "it found no main".into(),
        ),
        (
            edited(|report| report["main"] = "1111111111111111111111111111111111111111".into()),
            format!(
                "it judged the change beside main {}, and main is {} here",
                &another[..7],
                &main[..7]
            ),
        ),
        (
            edited(|report| {
                let checks = report["checks"].as_array_mut().unwrap();
                checks.retain(|check| check["rule"] != "secrets");
            }),
            "it holds no check of secrets".into(),
        ),
    ] {
        let run = join(&sample, &[&linux, &result]);
        run.refuses(1, LEFT);
        let saw = format!(
            "the result of macos-aarch64 in {} does not count: {why}",
            place(&sample, 1)
        );
        run.expect(1, &format!("   1  {saw}"));
    }

    // Two files that are no result, beside one of each system.
    for text in ["{\"dod\": \"0.0.0\"", "{}"] {
        let run = join_files(
            &sample,
            &[
                ("a/linux.json", linux.to_string()),
                ("b/macos.json", macos.to_string()),
                ("c/broken.json", text.into()),
            ],
        );
        run.refuses(1, LEFT);
        let broken = github(&sample.root).join("results/c/broken.json");
        let saw = format!(
            "the result in {} does not count: it is no result of this dod's check, by line 1, \
             column {}",
            broken.display(),
            text.len()
        );
        run.expect(1, &format!("   1  {saw}"));
    }

    // What `dod join` itself wrote is of no one system.
    let folder = unpacked(&sample, &[("linux.json", linux.to_string())]);
    let command = ["join", folder.to_str().unwrap()];
    let (_, joined) = with_json(&sample, &command);
    assert_eq!(joined["commit"], json!(here));
    let joined = as_on("macos", &joined);
    let run = join(&sample, &[&linux, &joined]);
    run.refuses(1, LEFT);
    let saw = format!(
        "   1  the result of macos-aarch64 in {} does not count: it is of `dod join`, and not of \
         one system",
        place(&sample, 1)
    );
    run.expect(1, &saw);
}

#[test]
fn r11_a_project_that_names_no_system_needs_one_result() {
    let sample = tested(&[("notes.md", "# Notes\n")]);
    let (run, result) = gate_on(&sample, "linux");
    run.expect(0, "pass");
    let run = join(&sample, &[&result]);
    run.expect(0, "pass");
    run.expect(
        0,
        "proven merge: pass: the gate ran on this commit on linux-aarch64",
    );
    // A gate that failed keeps its result too.
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    sample.check().refuses(1, &["format"]);
    let (run, result) = gate_on(&sample, "linux");
    run.refuses(1, &["format", "coverage"]);
    join(&sample, &[&result]).refuses(1, &["format", "coverage"]);
    sample.commit(&[("src/lib.rs", FORMATTED)]);
    sample.check().refuses(0, &[]);

    let none = "no result of the gate was given to dod join";
    let run = join(&sample, &[]);
    run.expect(1, &format!("   1  {none}"));
    // A job that kept nothing leaves no folder either.
    let args = ["join", "no-such-folder", "nor-this.json"];
    common::run(&sample.root, &args, &[]).expect(1, &format!("   1  {none}"));
}

// One system may be named and two kinds of computer run it.
#[test]
fn r1_two_runs_of_one_system_both_count_and_are_named_in_full() {
    let rules = on_systems("linux", BATS_LAYERS);
    let test = "@test \"fails on Intel\" {\n\t[ \"$SAMPLE_SYSTEM\" != intel ]\n}\n";
    let sample = scripts_beside(&[("AGENTS.md", &rules)], &[("tests/unit/fails.bats", test)]);
    let (run, arm) = gate_on(&sample, "linux");
    run.expect(0, "pass");
    let (run, mut intel) = gate_on(&sample, "intel");
    run.refuses(1, &["tests run"]);
    intel["system"] = "linux-x86_64".into();

    let run = join(&sample, &[&arm, &intel]);
    run.refuses(1, &["tests run"]);
    for line in [
        "tests run, unit on linux-aarch64: pass: tests that passed: 2",
        "tests run, unit on linux-x86_64: fail: tests that failed: tests/unit/fails.bats fails on Intel",
        "   1  tests/unit/fails.bats:2  on linux-x86_64: fails on Intel failed",
    ] {
        run.expect(1, line);
    }
}

// The change drops a system from the line, so that its own gate asks for one result less.
#[test]
fn r2_the_systems_of_main_and_of_the_change_count_together() {
    for (main, change) in [
        ("linux, macos", "linux"),
        ("linux", "linux, macos"),
        ("macos", "linux"),
    ] {
        let (main, change) = (on_systems(main, LAYERS), on_systems(change, LAYERS));
        let sample = Sample::beside(&[("AGENTS.md", &main)], &[("AGENTS.md", &change)]);
        let (_, linux) = gate_on(&sample, "linux");
        let run = join(&sample, &[&linux]);
        run.refuses(1, LEFT);
        run.expect(1, &format!("   1  {}", no_result("macos")));
        let macos = as_on("macos", &linux);
        join(&sample, &[&linux, &macos]).refuses(1, ALL_BUT_ASKED);
    }
    // Without the whole line too.
    let main = on_systems("macos", LAYERS);
    let sample = Sample::beside(&[("AGENTS.md", &main)], &[("AGENTS.md", LAYERS)]);
    let (_, linux) = gate_on(&sample, "linux");
    let run = join(&sample, &[&linux]);
    run.expect(1, &format!("   1  {}", no_result("macos")));
}

#[test]
fn r11_a_line_that_names_no_system_or_an_unknown_one_refuses() {
    for (systems, saw) in [
        ("", "names no system"),
        (" , ", "names no system"),
        ("windows", "names windows, which dod does not run on"),
        (
            "Linux, windows, bsd",
            "names windows and bsd, which dod does not run on",
        ),
    ] {
        let rules = on_systems(systems, LAYERS);
        let sample = Sample::new(&[("AGENTS.md", &rules)]);
        let (run, result) = gate_on(&sample, "linux");
        run.refuses(1, LEFT);
        run.expect(1, &format!("   1  the `Systems:` line in AGENTS.md {saw}"));
        run.expect(
            1,
            "  write: name linux or macos there, split by commas, or take the line out of a \
             project with one system",
        );
        join(&sample, &[&result]).refuses(1, LEFT);
    }
    // One that main holds is the change's to mend, and what a fence quotes is an example.
    let main = on_systems("windows", LAYERS);
    let quoted = LAYERS.replace(
        "## Test layers\n",
        "## Test layers\n\n```\nSystems: macos\n```\n",
    );
    let sample = Sample::beside(&[("AGENTS.md", &main)], &[("AGENTS.md", &quoted)]);
    let (run, result) = gate_on(&sample, "linux");
    run.refuses(1, ALL_BUT_ASKED);
    join(&sample, &[&result]).refuses(1, ALL_BUT_ASKED);
}

// RUN-3 and MRG-1. The job of the system that passes is green by itself, and the one check that
// GitHub requires is not.
#[test]
fn run_3_a_change_that_fails_on_one_system_alone_is_refused() {
    let rules = on_systems("linux, macos", BATS_LAYERS);
    let main = [("AGENTS.md", &*rules)];
    let test = "\
@test \"fails on macOS\" {
	[ \"$SAMPLE_SYSTEM\" != macos ]
}
";
    let sample = scripts_beside(&main, &[("tests/unit/fails.bats", test)]);
    let (run, linux) = gate_on(&sample, "linux");
    run.expect(0, PASSES);
    run.expect(0, WAITS);
    let (run, macos) = gate_on(&sample, "macos");
    run.refuses(1, &["tests run"]);

    let run = join(&sample, &[&linux, &macos]);
    run.refuses(1, &["tests run"]);
    for line in [
        "proven merge: pass: the gate ran on this commit on linux-aarch64 and macos-aarch64",
        "tests run, unit on linux: pass: tests that passed: 2",
        "tests run, unit on macos: fail: tests that failed: tests/unit/fails.bats fails on macOS",
        "   1  tests/unit/fails.bats:2  on macos: fails on macOS failed",
        "refused",
    ] {
        run.expect(1, line);
    }
    // Both systems gave the same for this one.
    run.expect(
        1,
        "secrets: pass: tracked files given to betterleaks: 16, and commits: 1",
    );
}

/// 100 changed lines of code. Each system's run reaches those of its own, the 7 of the test and of
/// what stands around them, and none of the `untested` ones.
fn hundred_of_shell(untested: usize) -> [(&'static str, String); 3] {
    let step = "\t\tn=$((n + 1))\n";
    let (linux, macos) = (44, 100 - 7 - 44 - untested);
    let own = format!(
        "own() {{\n\tlocal n=$1\n\tif [ \"$SAMPLE_SYSTEM\" = linux ]; then\n{}\telse\n{}\tfi\n\
         \techo \"$n\"\n}}\n",
        step.repeat(linux),
        step.repeat(macos)
    );
    let never = format!("never() {{\n{}}}\n", "\techo\n".repeat(untested));
    let test = "source lib/own.bash\n\n@test \"counts up\" {\n\trun own 0\n\t[ \"$status\" = 0 ]\n\
                \t[ -n \"$output\" ]\n}\n";
    [
        ("lib/never.bash", never),
        ("lib/own.bash", own),
        ("tests/unit/own.bats", test.into()),
    ]
}

fn borrowed<'a>(files: &'a [(&'a str, String)]) -> Vec<(&'a str, &'a str)> {
    let files = files.iter();
    files.map(|(name, text)| (*name, text.as_str())).collect()
}

/// The sample with that change, and what each system's job kept. Neither run reaches 95% by itself,
/// and neither refuses for that.
fn hundred(untested: usize) -> (Sample, [Value; 2]) {
    let rules = on_systems("linux, macos", BATS_LAYERS);
    let change = hundred_of_shell(untested);
    let sample = scripts_beside(&[("AGENTS.md", &rules)], &borrowed(&change));
    let results = ["linux", "macos"].map(|system| {
        let (run, result) = gate_on(&sample, system);
        run.expect(0, PASSES);
        run.expect(0, WAITS);
        result
    });
    (sample, results)
}

// CHG-2 and CHG-3.
#[test]
fn r4_95_of_100_lines_that_the_systems_ran_between_them_pass() {
    let (sample, [linux, macos]) = hundred(5);
    let run = join(&sample, &[&linux, &macos]);
    for line in [
        "coverage: pass: a test ran 95 of 100 changed lines of code (95.0%), and the target is \
         100%. Of the whole project's, 64 of 119 ran on linux (53.7%) and 64 of 119 ran on macos \
         (53.7%)",
        "  ·   changed lines of code that no test ran: lib/never.bash 2 to 6",
        "pass",
    ] {
        run.expect(0, line);
    }
    // The cheat: one system's result under the name of the other too.
    let run = join(&sample, &[&linux, &as_on("macos", &linux)]);
    run.refuses(1, &["coverage"]);
    run.expect(1, "   2  lib/own.bash:49   no test runs lines 49 to 92");
}

#[test]
fn r4_94_of_100_lines_that_the_systems_ran_between_them_refuse() {
    let (sample, [linux, macos]) = hundred(6);
    let run = join(&sample, &[&linux, &macos]);
    run.refuses(1, &["coverage"]);
    run.expect(1, "   1  lib/never.bash:2  no test runs lines 2 to 7");
}

// R3 and R4. The cheat puts the untested lines where neither system builds them, so that no coverage
// file holds them. The lines that one system alone builds count, each from its own run.
#[test]
fn r3_a_line_that_no_system_builds_counts_as_untested() {
    let rules = on_systems("linux, macos", LAYERS);
    let own = |system: &str| {
        format!("\n#[cfg(system = \"{system}\")]\npub fn own(n: u64) -> u64 {{\n    n + 1\n}}\n")
    };
    let test = "\n#[cfg(test)]\nmod own {\n    #[test]\n    fn is_more() {\n        \
                assert!(super::own(2) > 2);\n    }\n}\n";
    let own = ["linux", "macos", "none"].map(own).concat();
    let sample = tested_beside(
        &[("AGENTS.md", &rules), ("build.rs", BUILD)],
        &[("src/lib.rs", &format!("{DOUBLE}{own}{test}"))],
    );
    let [linux, macos] = ["linux", "macos"].map(|system| {
        let (run, result) = gate_on(&sample, system);
        run.expect(0, PASSES);
        let left = check_of(&result, "coverage", "cargo-llvm-cov");
        assert_eq!(left["result"], "not run");
        result
    });
    let run = join(&sample, &[&linux, &macos]);
    run.refuses(1, &["coverage"]);
    run.expect(1, "   1  src/lib.rs:25  no test runs line 25");
    let told = "coverage: fail: a test ran 9 of 10 changed lines of code (90.0%), ";
    let is_told = |line: &str| line.starts_with(told);
    assert!(run.out.lines().any(is_told), "{}", run.out);
}

// Whoever may read the project may read what a job keeps. main holds both tokens, since a new one
// stops the tests. The cheat has two files read as one, so that the lines of the one that ran count
// for the other.
#[test]
fn a_secret_in_a_file_name_stays_out_of_the_lines_that_are_left() {
    // Put together here so that dod's own source holds none.
    let ran = ["ghp", "aB3dE5fG7hJ9kL1mN3pQ5rS7tU9vW1xY3zA5"].join("_");
    let never = ["ghp", "Zy8xW6vU4tS2rQ0pO9nM7lK5jH3gF1eD2cB4"].join("_");
    let rules = on_systems("linux, macos", BATS_LAYERS);
    let notes = format!("one = \"{ran}\"\ntwo = \"{never}\"\n");
    let test =
        "@test \"the first one starts\" {\n\trun bash lib/ghp_a*.bash\n\t[ \"$output\" = hi ]\n}\n";
    let script = "#!/usr/bin/env bash\necho hi\n";
    let sample = scripts_beside(
        &[("AGENTS.md", &rules), ("notes.toml", &notes)],
        &[
            (&format!("lib/{ran}.bash"), script),
            (&format!("lib/{never}.bash"), script),
            ("tests/unit/starts.bats", test),
        ],
    );
    let results = ["linux", "macos"].map(|system| {
        let (run, result) = gate_on(&sample, system);
        run.expect(0, PASSES);
        let text = result.to_string();
        assert!(!text.contains(&ran) && !text.contains(&never), "{text}");
        result
    });
    let run = join(&sample, &results.each_ref());
    run.refuses(1, &["coverage"]);
    run.expect(1, "   1  lib/[secret].bash:2  no test runs line 2");
}

// GitHub runs the change's own workflow files, so a change can drop the gate and keep its name. dod
// cannot stop that from inside the run, and names each file that differs from main's (MRG-1).
#[test]
fn a_changed_workflow_is_listed_and_one_that_stays_is_not() {
    // The one that a project copies.
    let gate = include_str!("../../../standard/gate.yml");
    let join = "jobs:\n  gate:\n    steps:\n      - run: dod join results\n";
    let skips = gate.replace("    needs: check\n", "    needs: check\n    if: false\n");
    let other = "jobs:\n  gate:\n    steps:\n      - run: echo\n";
    let main = [
        (".github/workflows/gate.yml", gate),
        (".github/workflows/gone.yml", join),
        (".github/workflows/stays.yml", gate),
        (".github/workflows/readme.md", "dod check\n"),
    ];
    let change = [
        (".github/workflows/gate.yml", &*skips),
        (".github/workflows/new.yml", other),
        (".github/actions/gate/action.yml", gate),
        ("notes.md", "dod check\n"),
    ];
    let sample = Sample::beside(&main, &change);
    sample.git(&["rm", "--quiet", ".github/workflows/gone.yml"]);
    sample.commit(&[]);
    let run = run(&sample.root, &["check"], &[]);
    run.refuses(1, ALL_BUT_ASKED);
    let listed = |line: &'static str| move |l| str::strip_prefix(l, line);
    let listed = run.out.lines().filter_map(listed("  ·   the change "));
    let listed: Vec<&str> = listed.filter(|line| line.contains(".github")).collect();
    assert_eq!(
        listed,
        [
            "adds .github/actions/gate/action.yml, which runs the gate",
            "edits .github/workflows/gate.yml, which runs the gate",
            "takes out .github/workflows/gone.yml, which runs the gate",
            "adds .github/workflows/new.yml, which GitHub runs beside the gate",
        ]
    );
    for write in [
        "      write: read how it differs from main's before the merge, since GitHub runs the \
         change's own file, which can drop a step of the gate and still pass",
        "      write: read how it differs from main's before the merge, since any job there can \
         report a check by the name of the gate's",
    ] {
        run.expect(1, write);
    }
}

#[test]
fn a_join_of_nothing_named_says_how_it_is_called() {
    let sample = Sample::new(&[]);
    for args in [
        &["join"][..],
        &["join", "--json"],
        &["join", "--json", "out.json"],
        &["join", "--static", "results"],
    ] {
        let run = run(&sample.root, args, &[]);
        run.ended(2);
        assert!(
            run.out
                .contains("dod join [--json <file>] <folder or file>...")
        );
    }
}
