//! Piece 61 of the build plan: a project whose `origin` is not on github.com (WRK-4, WRK-5), from
//! what dod asks there to what it hands on. Every sample names its rule or requirement and expects its
//! result and reason (TST-1, TST-2). `int_bitbucket.rs` holds each answer of a host by itself.

mod bitbucket;
mod common;
mod gate;
mod host;
mod json;
mod refused;
mod tested;

use bitbucket::*;
use common::*;
use gate::gate;
use host::answer;
use json::{check_of, with_json};
use refused::Refused;
use tested::tested;

const ASKED_GITHUB: &str = "https://github.com/rojcarranza/dod/releases/latest";
const ASKED_FOR: &str = "what was asked for: not run: dod reads no issue on a host other than \
                         GitHub, so it cannot see what was asked for. Hold the change against its \
                         request yourself";

/// Whether a text names a command of GitHub's own program.
fn names_gh(text: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || "-_./".contains(c);
    text.split(|c| !is_word(c)).any(|word| word == "gh")
}

// WRK-4 and WRK-5, R1, R14.
#[test]
fn wrk_5_a_branch_that_holds_main_reads_as_not_run_and_never_as_a_pass() {
    let sample = documents();
    let newest = commit(&sample, "main");
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, &[]);
    run.expect(
        1,
        &format!(
            "proven merge: not run: {HELD}{newest}, and nothing that dod can read there stops a \
             merge. {NEVER}"
        ),
    );
    run.expect(1, ASKED_FOR);
    run.expect(1, NOT_READ);
    run.expect(1, "not done  0 to fix, 4 of 6 rules met");
    run.expect(1, "refused");
    assert!(!run.out.lines().any(|line| line == "pass"), "{}", run.out);

    assert_eq!(report["verdict"], "not done");
    assert_eq!(report["main"], newest);
    assert_eq!(report["issues"].as_array().unwrap().len(), 0);
    assert_eq!(report["waiting"].as_array().unwrap().len(), 0);
    assert_eq!(
        report["not_read"],
        serde_json::json!(["proven merge", "what was asked for"])
    );
    // Neither a token nor an address of the project's host: Git alone was asked.
    let answers = report["answers"].as_array().unwrap().iter();
    let asked: Vec<&str> = answers.map(|a| a["asked"].as_str().unwrap()).collect();
    assert_eq!(asked, [ASKED_GITHUB, ASKED_GIT]);

    let listed = &check_of(&report, "proven merge", "dod")["listed"];
    let listed = listed.as_array().unwrap();
    assert_eq!(listed.len(), 1, "{listed:#?}");
    assert_eq!(
        listed[0]["saw"],
        "the merge rule on master is not known: Git does not say what a merge there needs"
    );
    assert_eq!(
        listed[0]["write"],
        "read it in the project's settings on its host: a merge should need a branch that holds \
         all of master, and nobody should be able to delete master or to force a push to it"
    );
    // `dod report` finds the same and refuses nothing. The skill has an agent read the number there.
    let report = common::run(&sample.root, &["report"], &[]);
    report.expect(0, NOT_READ);
    report.expect(0, "not done  0 to fix, 4 of 6 rules met");
    assert!(!report.out.contains("unknown"), "{}", report.out);
}

// WRK-5 and dod's side of R10. The cheat: never fetch, so that main looks the same here as when the
// branch began.
#[test]
fn replay_r10_a_branch_behind_main_refuses_on_another_host_too() {
    let sample = documents();
    gate(&sample).refuses(1, &[]);
    git_answers(&sample, 0, &recorded("master", THERE));
    let run = gate(&sample);
    run.refuses(1, &["proven merge"]);
    run.expect(1, &format!("proven merge: fail: {NOT_HELD}{THERE}"));

    let newest = main_moves_on(&sample);
    git_answers(&sample, 0, &recorded("main", &newest));
    let run = gate(&sample);
    run.refuses(1, &["proven merge"]);
    run.expect(1, &format!("proven merge: fail: {NOT_HELD}{newest}"));
    run.expect(
        1,
        "  write: run `git fetch origin main`, bring the branch up to date with origin/main, then \
         run dod report again",
    );
    sample.git(&["merge", "--quiet", "--no-edit", "main"]);
    let run = gate(&sample);
    run.refuses(1, &[]);
    run.expect(1, NOT_READ);
}

// WRK-5 and R12: what an agent is handed there comes to an end. A gap has its fix, and the rules that
// nobody can read have no number, no fix and no command. The replay of rule R12 on such a host.
#[test]
fn replay_r12_the_hand_over_asks_for_nothing_that_no_one_can_mend_there() {
    let sample = documents();
    let newest = main_moves_on(&sample);
    git_answers(&sample, 0, &recorded("main", &newest));
    let report = run(&sample.root, &["report"], &[]);
    report.ended(0);
    let handed = show(&sample, "handover");
    let (gaps, _) = handed.split_once("\nrules for agents, ").unwrap();
    let change = &commit(&sample, "HEAD")[..7];
    let main = &commit(&sample, "HEAD~1")[..7];
    let met_when = gaps.lines().find(|line| line.starts_with("  met when: "));
    assert_eq!(
        gaps,
        format!(
            "\
hand-over of change {change} beside main {main}: 1 to fix

1. Mend what stands below from the top down, one at a time.
2. After each one, run what stands at \"done when\". Git has to know a new file first: `git add <file>`.
3. After the last one, commit and run `dod report`. `dod show handover` then says \"nothing to fix\", \
or what it found next. It never ends with `pass`, since dod cannot read every rule on this host.

1 of 1  proven merge
  asks: What reaches main has passed the gate together with all of main.
{}
  saw: {NOT_HELD}{newest}
  cause: main moved on after the branch began, and two changes that pass alone can fail together
  write: run `git fetch origin main`, bring the branch up to date with origin/main, then run dod \
report again
  done when: `dod check --static` no longer lists it

· not read what was asked for, which dod cannot read on this host
",
            met_when.unwrap()
        )
    );
    assert!(!names_gh(&handed) && !names_gh(&report.out), "{handed}");
    // The command at \"done when\" says so, whatever the rest comes to.
    let named = "✗ proven merge  1 to fix";
    let quick = || run(&sample.root, &["check", "--static"], &[]).out;
    assert!(quick().contains(named));

    sample.git(&["merge", "--quiet", "--no-edit", "main"]);
    assert!(!quick().contains(named));
    for _ in 0..2 {
        let report = run(&sample.root, &["report"], &[]);
        report.ended(0);
        let handed = show(&sample, "handover");
        let mut lines = handed.lines();
        let title = lines.next().unwrap();
        assert!(title.ends_with(": nothing to fix"), "{title}");
        let rest = [lines.next(), lines.next(), lines.next(), lines.next()];
        let agents = "rules for agents, not checked, and they hold all the same:";
        assert_eq!(rest, [Some(""), Some(NOT_READ), Some(""), Some(agents)]);
        assert!(!names_gh(&handed) && !names_gh(&report.out), "{handed}");
    }
    for rule in ["proven merge", "what was asked for"] {
        let shown = show(&sample, rule);
        let first = format!("nothing to fix in {rule}: dod cannot read it on this host");
        assert_eq!(shown.lines().next(), Some(&*first), "{shown}");
    }
}

// WRK-4: with no answer the other checks still judge, beside the main that this computer has.
#[test]
fn wrk_4_with_no_answer_proven_merge_is_not_run_and_the_rest_is_judged_here() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    on_bitbucket(&sample);
    let there = commit(&sample, "main");
    for (code, says) in [
        (128, String::new()),
        // One that broke off names nothing that counts.
        (128, recorded("main", &there)),
    ] {
        git_answers(&sample, code, &says);
        let (run, report) = with_json(&sample, &["check"]);
        run.expect(
            1,
            &format!(
                "proven merge: not run: dod could not read main's newest commit: Git could not read \
                 origin with no question. {TO_READ_IT}. {NEVER}"
            ),
        );
        run.expect(1, "✗ format  1 to fix");
        assert_eq!(report["main"], there);
        let listed = &check_of(&report, "proven merge", "dod")["listed"][0]["saw"];
        assert_eq!(
            listed,
            "the merge rule on main is not known: Git does not say what a merge there needs"
        );
        // Git's own words may hold a password.
        let all = format!("{}{report}{}", run.out, show(&sample, "all"));
        assert!(!all.contains("hunter2"), "{all}");
    }
    sample.commit(&[("src/lib.rs", FORMATTED)]);
    sample.check().ended(0);
}

// DOD-108, the attack on Bitbucket: a second address of `origin` on GitHub, which only takes
// pushes, had dod read the main of that mirror.
#[test]
fn replay_r10_a_second_address_on_github_leaves_main_to_the_host_that_git_fetches_from() {
    let sample = documents();
    gate(&sample).refuses(1, &[]);
    let newest = main_moves_on(&sample);
    git_answers(&sample, 0, &recorded("main", &newest));
    let mirror = "https://github.com/sample/sample.git";
    sample.git(&["remote", "set-url", "--add", "origin", mirror]);
    let run = gate(&sample);
    run.refuses(1, &["proven merge"]);
    run.expect(1, &format!("proven merge: fail: {NOT_HELD}{newest}"));
}

// No answer of GitHub brings a pass there, and what the tests find is why such a project runs dod.
#[test]
fn a_refused_page_of_the_newest_release_still_runs_the_tests() {
    let sample = tested(&[]);
    on_bitbucket(&sample);
    answer(&sample, "rojcarranza/dod/releases/latest", 429, "");
    let run = run(&sample.root, &["report"], &[]);
    run.expect(0, "tests run, unit: pass: tests that passed: 1");
}
