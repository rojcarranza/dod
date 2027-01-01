//! Piece 61 of the build plan: what dod makes of each answer that Git gives of a project whose `origin`
//! is not on github.com (WRK-4, WRK-5). Every sample names its rule or requirement and expects its
//! result and reason (TST-1, TST-2), and the cheats are the easiest ways found to have another commit
//! taken for main, or a rule that nobody read for a pass (TST-3). The last one is how a token reaches Git
//! for a private project on GitHub.

mod asks;
mod bitbucket;
mod common;
mod dated;
mod gate;
mod json;
mod models;
mod path;
mod refused;
mod scripts;
mod shell_tools;
mod under;
mod window;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};

use bitbucket::*;
use common::*;
use dated::{AHEAD, PAST, dated};
use gate::gate;
use json::{check_of, with_json};
use path::{on_path, only_git};
use refused::Refused;
use scripts::scripts_beside;
use under::under;
use window::Window;

const UNKNOWN: &str = "· unknown  dod could not tell whether the branch holds main's newest commit: dod \
                       show proven merge";

// R1: an answer that does not name the default branch and its commit is none.
#[test]
fn r1_an_answer_of_git_that_names_no_main_is_not_run() {
    let sample = documents();
    let newest = commit(&sample, "main");
    let whole = recorded("main", &newest);
    let (branch, head) = whole.split_once('\n').unwrap();
    let pushed = format!("ref: refs/heads/x\trefs/heads/x/HEAD\n{newest}\trefs/heads/x/HEAD\n");
    for (says, what) in [
        ("", "a project with no commit"),
        // A server of an old Git, and one whose HEAD is at a commit.
        (head, "no name of a branch"),
        (branch, "no commit"),
        (&pushed, "a pushed branch alone"),
        (&whole.replace(&newest, "--all"), "no name of a commit"),
        (&whole.replace(&newest, &newest[..12]), "a short name"),
        (&whole.replace("heads/main", "heads/"), "an empty name"),
        (&whole.replace("heads/main", "tags/main"), "no branch"),
    ] {
        git_answers(&sample, 0, says);
        let run = gate(&sample);
        run.refuses(1, &[]);
        let line = format!(
            "proven merge: not run: dod could not read main's newest commit: Git's answer names no \
             default branch with a commit. To mend that, run `{ASKED_GIT}` and see that the host \
             names a default branch, then run dod again. {NEVER}"
        );
        assert!(run.out.lines().any(|l| l == line), "{what}: {}", run.out);
    }
}

// WRK-4 and R1: with no answer, whoever reads the report learns that nobody knows whether the branch
// holds main, and an agent is handed the gaps it can mend and no more.
#[test]
fn wrk_4_each_view_says_that_main_is_not_known_and_an_agent_is_asked_nothing_about_it() {
    let sample = Sample::package(&[("src/lib.rs", UNFORMATTED)]);
    on_bitbucket(&sample);
    git_answers(&sample, 128, "");
    let run = gate(&sample);
    run.expect(1, UNKNOWN);
    let shown = show(&sample, "proven merge");
    let first = "nothing to fix in proven merge, and dod could not tell whether the branch holds \
                 main's newest commit";
    assert_eq!(shown.lines().next(), Some(first), "{shown}");
    let handed = show(&sample, "handover");
    assert!(handed.contains("1 of 2  format"), "{handed}");
    assert!(!handed.contains("unknown"), "{handed}");
    let merge = "- ➖ **Merge:** dod could not tell whether the branch holds main's newest commit";
    let comment = show(&sample, "comment");
    assert!(comment.lines().any(|line| line == merge), "{comment}");
    sample.commit(&[("src/lib.rs", FORMATTED)]);
    sample.check().expect(0, UNKNOWN);
}

// The cheats: whoever can push may push a branch that Git's pattern finds too, or one that is named
// main where the default branch has another name.
#[test]
fn r1_only_the_hosts_own_head_is_main() {
    let sample = documents();
    let newest = main_moves_on(&sample);
    let old = commit(&sample, "HEAD~1");
    sample.git(&["update-ref", "refs/remotes/origin/main", &old]);
    let whole = recorded("line/2.x", &newest);
    for says in [
        format!("{whole}ref: refs/heads/main\trefs/heads/x/HEAD\n{old}\trefs/heads/x/HEAD\n"),
        format!("ref: refs/heads/main\trefs/heads/x/HEAD\n{old}\trefs/heads/x/HEAD\n{whole}"),
    ] {
        git_answers(&sample, 0, &says);
        let run = gate(&sample);
        run.expect(1, &format!("proven merge: fail: {NOT_HELD}{newest}"));
        assert!(
            run.out.contains("with origin/line/2.x, then"),
            "{}",
            run.out
        );
    }
}

// WRK-4: which projects are on another host. An address may hold a password, and none is quoted.
#[test]
fn wrk_4_each_address_off_github_is_read_with_plain_git() {
    let sample = documents();
    for origin in [
        "https://someone:hunter2@example.com/github.com/sample.git",
        "https://github.com.example.com/sample/sample.git",
        "git@bitbucket.org:sample/sample.git",
        "ssh://git@bitbucket.example.com:7999/pro/sample.git",
        "/srv/git/sample.git",
    ] {
        sample.git(&["remote", "set-url", "origin", origin]);
        let (run, report) = with_json(&sample, &["check"]);
        run.expect(1, NOT_READ);
        assert!(!run.out.contains("hunter2"), "{}", run.out);
        assert_eq!(report["answers"][1]["asked"], ASKED_GIT, "{origin}");
    }
    // Git's settings may spell out a short name of GitHub.
    sample.git(&["config", "url.https://github.com/.insteadOf", "hub:"]);
    sample.git(&["remote", "set-url", "origin", "hub:sample/sample.git"]);
    gate(&sample).refuses(1, &["what was asked for"]);
}

// R1: a history that is cut short, and a dod that cannot learn its newest release, say so there too.
#[test]
fn r1_what_else_keeps_main_from_being_known_is_said_there() {
    let sample = documents();
    std::fs::write(github(&sample.root).join("offline"), "").unwrap();
    let run = gate(&sample);
    run.refuses(1, &[]);
    let newest = commit(&sample, "main");
    run.expect(
        1,
        &format!(
            "proven merge: not run: {HELD}{newest}, and dod could not learn its newest release: \
             GitHub gave no answer: its name cannot be looked up (curl 6). {NEVER}"
        ),
    );
    std::fs::remove_file(github(&sample.root).join("offline")).unwrap();

    std::fs::write(sample.root.join(".git/shallow"), commit(&sample, "HEAD")).unwrap();
    git_answers(&sample, 0, &recorded("main", &newest));
    gate(&sample).expect(
        1,
        &format!(
            "proven merge: not run: the history here is cut short, so main's newest commit may be \
             missing from it alone. To mend that, run `git fetch --unshallow origin`, then run dod \
             report again. {NEVER}"
        ),
    );
}

/// A function that nothing calls, with clippy's word on it silenced under a mark.
fn silenced(name: &str, mark: &str) -> String {
    format!("// dod: {mark}\n#[allow(dead_code)]\nfn {name}() {{}}\n\n")
}

// WRK-5 and R15: a mark may name an issue key there. The cheats: words that only look like a key, and
// a key on GitHub, which has no such issue.
#[test]
fn r15_a_mark_may_name_an_issue_key_there_and_none_on_github() {
    let marks = [
        ("key", "ABC-123 until 2061-07-01"),
        ("number", "#7 until 2061-07-01"),
        ("no_number", "ABC until 2061-07-01"),
        ("small", "abc-123 until 2061-07-01"),
        ("nothing", "until 2061-07-01"),
    ];
    let code: String = marks
        .iter()
        .map(|(name, mark)| silenced(name, mark))
        .collect();
    let sample = dated(AHEAD, &[], &[("src/lib.rs", &code)]);
    let first = |issue: &str, refused: &[&str], listed: &[&str]| {
        let (run, report) = with_json(&sample, &["check", "--static"]);
        run.ended(1);
        let mut expected = vec![format!(
            "fail: silenced checks that do not hold: {}",
            refused.len()
        )];
        expected.extend(
            refused
                .iter()
                .map(|at| format!("src/lib.rs:{at} names no issue")),
        );
        expected.push(format!(
            "write: `// dod: {issue} until 2061-12-13` on the line right above it, with the issue \
             that ends it and no later date"
        ));
        expected.extend(
            listed
                .iter()
                .map(|l| format!("listed: src/lib.rs:{l} until 2061-07-01")),
        );
        assert_eq!(under(&report, "exceptions"), expected);
    };
    let what = "`#[allow(dead_code)]` on fn";
    let at = |line: usize, name: &str| format!("{line} {what} {name}");
    let (key, number) = (at(2, "key"), at(6, "number"));
    let rest = [at(10, "no_number"), at(14, "small"), at(18, "nothing")];
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let numbered = format!("{number}: #7");
    first("#123", &[&[&*key], &rest[..]].concat(), &[&numbered]);
    on_bitbucket(&sample);
    first("ABC-123", &rest, &[&format!("{key}: ABC-123"), &numbered]);

    // The end date counts beside main, as on GitHub, whatever the day of the run is.
    let held = dated(
        PAST,
        &[],
        &[("src/lib.rs", &silenced("key", "ABC-123 until 2021-07-01"))],
    );
    on_bitbucket(&held);
    let (_, report) = with_json(&held, &["check", "--static"]);
    assert_eq!(
        under(&report, "exceptions"),
        [
            "pass: silenced checks: 1",
            &format!("listed: src/lib.rs:{key}: ABC-123 until 2021-07-01"),
        ]
    );
}

// RPT-5: a comment made of such a report tells what was not read, and blames no other system.
#[test]
fn wrk_5_the_comment_says_what_dod_cannot_read_there() {
    let sample = documents();
    gate(&sample).ended(1);
    let comment = show(&sample, "comment");
    for line in [
        "### ⏳ Not finished: dod cannot read every rule on this host",
        "Nothing to fix so far. dod cannot read proven merge and what was asked for on this host.",
        "**Next step:** review the change, and see for yourself what dod could not read.",
        "- ➖ **Request:** dod cannot read it on this host",
        "- ➖ **Merge:** holds all of main, and dod cannot read the rest on this host",
    ] {
        assert!(comment.lines().any(|l| l == line), "no {line} in {comment}");
    }
    let newest = main_moves_on(&sample);
    git_answers(&sample, 0, &recorded("main", &newest));
    gate(&sample).ended(1);
    let comment = show(&sample, "comment");
    for line in [
        "Main moved on after this branch began.",
        "**Next step:** fix it, and run `dod report` again. For a coding agent: `dod show handover`.",
        "- ❌ **Merge:** lacks the newest main, and ran on ",
    ] {
        assert!(
            comment.lines().any(|l| l.starts_with(line)),
            "no {line} in {comment}"
        );
    }
}

// WRK-5: every other rule is judged as on GitHub, and a layer that waits for the merge has no run to
// be read there. Nothing runs a workflow file either, so none is listed.
#[test]
fn wrk_5_the_tests_run_there_and_a_layer_after_the_merge_has_to_move_into_the_gate() {
    let sample = scripts_beside(
        &[],
        &[
            ("README.md", "# Trim\n"),
            (".github/workflows/gate.yml", "run: dod check\n"),
        ],
    );
    on_bitbucket(&sample);
    let (run, report) = with_json(&sample, &["check"]);
    run.refuses(1, &["tests run"]);
    run.expect(
        1,
        "  saw: dod could not read main's run of models.yml: dod reads such a run on GitHub alone, \
         and this project is on another host",
    );
    run.expect(
        1,
        "  write: write `gate` for the model layer in the column Runs, then run `dod check` again",
    );
    run.expect(1, NOT_READ);
    let listed = &check_of(&report, "proven merge", "dod")["listed"];
    assert_eq!(listed.as_array().unwrap().len(), 1, "{listed:#}");
}

// WRK-5: the list on a terminal names what the host keeps from being read, and offers no step on it.
#[test]
fn wrk_5_the_list_on_a_terminal_offers_nothing_for_what_dod_cannot_read() {
    let sample = documents();
    let newest = main_moves_on(&sample);
    git_answers(&sample, 0, &recorded("main", &newest));
    let open = |args: &[&str]| {
        let mut dod = dod(&sample.root, args);
        dod.env("TERM", "xterm-256color").env_remove("NO_COLOR");
        Window::open(dod, 100, 30)
    };
    let mut window = open(&["check"]);
    let shown = window.until("q quits");
    assert!(
        shown.contains("1 to fix") && shown.contains(">  1  proven merge"),
        "{shown}"
    );
    window.press("q");
    let (code, left) = window.end();
    assert_eq!(code, 1);
    let line = "· not read what was asked for, which dod cannot read on this host";
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(words(&left).contains(line), "{left}");

    sample.git(&["merge", "--quiet", "--no-edit", "main"]);
    run(&sample.root, &["report"], &[]).ended(0);
    let mut window = open(&["show"]);
    window.becomes(&format!(
        "dod  not done, 4 of 6 rules met, 5 noted\n\nnothing to fix\n{NOT_READ}{}q quits",
        "\n".repeat(26)
    ));
    window.press("q");
    assert_eq!(window.end().0, 0);

    git_answers(&sample, 128, "");
    run(&sample.root, &["report"], &[]).ended(0);
    let mut window = open(&["show"]);
    let shown = window.until("q quits");
    assert!(words(&shown).contains(&words(UNKNOWN)), "{shown}");
}

// RUN-3: every run on one commit reaches the same lines of dod. The line that names the check that
// runs (docs/ARCHITECTURE.md) is drawn again only while a check goes on, and a fast computer ends
// before that. So Git answers here only once the window has counted a second.
#[test]
fn the_line_that_names_the_check_that_runs_counts_the_seconds() {
    let sample = documents();
    let hold = github(&sample.root).join("hold");
    std::fs::write(&hold, "").unwrap();
    let mut dod = dod(&sample.root, &["check"]);
    dod.env("TERM", "xterm-256color").env_remove("NO_COLOR");
    let mut window = Window::open(dod, 100, 30);
    window.wait("checking proven merge with a later second", |shown| {
        let line = shown.strip_prefix("checking proven merge with ");
        let since = line.and_then(|line| line.split_once(", "));
        since.is_some_and(|(_, since)| since.ends_with(" s") && since != "0 s")
    });
    std::fs::remove_file(hold).unwrap();
    let shown = window.until("q quits");
    assert!(!shown.contains("checking"), "{shown}");
    window.press("q");
    let (code, left) = window.end();
    assert_eq!(code, 1);
    assert!(!left.contains("checking"), "{left}");
}

// WRK-4, with Git itself: it reads a project from a folder, and a branch pushed as `x/HEAD` is not
// taken for its main.
#[test]
fn wrk_4_git_itself_names_main() {
    let there = Sample::new(&[]);
    there.git(&["branch", "x/HEAD", "main"]);
    there.git(&["switch", "--quiet", "-c", "line/2.x"]);
    there.commit(&[("more.md", "More words.\n")]);
    let newest = commit(&there, "line/2.x");
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let address = there.root.to_str().unwrap();
    sample.git(&["remote", "set-url", "origin", address]);
    let run = gate(&sample);
    run.expect(1, &format!("proven merge: fail: {NOT_HELD}{newest}"));
    sample.git(&["fetch", "--quiet", "origin", "line/2.x"]);
    sample.git(&[
        "merge",
        "--quiet",
        "--no-edit",
        "--allow-unrelated-histories",
        "-X",
        "theirs",
        "FETCH_HEAD",
    ]);
    let (run, report) = with_json(&sample, &["report"]);
    run.expect(0, NOT_READ);
    assert_eq!(report["main"], newest);
    // Curl asks GitHub alone, for dod's own releases.
    let path = only_git();
    let env = [("PATH", path.root.to_str().unwrap())];
    common::run(&sample.root, &["check"], &env).expect(
        1,
        &format!(
            "proven merge: not run: {HELD}{newest}, and dod could not learn its newest release: \
             curl is not on the search path. {NEVER}"
        ),
    );
}

/// dod on a terminal, with programs that would each ask for a sign-in and leave a file where one is
/// started. It gives back what the terminal showed, once dod is gone, and the file.
fn on_a_terminal(sample: &Sample) -> (String, std::path::PathBuf) {
    let folder = github(&sample.root);
    let asked = folder.join("was-asked");
    let ask = folder.join("ask");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >>'{}'\necho hunter2\n",
        asked.display()
    );
    sample.write("ask", &script);
    std::fs::rename(sample.root.join("ask"), &ask).unwrap();
    let ask = ask.to_str().unwrap();
    sample.git(&["config", "core.askPass", ask]);
    let mut dod = dod(&sample.root, &["check"]);
    dod.env("TERM", "dumb")
        .env("GIT_ASKPASS", ask)
        .env("SSH_ASKPASS", ask)
        .env("SSH_ASKPASS_REQUIRE", "force")
        .env("DISPLAY", ":0")
        .env("WSLENV", "EARLIER/p")
        .env_remove("GIT_TERMINAL_PROMPT")
        // Whoever runs the tests may keep a sign-in, or have another program ask.
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null");
    let mut window = Window::open(dod, 200, 50);
    let (code, _) = window.end();
    assert_eq!(code, 1, "{}", window.raw);
    (window.raw.clone(), asked)
}

const NO_SIGN_IN: &str = "Git could not read origin with no question";

/// `someone:hunter2`, as Git sends it.
const SIGN_IN: &str = "c29tZW9uZTpodW50ZXIy";

/// The address of a host that names this commit as main's newest to whoever signs in, and nothing to
/// anybody else.
fn a_host_that_wants_a_sign_in(newest: &str) -> String {
    let packet = |line: &str| format!("{:04x}{line}", line.len() + 4);
    let refs = format!(
        "{}0000{}{}0000",
        packet("# service=git-upload-pack\n"),
        packet(&format!("{newest} HEAD\0symref=HEAD:refs/heads/main\n")),
        packet(&format!("{newest} refs/heads/main\n")),
    );
    let host = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/sample/sample.git", host.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in host.incoming() {
            let mut stream = stream.unwrap();
            let mut head = Vec::new();
            let mut some = [0; 1024];
            while !head.windows(4).any(|end| end == b"\r\n\r\n") {
                match stream.read(&mut some) {
                    Ok(count @ 1..) => head.extend_from_slice(&some[..count]),
                    _ => break,
                }
            }
            let head = String::from_utf8_lossy(&head);
            let signs_in = format!("Authorization: Basic {SIGN_IN}\r\n");
            let (says, body) = match head.contains(&signs_in) {
                true => (
                    "200 OK\r\nContent-Type: application/x-git-upload-pack-advertisement",
                    &*refs,
                ),
                false => (
                    "401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"host\"",
                    "",
                ),
            };
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 {says}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            stream.write_all(answer.as_bytes()).ok();
        }
    });
    address
}

// WRK-4: no prompt. A host that asks for a sign-in gets none, and neither does the terminal, nor any
// program that Git or SSH would have ask in a window.
#[test]
fn wrk_4_a_host_that_wants_a_sign_in_has_nobody_asked() {
    let address = a_host_that_wants_a_sign_in(THERE);
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    sample.git(&["remote", "set-url", "origin", &address]);
    let (shown, asked) = on_a_terminal(&sample);
    assert!(show(&sample, "proven merge").contains(NO_SIGN_IN));
    for word in ["Username", "Password"] {
        assert!(!shown.contains(word), "{shown}");
    }
    assert!(!asked.exists(), "{:?}", std::fs::read_to_string(asked));
}

// WRK-4 and decision 0013: with the user's own Git sign-in, and no prompt. The helper does as Git
// Credential Manager: it gives what is saved only where there is a display, and with nothing saved it
// opens a window, unless it is told not to. On Windows `WSLENV` alone tells it, and what stood there
// has to stay.
#[test]
fn wrk_4_a_saved_sign_in_is_used_and_a_helper_asks_nobody_for_another() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let newest = commit(&sample, "main");
    let address = a_host_that_wants_a_sign_in(&newest);
    sample.git(&["remote", "set-url", "origin", &address]);
    let folder = github(&sample.root);
    let helper = folder.join("helper");
    let script = "#!/bin/sh\n\
                  [ \"$1\" = get ] || exit 0\n\
                  cd \"$(dirname \"$0\")\" || exit 1\n\
                  setting=$(git config --get credential.interactive)\n\
                  echo \"${GCM_INTERACTIVE:-} $setting $WSLENV\" >helper-saw\n\
                  if [ -n \"${DISPLAY:-}\" ] && [ -f saved ]; then cat saved\n\
                  elif [ \"${GCM_INTERACTIVE:-}\" != false ]; then echo window >>was-asked\n\
                  fi\n";
    sample.write("helper", script);
    std::fs::rename(sample.root.join("helper"), &helper).unwrap();
    sample.git(&["config", "credential.helper", helper.to_str().unwrap()]);
    let saved = format!("username=someone\npassword={}\n", "hunter2");
    for (is_saved, says) in [(false, NO_SIGN_IN), (true, &*format!("{HELD}{newest}"))] {
        if is_saved {
            std::fs::write(folder.join("saved"), &saved).unwrap();
        }
        let (shown, asked) = on_a_terminal(&sample);
        let merge = show(&sample, "proven merge");
        assert!(merge.contains(says), "{merge}");
        assert!(!format!("{shown}{merge}").contains("hunter2"), "{shown}");
        assert!(!asked.exists(), "{:?}", std::fs::read_to_string(asked));
        let saw = std::fs::read_to_string(folder.join("helper-saw")).unwrap();
        assert_eq!(
            saw,
            "false false EARLIER/p:GCM_INTERACTIVE:GIT_TERMINAL_PROMPT\n"
        );
    }
}

// WRK-4: no prompt. SSH opens the terminal by itself to ask for a passphrase, whatever its input is.
#[test]
fn wrk_4_ssh_finds_no_terminal_to_ask_on() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let folder = github(&sample.root);
    let ssh = folder.join("ssh");
    // As OpenSSH does: the program where that is forced, and else the terminal. One before 8.4 knows
    // no such order, and starts the program where there is a display and no terminal.
    let script = "#!/bin/sh\n\
                  [ \"${SSH_ASKPASS_REQUIRE:-}\" != force ] || \"$SSH_ASKPASS\" passphrase\n\
                  { echo 'Enter passphrase: ' >/dev/tty; } 2>/dev/null ||\n\
                  [ -z \"${DISPLAY:-}\" ] || \"${SSH_ASKPASS:-ssh-askpass}\" passphrase\n\
                  echo ran >\"$(dirname \"$0\")/ssh-ran\"\n\
                  exit 255\n";
    sample.write("ssh", script);
    std::fs::rename(sample.root.join("ssh"), &ssh).unwrap();
    sample.git(&["config", "core.sshCommand", ssh.to_str().unwrap()]);
    let address = "git@bitbucket.org:sample/sample.git";
    sample.git(&["remote", "set-url", "origin", address]);
    let (shown, asked) = on_a_terminal(&sample);
    assert!(folder.join("ssh-ran").exists(), "{shown}");
    assert!(show(&sample, "proven merge").contains(NO_SIGN_IN));
    assert!(!shown.contains("passphrase"), "{shown}");
    assert!(!asked.exists(), "{:?}", std::fs::read_to_string(asked));
}

// WRK-4 and R12: a host that never answers holds nobody up for ever.
#[test]
fn wrk_4_a_host_that_never_answers_is_given_up_on() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let ssh = github(&sample.root).join("ssh");
    let sleep = on_path("sleep");
    let script = format!(
        "#!/bin/sh\necho $$ >\"$(dirname \"$0\")/ssh-is\"\nexec '{}' 3600\n",
        sleep.display()
    );
    sample.write("ssh", &script);
    std::fs::rename(sample.root.join("ssh"), &ssh).unwrap();
    sample.git(&["config", "core.sshCommand", ssh.to_str().unwrap()]);
    let address = "git@bitbucket.org:sample/sample.git";
    sample.git(&["remote", "set-url", "origin", address]);
    gate(&sample).expect(
        1,
        &format!(
            "proven merge: not run: dod could not read main's newest commit: origin gave no answer \
             in 20 seconds. {TO_READ_IT}. {NEVER}"
        ),
    );
    // Nothing that dod started is left behind.
    let id = std::fs::read_to_string(github(&sample.root).join("ssh-is")).unwrap();
    let id: i32 = id.trim().parse().unwrap();
    let id = rustix::process::Pid::from_raw(id).unwrap();
    assert!(rustix::process::test_kill_process(id).is_err());
}

fn git_arguments(sample: &Sample) -> Vec<String> {
    let arguments = github(&sample.root).join("git-arguments");
    let arguments = std::fs::read_to_string(arguments).unwrap();
    arguments.lines().map(String::from).collect()
}

// GitHub shows a private project's main to nobody without a sign-in. Git itself reads here what dod
// told it.
#[test]
fn a_token_reaches_git_by_its_name_and_never_as_an_argument() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    gate(&sample).refuses(1, &["what was asked for"]);
    let none = git_arguments(&sample);
    assert!(
        !none.iter().any(|one| one.contains("credential.https")),
        "{none:?}"
    );
    for name in ["GITHUB_TOKEN", "GH_TOKEN"] {
        common::run(&sample.root, &["check"], &[(name, "one-token")])
            .refuses(1, &["what was asked for"]);
        let arguments = git_arguments(&sample);
        assert!(
            !arguments.iter().any(|one| one.contains("one-token")),
            "{arguments:?}"
        );
        let helper = arguments
            .iter()
            .rfind(|one| one.contains("helper=!"))
            .unwrap();
        for (host, signs_in) in [("github.com", true), ("example.com", false)] {
            let mut git = Command::new("git");
            git.args(["-c", helper, "credential", "fill"])
                .current_dir("/")
                .env(name, "one-token")
                .env("GIT_TERMINAL_PROMPT", "0")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env_remove("GIT_ASKPASS")
                .env_remove("SSH_ASKPASS")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped());
            let mut git = git.spawn().unwrap();
            let asked = format!("protocol=https\nhost={host}\n\n");
            git.stdin
                .take()
                .unwrap()
                .write_all(asked.as_bytes())
                .unwrap();
            let out = git.wait_with_output().unwrap();
            let says = String::from_utf8(out.stdout).unwrap();
            let both = says.contains("username=x-access-token\npassword=one-token\n");
            assert_eq!(both, signs_in, "{host}: {says}");
        }
    }
}
