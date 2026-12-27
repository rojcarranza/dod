//! Raw bytes where `dod join` reads what comes from outside the project: the result file of
//! another computer, and an answer of GitHub. They end in a refusal and never in a crash (SET-7,
//! R11). A result that is almost right is a sample of `e2e_join.rs`.

mod project;

use std::process::Command;

use project::Project;

/// What `dod join` asks GitHub, as the stand-in for curl names it, with answers that it can read.
const ANSWERS: [(&str, &str); 4] = [
    ("rojcarranza_dod_releases", "[]"),
    ("sample_sample", include_str!("github/project.json")),
    (
        "sample_sample_branches_main",
        include_str!("github/branch.json"),
    ),
    (
        "sample_sample_rules_branches_main",
        include_str!("github/rules.json"),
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
    let answer = |name: &str, body: &[u8]| {
        std::fs::write(project.beside.join(name), [b"200\n", body].concat()).unwrap();
    };
    bolero::check!().for_each(|bytes: &[u8]| {
        std::fs::write(&result, bytes).unwrap();
        // An answer that dod cannot read ends its questions, so each input stands in for one.
        for (name, body) in ANSWERS {
            answer(name, body.as_bytes());
        }
        answer(ANSWERS[bytes.len() % ANSWERS.len()].0, bytes);
        let out = project.dod(&["join", result.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
    });
}
