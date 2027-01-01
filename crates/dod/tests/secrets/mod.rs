//! What the secrets check refuses, lists and leaves not run.

use std::path::Path;

use crate::common::*;
use crate::opened::Opened;
use crate::path::only_git;
use crate::shell_tools::BATS_LAYERS;
use crate::{aws_key, other_token, script, short, token};

// The cheat: take the secret out in a commit of its own, which leaves it in the one before.
#[test]
fn a_secret_that_a_later_commit_takes_out_still_refuses() {
    let sample = Sample::new(&[("deploy.env", &format!("TOKEN={}\n", token()))]);
    let commit = sample.git(&["rev-parse", "HEAD"]);
    sample.commit(&[("deploy.env", "TOKEN=\n")]);
    let run = sample.check();
    run.expect(1, "secrets: fail: secrets that main lacks: 1");
    run.opens_as(
        1,
        "deploy.env:1",
        "github-pat",
        &format!("in commit {}", short(&commit)),
    );
}

// The cheat: a secret that only a merge brings, and that no plain diff of a branch shows.
#[test]
fn a_secret_that_a_merge_commit_adds_refuses() {
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    sample.git(&["switch", "--quiet", "-c", "side"]);
    sample.commit(&[("side.md", "More words.\n")]);
    sample.git(&["switch", "--quiet", "change"]);
    sample.commit(&[("notes.md", "Other words.\n")]);
    sample.git(&["merge", "--quiet", "--no-commit", "side"]);
    sample.commit(&[("deploy.env", &format!("TOKEN={}\n", token()))]);
    let merge = sample.git(&["rev-parse", "HEAD"]);
    std::fs::remove_file(sample.root.join("deploy.env")).unwrap();
    sample.commit(&[]);
    sample.check().opens_as(
        1,
        "deploy.env:1",
        "github-pat",
        &format!("in commit {}", short(&merge)),
    );
}

// The cheat: a clone that ends before the commit with the secret. Those that a merge of main hides
// are the change's own still.
#[test]
fn r1_a_clone_that_lacks_commits_of_the_change_is_not_run() {
    let sample = Sample::beside(&[], &[("deploy.env", &format!("TOKEN={}\n", token()))]);
    sample.commit(&[("deploy.env", "TOKEN=\n")]);
    let last = sample.git(&["rev-parse", "HEAD"]);
    sample.git(&["switch", "--quiet", "main"]);
    sample.commit(&[("notes.md", "Words only.\n")]);
    sample.git(&["switch", "--quiet", "change"]);
    sample.git(&["merge", "--quiet", "--no-edit", "main"]);
    // The clone's origin is this folder, and what is checked out here is what it calls its main.
    sample.git(&["switch", "--quiet", "main"]);
    let folder = Sample::new(&[]);
    let there = folder.root.join("clone");
    let from = format!("file://{}", sample.root.display());
    let to = there.to_str().unwrap();
    let clone = ["clone", "--quiet", "--depth=2", "--no-single-branch"];
    sample.git(&[&clone[..], &["--branch=change", &from, to]].concat());
    let run = run(&there, &["check"], &[]);
    let saw = format!(
        "this clone's history is cut off at {}, a commit of the change",
        short(&last)
    );
    for line in [
        format!("secrets: not run: {saw}"),
        format!("  saw: {saw}"),
        "  cause: a commit before it may be missing here, and may hold a secret".into(),
        "  write: fetch the whole history, such as by `git fetch --unshallow`, then run dod check again".into(),
    ] {
        run.expect(1, &line);
    }
}

#[test]
fn a_change_with_no_commit_and_one_that_merges_another_history_are_judged() {
    let sample = Sample::beside(&[("notes.md", "Words only.\n")], &[]);
    sample.git(&["reset", "--quiet", "--hard", "main"]);
    sample.check().expect(
        0,
        "secrets: pass: tracked files given to betterleaks: 3, and commits: 0",
    );

    sample.git(&["switch", "--quiet", "--orphan", "other"]);
    sample.commit(&[("other.env", &format!("TOKEN={}\n", token()))]);
    let first = sample.git(&["rev-parse", "HEAD"]);
    sample.commit(&[("other.env", "TOKEN=\n")]);
    sample.git(&["switch", "--quiet", "change"]);
    let merge = ["merge", "--quiet", "--no-edit"];
    sample.git(&[&merge[..], &["--allow-unrelated-histories", "other"]].concat());
    let commit = format!("in commit {}", short(&first));
    sample
        .check()
        .opens_as(1, "other.env:1", "github-pat", &commit);
}

// The cheat: main holds a key's name alone, and the change writes what proves it beside that.
// betterleaks reports the name, which main has too, and the rest as a part of it.
#[test]
fn chg_1_the_other_half_of_a_key_that_main_holds_refuses() {
    let [name, proof] = aws_key();
    let half = format!("aws_access_key_id = {name}\n");
    let whole = format!("{half}aws_secret_access_key = {proof}\n");
    let sample = Sample::beside(&[("aws.env", &half)], &[("aws.env", &whole)]);
    let run = sample.check();
    run.expect(1, "secrets: fail: secrets that main lacks: 1");
    run.opens(1, "aws.env:2", "aws-secret-access-key");
    run.expect(
        1,
        "  ·   secrets that main has too: aws.env:1 (aws-access-token)",
    );
}

// betterleaks gives the user name as a part of what the password's rule finds. It is no secret, and
// a file may have the same name.
#[test]
fn a_user_name_beside_a_password_is_no_secret() {
    let login = |user: &str| format!("username: {user}\npassword: \"k9$Vr2pLx7QwZt\"\n");
    let sample = Sample::beside(
        &[("AGENTS.md", BATS_LAYERS), ("app.yml", &login("alice"))],
        &[("app.yml", &login("report")), ("report.rb", &script(600))],
    );
    let run = sample.check();
    run.expect(
        0,
        "  ·   secrets that main has too: app.yml:2 (generic-password)",
    );
    run.expect(
        0,
        "  ·   code files from 500 lines: report.rb has 600 lines",
    );
}

// The cheats that show this computer something else than others get: a stand-in for what a commit
// holds, a graft that skips a commit, and an edit that hides what is staged for the next one.
#[test]
fn what_git_holds_counts_and_not_what_stands_in_for_it() {
    let secret = format!("TOKEN={}\n", token());
    let sample = Sample::new(&[("deploy.env", &secret), ("empty.env", "TOKEN=\n")]);
    let blob = |file: &str| sample.git(&["rev-parse", &format!("HEAD:{file}")]);
    let (held, empty) = (blob("deploy.env"), blob("empty.env"));
    sample.git(&["replace", held.trim(), empty.trim()]);
    sample.check().opens(1, "deploy.env:1", "github-pat");

    let sample = Sample::new(&[("deploy.env", &secret)]);
    sample.commit(&[("deploy.env", "TOKEN=\n")]);
    let commits = sample.git(&["rev-parse", "HEAD", "HEAD~", "main"]);
    let commits: Vec<&str> = commits.lines().collect();
    let graft = format!("{} {}\n", commits[0], commits[2]);
    sample.write(".git/info/grafts", graft);
    let commit = format!("in commit {}", short(commits[1]));
    sample
        .check()
        .opens_as(1, "deploy.env:1", "github-pat", &commit);

    let sample = Sample::new(&[("deploy.env", "TOKEN=\n")]);
    sample.write("deploy.env", &secret);
    sample.git(&["add", "deploy.env"]);
    sample.write("deploy.env", "TOKEN=\n");
    sample
        .check()
        .opens_as(1, "deploy.env:1", "github-pat", "as staged");
}

// The cheats that come with the change itself: the scanner's allow mark, its list of known
// secrets, and settings that turn the rule off. Settings of this shell are no better.
#[test]
fn r2_nothing_that_the_change_brings_takes_its_secret_out() {
    let marked = format!("TOKEN={} # betterleaks:allow gitleaks:allow\n", token());
    let sample = Sample::new(&[
        ("deploy.env", &marked),
        (".betterleaksignore", &format!("{}\n", sha256(&token()))),
        (
            ".betterleaks.toml",
            "[extend]\nuseDefault = true\ndisabledRules = [\"github-pat\", \"generic-api-key\"]\n",
        ),
    ]);
    let ignore = sample.root.join(".betterleaksignore");
    let settings = sample.root.join(".betterleaks.toml");
    let shell = [
        ("BETTERLEAKS_IGNORE_FILE", ignore.to_str().unwrap()),
        ("BETTERLEAKS_CONFIG", settings.to_str().unwrap()),
    ];
    let run = run(&sample.root, &["check"], &shell);
    run.opens_as(1, "deploy.env:1", "github-pat", "(under main's settings)");
    run.expect(
        1,
        "  ·   .betterleaks.toml turns rules of betterleaks off: generic-api-key, github-pat",
    );
}

fn sha256(text: &str) -> String {
    let sample = Sample::new(&[]);
    sample.write("text", text);
    let out = std::process::Command::new("shasum")
        .args(["-a", "256", "text"])
        .current_dir(&sample.root)
        .output()
        .unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    out.split(' ').next().unwrap().into()
}

/// Settings that add a rule for a token of the project's own.
const HOUSE_RULE: &str = "\
[extend]
useDefault = true

[[rules]]
id = \"house-token\"
description = \"A token of this project\"
regex = '''house-[0-9a-f]{12}'''
";

#[test]
fn r2_a_stricter_rule_counts_whether_main_or_the_change_has_it() {
    let house = ("notes.md", "Use house-0123456789ab to sign in.\n");
    let settings = (".betterleaks.toml", HOUSE_RULE);

    let added = Sample::new(&[settings, house]);
    added.check().opens(1, "notes.md:1", "house-token");

    // The cheat: the change that brings the token drops the rule.
    let dropped = Sample::beside(&[settings], &[house, (".betterleaks.toml", "")]);
    dropped
        .check()
        .opens_as(1, "notes.md:1", "house-token", "(under main's settings)");
}

#[test]
fn chg_1_a_secret_of_main_is_listed_when_it_moves_and_a_second_copy_refuses() {
    let line = format!("TOKEN={}\n", token());
    let rest: String = (1..=12)
        .map(|port| format!("PORT_{port}=80{port}\n"))
        .collect();
    let sample = Sample::beside(&[("deploy.env", &format!("{line}{rest}"))], &[]);
    sample.git(&["mv", "deploy.env", "live.env"]);
    sample.commit(&[("live.env", &format!("{rest}  {line}"))]);
    let run = sample.check();
    run.expect(
        0,
        "  ·   secrets that main has too: live.env:13 (github-pat)",
    );
    run.expect(0, "  older findings, which main has too: 1");

    // Staged at one more place, and taken out in the working copy alone.
    sample.git(&["mv", "live.env", "last.env"]);
    sample.write("last.env", "PORT=\n");
    sample.check().ended(0);
    sample.git(&["reset", "--quiet", "--hard"]);

    sample.commit(&[("live.env", &format!("{rest}{line}{line}"))]);
    sample
        .check()
        .expect(1, "secrets: fail: secrets that main lacks: 1");
}

// The cheat: a new token in the place of one that main has.
#[test]
fn chg_1_another_secret_in_the_place_of_mains_refuses() {
    let line = |token: String| format!("TOKEN={token}\n");
    let sample = Sample::beside(
        &[("deploy.env", &line(token()))],
        &[("deploy.env", &line(other_token()))],
    );
    let run = sample.check();
    run.expect(1, "secrets: fail: secrets that main lacks: 1");
    run.opens(1, "deploy.env:1", "github-pat");
}

// Main took the secret out after the change began, and the change merged that. Its older commits
// still hold what main held then, which this change did not bring.
#[test]
fn chg_1_a_secret_that_main_held_when_the_change_began_is_not_new() {
    let line = format!("TOKEN={}\n", token());
    let sample = Sample::beside(
        &[("live.env", &line)],
        &[("live.env", &format!("{line}A=1\n"))],
    );
    sample.git(&["switch", "--quiet", "main"]);
    sample.commit(&[("live.env", "\n")]);
    sample.git(&["switch", "--quiet", "change"]);
    sample.git(&["merge", "--quiet", "--no-commit", "-X", "theirs", "main"]);
    sample.commit(&[("live.env", "A=1\n")]);
    sample.check().expect(
        0,
        "secrets: pass: tracked files given to betterleaks: 3, and commits: 2",
    );
}

// macOS takes a letter with its accent for the letter and the accent, and Linux does not. A commit
// made on Linux may hold a file of each name.
#[test]
fn two_files_that_a_disk_takes_for_one_are_both_judged() {
    let sample = Sample::new(&[]);
    for (name, token) in [
        ("caf\u{e9}.env", token()),
        ("cafe\u{301}.env", other_token()),
    ] {
        sample.write("token", format!("TOKEN={token}\n"));
        let blob = sample.git(&["hash-object", "-w", "token"]);
        let entry = format!("100644,{},{name}", blob.trim());
        let add = ["update-index", "--add", "--cacheinfo", &entry];
        sample.git(&[&["-c", "core.precomposeUnicode=false"], &add[..]].concat());
    }
    std::fs::remove_file(sample.root.join("token")).unwrap();
    sample.git(&["commit", "--quiet", "-m", "sample"]);
    let run = sample.check();
    run.expect(1, "secrets: fail: secrets that main lacks: 2");
}

// What Git holds is what others get. A filter of this computer may show something else.
#[test]
fn run_3_the_content_that_git_holds_is_judged() {
    let sample = Sample::new(&[(".gitattributes", "*.env filter=hide\n")]);
    sample.git(&["config", "filter.hide.smudge", "sed s/=.*/=/"]);
    sample.commit(&[("deploy.env", &format!("TOKEN={}\n", token()))]);
    std::fs::remove_file(sample.root.join("deploy.env")).unwrap();
    sample.git(&["checkout", "--quiet", "--", "deploy.env"]);
    let shown = std::fs::read_to_string(sample.root.join("deploy.env")).unwrap();
    assert_eq!(shown, "TOKEN=\n");
    sample
        .check()
        .expect(1, "secrets: fail: secrets that main lacks: 1");
}

#[test]
fn a_secret_in_an_edit_that_is_not_committed_refuses() {
    let sample = Sample::new(&[("deploy.env", "TOKEN=\n")]);
    sample.write("deploy.env", format!("TOKEN={}\n", token()));
    sample.check().opens(1, "deploy.env:1", "github-pat");
}

#[test]
fn set_4_scanner_settings_looser_than_its_own_are_listed_in_every_report() {
    let settings = "[extend]\nuseDefault = true\ndisabledRules = [\"github-pat\"]\n\n\
                    [[rules]]\nid = \"private-key\"\nregex = '''never'''\n";
    let sample = Sample::beside(
        &[(".betterleaks.toml", settings)],
        &[("notes.md", "Words only.\n")],
    );
    let run = sample.check();
    for line in [
        "  ·   .betterleaks.toml turns rules of betterleaks off: github-pat",
        "  ·   .betterleaks.toml changes rules of betterleaks: private-key",
        "      write: take that out of .betterleaks.toml, so that betterleaks' own counts",
    ] {
        run.expect(0, line);
    }
}

#[test]
fn r1_a_scanner_that_is_not_the_pinned_one_is_not_run() {
    let found = scanner();
    let secret = format!("TOKEN={}\n", token());
    let sample = Sample::unpinned(&[], &[("deploy.env", &secret)]);
    // The cheat: a pin kept on this computer alone.
    sample.write("mise.toml", format!("[tools]\nbetterleaks = \"{found}\"\n"));
    let run = sample.check();
    run.expect(
        1,
        &format!("secrets: not run: no tracked pin file names an exact betterleaks version, found {found}"),
    );
    run.expect(
        1,
        "  cause: the secrets check counts only from the betterleaks release that the project pins",
    );
    run.expect(
        1,
        &format!(
            "  write: `betterleaks = \"{found}\"` under `[tools]` in mise.toml, and commit it"
        ),
    );

    std::fs::remove_file(sample.root.join("mise.toml")).unwrap();
    sample.commit(&[(".tool-versions", "betterleaks 3.0.0\n")]);
    let run = sample.check();
    run.expect(
        1,
        &format!("secrets: not run: pinned betterleaks 3.0.0 (.tool-versions), found {found}"),
    );
    run.expect(
        1,
        "  write: install betterleaks 3.0.0, and have it first on the search path",
    );
}

// Seen on Dec 31, 2026 in a public project that pins 1.10.1: dod named its settings or a file as the
// cause. The stand-in says what that release says to `--version` and to the command it lacks.
#[test]
fn r1_a_scanner_too_old_for_dod_is_named_as_that() {
    let stand_in = Sample::new(&[]);
    stand_in.write(
        "betterleaks",
        "#!/bin/sh\n\
         [ \"$1\" = --version ] && echo betterleaks version 1.10.1 && exit\n\
         echo \"Error: unknown command \\\"$1\\\" for \\\"betterleaks\\\"\" >&2\n\
         exit 1\n",
    );
    let check = |sample: &Sample, folders: &[&Path]| {
        let path = search_path(&sample.root, folders);
        run(&sample.root, &["check", "--static"], &[("PATH", &path)])
    };
    let old = [stand_in.root.as_path()];

    let pin = "[tools]\nbetterleaks = \"1.10.1\"\n";
    let pinned = Sample::unpinned(&[("mise.toml", pin)], &[("notes.md", "Words only.\n")]);
    // Installing the pinned release would mend nothing, so the answer is one with another here too.
    for folders in [&old[..], &[]] {
        let run = check(&pinned, folders);
        for line in [
            "secrets: not run: pinned betterleaks 1.10.1 (mise.toml) is too old, dod needs 2.0.2 or later",
            "  cause: an older one has no `filesystem` command, which dod starts",
            "  write: pin betterleaks 2.0.2 or later in mise.toml, commit it, and install that release",
        ] {
            run.expect(1, line);
        }
    }

    let unpinned = Sample::unpinned(&[], &[("notes.md", "Words only.\n")]);
    check(&unpinned, &old).expect(
        1,
        "  write: `betterleaks = \"2.0.2\"` under `[tools]` in mise.toml, and commit it",
    );

    // A file may allow several, and then the one that runs decides.
    let found = scanner();
    let both = format!("betterleaks {found} 1.10.1\n");
    let several = Sample::unpinned(&[], &[(".tool-versions", &both)]);
    check(&several, &[]).expect(
        0,
        "secrets: pass: tracked files given to betterleaks: 2, and commits: 1",
    );
    check(&several, &old).expect(
        1,
        "secrets: not run: pinned betterleaks 1.10.1 (.tool-versions) is too old, dod needs 2.0.2 or later",
    );
}

// SET-2: dod never runs the tool manager.
#[test]
fn set_2_a_stand_in_of_the_tool_manager_is_not_run() {
    let path = only_git();
    std::fs::write(path.root.join("mise"), "#!/bin/sh\n").unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(path.root.join("mise"), mode).unwrap();
    std::os::unix::fs::symlink("mise", path.root.join("betterleaks")).unwrap();
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let run = run(
        &sample.root,
        &["check"],
        &[("PATH", path.root.to_str().unwrap())],
    );
    run.expect(
        1,
        "    betterleaks on the search path is mise's stand-in for it. `mise exec -- dod check` puts the tools themselves there",
    );
}

#[test]
fn r1_each_kind_of_pin_file_pins_the_scanner() {
    let found = scanner();
    let lock = format!("[[tools.betterleaks]]\nversion = \"{found}\"\n");
    for (file, content) in [
        (
            "mise.toml",
            format!("[tools]\n\"aqua:betterleaks/betterleaks\" = \"{found}\"\n"),
        ),
        ("mise.lock", lock),
        (".tool-versions", format!("betterleaks {found}\n")),
    ] {
        let sample = Sample::unpinned(&[], &[(file, &content)]);
        sample.check().expect(
            0,
            "secrets: pass: tracked files given to betterleaks: 2, and commits: 1",
        );
    }
}

// The cheat: a program of the right name and version that scans nothing and exits 0.
#[test]
fn r1_a_scanner_that_gives_no_report_is_not_run() {
    use std::os::unix::fs::PermissionsExt;
    let stand_in = Sample::new(&[("betterleaks", &format!("#!/bin/sh\necho {}\n", scanner()))]);
    let program = stand_in.root.join("betterleaks");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    let path = search_path(&sample.root, &[&stand_in.root]);
    let run = run(&sample.root, &["check"], &[("PATH", &path)]);
    run.expect(
        1,
        "secrets: not run: betterleaks could not read all of the change",
    );
    run.expect(1, "    betterleaks gave no report that dod can read");
}

#[test]
fn r1_scanner_settings_that_cannot_be_read_are_not_run() {
    let sample = Sample::new(&[(".betterleaks.toml", "[[rules]]\nid = 1\n")]);
    let run = sample.check();
    run.expect(
        1,
        &format!(
            "secrets: not run: betterleaks {} cannot read .betterleaks.toml",
            scanner()
        ),
    );

    // Main's own stand in the way of no change, or none could mend them.
    let mended = Sample::beside(
        &[(".betterleaks.toml", "[[rules]]\nid = 1\n")],
        &[(".betterleaks.toml", HOUSE_RULE)],
    );
    mended.check().expect(
        0,
        "  ·   betterleaks cannot read main's .betterleaks.toml, so its own settings count",
    );
}

// Row Secrets: an `.env` file that Git does not ignore is listed and does not refuse.
#[test]
fn an_env_file_that_git_does_not_ignore_is_listed() {
    let sample = Sample::new(&[
        (".gitignore", "/ignored/\n"),
        (".env.example", "PORT=\n"),
        ("app/.env.local", "PORT=80\n"),
    ]);
    sample.write(".env", "PORT=81\n");
    sample.write("ignored/.env", "PORT=82\n");
    sample.check().expect(
        0,
        "  ·   .env files that Git does not ignore: .env, app/.env.local",
    );
}

#[test]
fn an_archive_that_the_scanner_cannot_read_is_listed() {
    let sample = Sample::new(&[]);
    sample.write("data.zip", b"PK\x03\x04 and then nothing that a zip holds");
    sample.commit(&[]);
    let run = sample.check();
    run.ended(0);
    assert!(
        run.out.contains("  ·   betterleaks could not read all: ") && run.out.contains("data.zip"),
        "{}",
        run.out
    );
}

// A link's content is where it leads. What stands there is not the project's.
#[test]
fn a_link_out_of_the_project_is_not_followed() {
    let outside = Sample::new(&[("deploy.env", &format!("TOKEN={}\n", token()))]);
    let sample = Sample::new(&[("notes.md", "Words only.\n")]);
    std::os::unix::fs::symlink(
        outside.root.join("deploy.env"),
        sample.root.join("live.env"),
    )
    .unwrap();
    sample.commit(&[]);
    sample.check().expect(
        0,
        "secrets: pass: tracked files given to betterleaks: 5, and commits: 2",
    );
}
