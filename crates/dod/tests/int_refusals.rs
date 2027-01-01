//! Piece 94 of the build plan: what dod does where GitHub refuses to answer or gives no release that it
//! can read. Issue #176: a limit that was used up ran every test and then refused.

mod common;
mod gate;
mod host;
mod json;
mod refused;
mod tested;

use common::*;
use gate::gate;
use host::answer;
use json::{check_of, with_json};
use refused::Refused;
use tested::tested;

const ISSUE_1: &str = "sample/sample/issues/1";
const DOD_RELEASE: &str = "rojcarranza/dod/releases/latest";
const BAD_CREDENTIALS: &str = include_str!("github/bad-credentials.json");
/// As GitHub's documentation of its limits gives it, with the address a computer asked from.
const LIMITED: &str = r#"{"message": "API rate limit exceeded for 203.0.113.7. (But here's the good news: Authenticated requests get a higher rate limit. Check out the documentation for more details.)"}"#;
/// What GitHub's answer about its limits says where the questions of an hour are used up. It renews at
/// 04:30:01 in UTC on Dec 31, 2026.
const LIMITS: &str =
    r#"{"resources": {"core": {"limit": 60, "used": 60, "remaining": 0, "reset": 1798691401}}}"#;

/// A limit that is used up, as GitHub answers the question for this.
fn limit(sample: &Sample, path: &str) {
    answer(sample, path, 403, LIMITED);
    answer(sample, "rate_limit", 200, LIMITS);
}

// A whole office may share one address, and GitHub counts 60 questions an hour for it. The tests take
// the longest, and no run of them passes a change whose issue nobody could read.
#[test]
fn a_limit_that_is_used_up_names_when_it_renews_and_starts_no_test() {
    let sample = tested(&[]);
    gate(&sample).expect(0, "pass");
    limit(&sample, ISSUE_1);
    let (run, report) = with_json(&sample, &["check"]);
    let used_up =
        "GitHub's limit of requests is used up for now, and renews at 2026-12-31 04:31 UTC";
    let wait = "wait until 2026-12-31 04:31 UTC";
    let waits = "the stages after the first start once GitHub answers";
    for line in [
        "format: pass: Rust files read by rustfmt: 5",
        &format!("what was asked for: not run: dod could not read issue #1: {used_up}"),
        &format!("  write: {wait}, or {SET_A_TOKEN}, then run `dod check` again"),
        &format!(
            "tests run, unit: not run: GitHub refused an answer that the verdict needs: {used_up}"
        ),
        "refused",
    ] {
        run.expect(1, line);
    }
    assert!(run.out.contains(waits), "{}", run.out);
    assert!(!run.out.contains("tests that passed"), "{}", run.out);
    // Where it was asked from is nobody's business.
    assert!(!run.out.contains("203.0.113.7"), "{}", run.out);
    // Main and the release are known all the same, and nothing was asked once GitHub refused.
    let held = sample.git(&["rev-parse", "main"]);
    run.expect(
        1,
        &format!(
            "proven merge: pass: the checked-out commit holds main's newest commit on GitHub, {}",
            held.trim()
        ),
    );
    let asked = report["answers"].as_array().unwrap();
    let asked: Vec<_> = asked.iter().map(|answer| &answer["asked"]).collect();
    assert_eq!(
        asked[2..],
        [
            "https://api.github.com/repos/sample/sample/issues/1",
            "https://api.github.com/rate_limit"
        ]
    );

    // Whoever has a token already is not told to get one.
    let run = common::run(&sample.root, &["check"], &[("GH_TOKEN", "one-token")]);
    run.expect(1, &format!("  write: {wait}, then run `dod check` again"));
}

const SET_A_TOKEN: &str = "set GH_TOKEN to a token that can read the project";

// GitHub has a limit for many questions at once too, which the hour's count says nothing of.
#[test]
fn a_limit_with_no_known_end_says_to_wait_and_starts_no_test() {
    let sample = tested(&[]);
    limit(&sample, ISSUE_1);
    for (status, limits) in [
        (200, LIMITS.replace("\"remaining\": 0", "\"remaining\": 9")),
        (404, NOT_FOUND.into()),
    ] {
        answer(&sample, "rate_limit", status, &limits);
        let run = gate(&sample);
        run.expect(1, "what was asked for: not run: dod could not read issue #1: GitHub's limit of requests is used up for now");
        run.expect(
            1,
            &format!("  write: wait some minutes, or {SET_A_TOKEN}, then run `dod check` again"),
        );
        assert!(!run.out.contains("tests that passed"), "{}", run.out);
    }
}

#[test]
fn a_token_that_github_refuses_starts_no_test() {
    let sample = tested(&[]);
    answer(&sample, ISSUE_1, 401, BAD_CREDENTIALS);
    let run = run(&sample.root, &["check"], &[("GH_TOKEN", "one-token")]);
    let why = "GitHub refused the token (401)";
    run.expect(
        1,
        &format!("what was asked for: not run: dod could not read issue #1: {why}"),
    );
    run.expect(
        1,
        &format!("  write: {SET_A_TOKEN}, then run `dod check` again"),
    );
    assert!(!run.out.contains("tests that passed"), "{}", run.out);
}

// The page of a release takes no token, so none is offered.
#[test]
fn a_refused_page_of_the_newest_release_starts_no_test() {
    let sample = tested(&[]);
    answer(&sample, DOD_RELEASE, 429, "");
    let run = gate(&sample);
    let why = "GitHub refused to answer (429)";
    run.expect(
        1,
        &format!("proven merge: not run: dod could not learn its newest release: {why}"),
    );
    run.expect(1, "  write: wait some minutes, then run dod again");
    assert!(!run.out.contains("tests that passed"), "{}", run.out);
}

// An answer that the project lacks something is no refusal, and the tests are worth their time.
#[test]
fn an_issue_that_is_not_there_or_a_host_that_fails_still_runs_the_tests() {
    let sample = tested(&[]);
    for (status, body) in [(404, NOT_FOUND), (502, "")] {
        answer(&sample, ISSUE_1, status, body);
        let run = gate(&sample);
        run.expect(1, "tests run, unit: pass: tests that passed: 1");
        run.refuses(1, &["what was asked for"]);
    }
}

// The checks of the code need no answer, so what they find is worth having.
#[test]
fn a_refusal_leaves_the_first_stage_judged() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    limit(&sample, ISSUE_1);
    let refused = "format: fail: rustfmt would change or cannot read the code";
    gate(&sample).expect(1, refused);
    sample.check().expect(1, refused);
    sample.commit(&[("src/lib.rs", FORMATTED)]);
    let (_, report) = with_json(&sample, &["check"]);
    assert_eq!(check_of(&report, "format", "rustfmt")["result"], "pass");
}

// Whoever goes on asking past a limit may be shut out for longer.
#[test]
fn no_further_issue_is_asked_for_once_github_refused_one() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    sample.commit_as("more\n\nRefs #2", &[("more.md", "More words.\n")]);
    limit(&sample, ISSUE_1);
    let (_, report) = with_json(&sample, &["check"]);
    let asked = report["answers"].as_array().unwrap();
    let asked: Vec<_> = asked.iter().map(|answer| &answer["asked"]).collect();
    assert_eq!(
        asked[2..],
        [
            "https://api.github.com/repos/sample/sample/issues/1",
            "https://api.github.com/rate_limit"
        ]
    );
}

#[test]
fn r1_a_release_that_cannot_be_read_is_not_taken_for_none() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let nightly = "https://github.com/rojcarranza/dod/releases/tag/nightly";
    for (status, page, why) in [
        (404, "", "GitHub refused to answer (404)"),
        (
            200,
            "https://github.com/login",
            "GitHub's answer cannot be read",
        ),
        (
            200,
            "https://github.com/rojcarranza/dod/releases/new",
            "GitHub's answer cannot be read",
        ),
        (200, nightly, "it names no version"),
    ] {
        answer(&sample, DOD_RELEASE, status, page);
        let run = gate(&sample);
        run.expect(
            1,
            &format!("proven merge: not run: dod could not learn its newest release: {why}"),
        );
        run.refuses(1, &["proven merge", "what was asked for"]);
    }
}
