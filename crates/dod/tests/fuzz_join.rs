//! Raw bytes where `dod join` reads what comes from outside the project: the result file of
//! another computer, and an answer of GitHub. They end in a refusal and never in a crash (SET-7,
//! R11). A result that is almost right is a sample of `e2e_join.rs`.

mod project;

use std::process::Command;

use project::Project;

/// What `dod join` asks GitHub, as the stand-ins for curl and git name it, with answers that it can
/// read. The branch is asked about since the rules lack something.
const ANSWERS: [(&str, &str, &str); 4] = [
    (
        "rojcarranza_dod_releases_latest",
        "200",
        "https://github.com/rojcarranza/dod/releases",
    ),
    ("ls-remote", "0", include_str!("github/ls-remote.txt")),
    (
        "sample_sample_branches_main",
        "200",
        include_str!("github/branch.json"),
    ),
    (
        "sample_sample_rules_branches_main",
        "200",
        include_str!("github/rules-no-check.json"),
    ),
];

#[test]
fn r11_raw_bytes_from_outside_refuse_and_never_stop_dod() {
    let project = Project::new("outside", "AGENTS.md", "# Sample\n");
    let origin = "https://github.com/sample/sample.git";
    let git = Command::new("git")
        .current_dir(&project.root)
        .args(["remote", "add", "origin", origin])
        .status();
    assert!(git.unwrap().success());
    std::fs::remove_file(project.beside.join("offline")).unwrap();
    let result = project.beside.join("result.json");
    let answer = |name: &str, status: &str, body: &[u8]| {
        let answer = [status.as_bytes(), b"\n", body].concat();
        std::fs::write(project.beside.join(name), answer).unwrap();
    };
    bolero::check!().for_each(|bytes: &[u8]| {
        std::fs::write(&result, bytes).unwrap();
        // An answer that dod cannot read ends its questions, so each input stands in for one.
        for (name, status, body) in ANSWERS {
            answer(name, status, body.as_bytes());
        }
        let (name, status, _) = ANSWERS[bytes.len() % ANSWERS.len()];
        answer(name, status, bytes);
        let out = project.dod(&["join", result.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
    });
}
