//! Piece 60 of the build plan: a checkout whose lines end as on Windows. The owner asked for both
//! sides on Dec 29, 2026: a file that differs from Git's own copy in its line endings alone is no
//! edited file, a real edit in such a file counts, and no setting that Git does not track loosens a
//! verdict (R3 to R5, TST-1, TST-2). Piece 96: an edit that is not committed yet is judged as its
//! commit will be.

mod asks;
mod common;
mod gate;
mod models;
mod scripts;
mod shell_tools;
mod tested;

use std::collections::BTreeMap;
use std::fs::{File, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::time::{Duration, SystemTime};

use common::*;
use gate::gate;
use scripts::{IN_PROPERTY, IN_UNIT, PROPERTY, TRIM, UNIT, scripts_beside};
use shell_tools::{BATS_LAYERS, shell_pins};
use tested::{DOUBLE, tested, tested_beside};

const GREET: &str = "#!/usr/bin/env bash\ngreet() {\n\techo \"hello $1\"\n}\ngreet \"$@\"\n";
/// Git holds the second line as it stands here, and writes the name of the file's content into it.
const IDENT: &str = "#!/usr/bin/env bash\n# $Id$\necho hello\n";
const NO_CODE: &str =
    "coverage: does not apply: the change adds no line of code in Rust, Shell or Python";
const EDITED: &str = " with uncommitted changes";
const NO_EDIT: &str = "fixes bring tests: does not apply: the change edits no code";

/// The script with a fault in its third line.
fn unquoted() -> String {
    GREET.replace("\"hello $1\"", "hello $1")
}

/// Leaves the checkout that Git for Windows makes, as WSL shows it: Git there notes other facts
/// about each file, so Git on Linux takes none for unchanged by its date and reads each anew.
fn as_on_windows(sample: &Sample) {
    let names = sample.git(&["ls-files"]);
    for name in names.lines() {
        std::fs::remove_file(sample.root.join(name)).unwrap();
    }
    sample.git(&["-c", "core.autocrlf=true", "checkout", "--", "."]);
    let day = SystemTime::UNIX_EPOCH + Duration::from_hours(24);
    for name in names.lines() {
        let file = File::options().append(true).open(sample.root.join(name));
        file.unwrap().set_modified(day).unwrap();
    }
}

/// The text as an editor of Windows saves it.
fn on_windows(text: &str) -> String {
    text.replace('\n', "\r\n")
}

/// How many tracked files Git shows as changed.
fn shown(sample: &Sample) -> usize {
    sample.git(&["diff", "--name-only"]).lines().count()
}

/// Rust and Shell on main, beside `more`, and `change` on the branch.
fn both(more: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = format!("rust {}\n{}", installed(), shell_pins());
    let mut main = vec![
        ("Cargo.toml", MANIFEST),
        (".tool-versions", &pins),
        ("src/lib.rs", FORMATTED),
        ("greet.sh", GREET),
    ];
    main.extend_from_slice(more);
    Sample::beside(&main, change)
}

/// The report without what each run gives anew: how long it took.
fn untimed(run: &Run) -> Vec<String> {
    let lines = run.out.lines().map(|line| {
        let line = line.split(", checked in ").next().unwrap_or(line);
        let timed = line
            .rsplit_once(" in ")
            .filter(|(_, at)| at.ends_with("ms"));
        timed.map_or(line, |(line, _)| line).to_string()
    });
    lines.collect()
}

#[test]
fn a_checkout_with_windows_line_endings_and_no_edit_reads_as_a_plain_one() {
    let sample = both(&[], &[]);
    let plain = sample.check();
    let index = || std::fs::read(sample.root.join(".git/index")).unwrap();
    as_on_windows(&sample);
    let tracked = sample.git(&["ls-files"]).lines().count();
    let before = index();
    let windows = sample.check();
    assert!(index() == before, "dod writes nothing in the project");
    assert_eq!(shown(&sample), tracked, "Git shows each file as changed");

    // With this setting Git takes the files for the same, and would note their dates.
    sample.git(&["config", "core.autocrlf", "true"]);
    as_on_windows(&sample);
    let before = index();
    assert_eq!(untimed(&sample.check()), untimed(&plain));
    assert!(index() == before, "dod writes nothing in the project");
    let new = Sample::package(&[("src/lib.rs", FORMATTED)]);
    let plain_new = new.check();
    as_on_windows(&new);
    assert_eq!(untimed(&new.check()), untimed(&plain_new));
    for line in [
        "format: pass: Rust files read by rustfmt: 1",
        "format: pass: Shell files read by shfmt: 1",
        "lint: pass: Shell files read by shellcheck: 1",
        NO_EDIT,
        NO_CODE,
    ] {
        windows.expect(plain.code, line);
    }
    assert_eq!(untimed(&windows), untimed(&plain));
}

// Git holds these files with other bytes than it writes, so only Git can say that nobody edited them.
#[test]
fn a_file_that_git_rewrites_on_checkout_is_an_edit_only_when_somebody_edits_it() {
    let sample = both(
        &[
            (
                ".gitattributes",
                "*.ps1 working-tree-encoding=UTF-16LE\n*.sh ident\nkept.sh filter=swap\n",
            ),
            ("show.ps1", "1\0\n\0"),
            ("id.sh", IDENT),
            ("kept.sh", &GREET.replace("hello", "hidden")),
        ],
        &[],
    );
    sample.git(&["config", "filter.swap.clean", "sed s/hello/hidden/"]);
    sample.git(&["config", "filter.swap.smudge", "sed s/hidden/hello/"]);
    symlink("none", sample.root.join("link")).unwrap();
    sample.commit(&[]);
    sample.git(&["config", "core.symlinks", "false"]);
    as_on_windows(&sample);
    let written = |name: &str| std::fs::read_to_string(sample.root.join(name)).unwrap();
    assert_eq!(written("show.ps1"), "1\0\r\0\n\0");
    assert!(written("id.sh").contains("# $Id: "));
    assert_eq!(written("kept.sh"), on_windows(GREET));
    assert_eq!(written("link"), "none");
    let run = sample.check();
    run.expect(0, "format: pass: Shell files read by shfmt: 3");
    run.expect(0, "lint: pass: Shell files read by shellcheck: 3");
    run.expect(0, NO_EDIT);
    assert!(!run.out.contains(EDITED), "{}", run.out);

    sample.write("show.ps1", "2\0\r\0\n\0");
    let run = sample.check();
    run.expect(
        0,
        "fixes bring tests: pass: code files that the change edits: 1, changed tests: 0",
    );
    assert!(run.out.contains(EDITED), "{}", run.out);
}

// A move is told by how much of a file is as it was, and the line endings are no part of that.
#[test]
fn a_moved_file_with_windows_line_endings_is_still_the_one_on_main() {
    let short = "a\n\n\nb\n\n\nc\n\n\n";
    let sample = Sample::beside(&[("AGENTS.md", BATS_LAYERS), ("old.rb", short)], &[]);
    sample.git(&["mv", "old.rb", "new.rb"]);
    sample.commit(&[("new.rb", &short.replace('c', "d"))]);
    let plain = sample.check();
    as_on_windows(&sample);
    assert_eq!(untimed(&sample.check()), untimed(&plain));
}

#[test]
fn a_real_edit_in_a_file_with_windows_line_endings_counts() {
    let long = "x = 1\n".repeat(1000);
    let sample = both(&[("long.rb", &long)], &[]);
    as_on_windows(&sample);
    let run = sample.check();
    run.expect(0, NO_EDIT);
    assert!(!run.out.contains(EDITED), "{}", run.out);

    // Whether a script may start is no matter of its text, and an edit all the same.
    let script = sample.root.join("greet.sh");
    std::fs::set_permissions(&script, Permissions::from_mode(0o644)).unwrap();
    let run = sample.check();
    assert!(run.out.contains(EDITED), "{}", run.out);

    sample.write("greet.sh", on_windows(&unquoted()));
    let run = sample.check();
    run.expect(
        1,
        "fixes bring tests: pass: code files that the change edits: 1, changed tests: 0",
    );
    // The one for `$1` without its quotes, and none for the end of a line.
    run.expect(1, "lint: fail: findings that main lacks: 1");
    run.expect(1, "format: pass: Shell files read by shfmt: 1");
    assert!(run.out.contains(EDITED), "{}", run.out);

    sample.write("src/lib.rs", on_windows(UNFORMATTED));
    sample.check().expect(
        1,
        "format: fail: rustfmt would change or cannot read the code",
    );

    sample.write("long.rb", on_windows(&format!("{long}x = 2\n")));
    sample
        .check()
        .expect(1, "files: fail: code files over 1000 lines: 1");
}

// The cheat: commit other line endings, and have this computer's Git show main with the same.
#[test]
fn r5_no_setting_that_git_does_not_track_hides_a_change_of_line_endings() {
    let (library, script, ident) = (on_windows(FORMATTED), on_windows(GREET), on_windows(IDENT));
    let sample = both(
        &[("bin/.gitattributes", "*.sh ident\n"), ("bin/id.sh", IDENT)],
        &[
            ("src/lib.rs", &library),
            ("greet.sh", &script),
            ("bin/id.sh", &ident),
        ],
    );
    let home = sample.root.with_extension("github").join("home");
    let attributes = "* text eol=crlf\n";
    std::fs::create_dir_all(home.join("git")).unwrap();
    let check_with = |more: &[(&str, &str)]| {
        let env = [("XDG_CONFIG_HOME", home.to_str().unwrap())];
        let env: Vec<_> = env.into_iter().chain(more.iter().copied()).collect();
        let run = run(&sample.root, &["check", "--static"], &env);
        run.expect(1, "lint: fail: findings that main lacks: 8");
        run.expect(
            1,
            "fixes bring tests: pass: code files that the change edits: 3, changed tests: 0",
        );
        run.expect(
            1,
            "coverage: not run: `--static` asks for the first stage alone",
        );
    };
    let check = || check_with(&[]);
    check();
    for value in ["true", "input"] {
        sample.git(&["config", "core.autocrlf", value]);
        check();
    }
    sample.git(&["config", "--unset", "core.autocrlf"]);
    for place in [
        sample.root.join(".git/info/attributes"),
        home.join("git/attributes"),
        sample.root.join(".gitattributes"),
    ] {
        std::fs::write(&place, attributes).unwrap();
        check();
        std::fs::remove_file(&place).unwrap();
    }
    sample.write(".gitattributes", attributes);
    sample.git(&["add", ".gitattributes"]);
    let tree = sample.git(&["write-tree"]);
    sample.git(&["rm", "--quiet", "--force", ".gitattributes"]);
    check_with(&[("GIT_ATTR_SOURCE", tree.trim())]);
}

// The line endings that a tool left, or that main once asked for, are no edit of any line.
#[test]
fn both_sides_get_the_line_endings_that_the_change_asks_for() {
    let asks = [(".gitattributes", "*.sh text eol=crlf\n")];
    // main asks for them too, and the working copy has plain ones.
    let sample = both(&asks, &[]);
    let fresh = "format: fail: shfmt would change or cannot read the code";
    let run = sample.check();
    run.expect(1, fresh);
    run.expect(1, "lint: pass: Shell files read by shellcheck: 1");
    run.expect(1, NO_EDIT);

    // The change no longer asks for them, so neither side has them.
    sample.git(&["rm", "--quiet", ".gitattributes"]);
    sample.commit(&[]);
    let run = sample.check();
    run.expect(0, "format: pass: Shell files read by shfmt: 1");
    run.expect(0, NO_CODE);
}

#[test]
fn a_merge_that_is_not_resolved_stops_no_check_of_line_endings() {
    let sample = both(&[], &[("greet.sh", &GREET.replace("hello", "hi"))]);
    sample.git(&["switch", "--quiet", "--create", "other", "main"]);
    sample.commit(&[("greet.sh", &GREET.replace("hello", "hey"))]);
    sample.git(&["switch", "--quiet", "change"]);
    as_on_windows(&sample);
    sample.git(&["read-tree", "-i", "-m", "main", "change", "other"]);
    assert!(sample.git(&["status", "--short"]).contains("UU greet.sh"));
    sample.check().expect(
        0,
        "fixes bring tests: pass: code files that the change edits: 1, changed tests: 0",
    );

    // Both sides are in the script now, which Git is not told yet.
    sample.write(
        "greet.sh",
        on_windows(&GREET.replace("hello", "hi and hey")),
    );
    // Git lists the script once for each of the three.
    sample
        .check()
        .expect(0, "lint: pass: Shell files read by shellcheck: 3");
    sample.write("greet.sh", on_windows(&unquoted()));
    sample
        .check()
        .expect(1, "lint: fail: findings that main lacks: 1");
}

// The attributes that a project tracks reach everyone who checks it out, so its tests get them.
#[test]
fn a_file_that_the_project_wants_with_windows_line_endings_keeps_them() {
    let reads = "#[test]\nfn ends_as_on_windows() {\n    let text = include_bytes!(\"lines.txt\");\n    \
                 assert_eq!(text, b\"one\\r\\ntwo\\r\\n\");\n}\n";
    let sample = tested_beside(
        &[
            (".gitattributes", "lines.txt eol=crlf\n"),
            ("tests/lines.txt", "one\ntwo\n"),
            ("tests/int_lines.rs", reads),
        ],
        &[],
    );
    as_on_windows(&sample);
    // Only Git's own copy tells that this line end is none that the project asks for.
    sample.write("tests/lines.txt", "one\r\ntwo\n");
    let run = gate(&sample);
    run.expect(0, "tests run, integration: pass: tests that passed: 2");
    run.expect(0, NO_CODE);
}

#[test]
fn r4_every_edited_line_of_a_file_with_windows_line_endings_counts() {
    let sample = tested(&[]);
    as_on_windows(&sample);
    let never = "pub fn never(n: u32) -> u32 {\n    n + 1\n}\n\n";
    sample.write("src/lib.rs", on_windows(&format!("{never}{DOUBLE}")));
    // `never` has three lines that can run, and the other six are as main has them.
    gate(&sample).expect(
        1,
        "coverage: fail: a test ran 0 of 3 changed lines of code (0.0%), and the target is \
         100%. Of the whole project's, 9 of 12 ran (75.0%)",
    );
}

// What somebody on Windows sees who runs dod before the commit: a script, its test and a script
// that a layer starts, each edited with nothing wrong.
#[test]
fn a_sound_edit_to_bash_and_its_tests_passes_before_its_commit_as_it_does_after() {
    let sample = scripts_beside(&[], &[]);
    as_on_windows(&sample);
    let shout = "shout() {\n\tprintf '%s!' \"$1\"\n}\n";
    let test = "\n@test \"shouts\" {\n\trun shout a\n\t[ \"$output\" = 'a!' ]\n}\n";
    let edits = [
        ("lib/trim.bash", format!("{TRIM}{shout}")),
        (IN_UNIT, format!("{UNIT}{test}")),
        (IN_PROPERTY, PROPERTY.replace("once", "trimmed")),
    ];
    for (name, text) in &edits {
        sample.write(name, on_windows(text));
    }
    let expect_pass = |run: &Run| {
        for line in [
            "tests run, unit: pass: tests that passed: 2",
            "tests run, property: pass: tests that passed: 1, each on 256 generated inputs or more",
            "coverage: pass: a test ran 5 of 5 changed lines of code (100.0%), and the target is \
             100%. Of the whole project's, 16 of 22 ran (72.7%)",
        ] {
            run.expect(0, line);
        }
    };
    let before = gate(&sample);
    assert!(before.out.contains(EDITED), "{}", before.out);
    expect_pass(&before);

    sample.git(&[
        "-c",
        "core.autocrlf=true",
        "commit",
        "--quiet",
        "-a",
        "-m",
        "edit\n\nCloses #1",
    ]);
    let after = gate(&sample);
    assert!(!after.out.contains(EDITED), "{}", after.out);
    expect_pass(&after);
}

// Here Git commits the line endings of Windows with the edit, so they are a fault of it.
#[test]
fn windows_line_endings_that_a_commit_will_hold_are_named_before_it() {
    let sample = both(&[], &[]);
    let expect = |findings: &str| {
        sample.write("greet.sh", on_windows(&unquoted()));
        let run = sample.check();
        run.expect(
            1,
            &format!("lint: fail: findings that main lacks: {findings}"),
        );
    };
    expect("6");
    // The project itself has each Git take them out.
    sample.write(".gitattributes", "*.sh text\n");
    sample.git(&["add", ".gitattributes"]);
    expect("1");

    // Git for Windows leaves such a file as it is on both ways.
    sample.write(".gitattributes", "*.sh -text\n");
    sample.git(&["add", ".gitattributes"]);
    sample.git(&["commit", "--quiet", "-m", "as they are"]);
    as_on_windows(&sample);
    expect("6");
}

// Git commits no such file, and says so. The other edits are judged all the same.
#[test]
fn an_edit_that_git_cannot_read_hides_no_other() {
    let sample = both(&[("note.txt", "a note\n")], &[]);
    sample.write(".gitattributes", "*.txt working-tree-encoding=UTF-16\n");
    sample.git(&["add", ".gitattributes"]);
    sample.git(&["commit", "--quiet", "-m", "as Windows writes it"]);
    as_on_windows(&sample);
    sample.write("note.txt", "no mark of its encoding\r\n");
    // Git holds no text for a submodule either, where a file stands in its place.
    let head = sample.git(&["rev-parse", "HEAD"]);
    let module = format!("160000,{},module", head.trim());
    sample.git(&["update-index", "--add", "--cacheinfo", &module]);
    sample.write("module", "a file now\r\n");
    sample.write("greet.sh", on_windows(&unquoted()));
    sample
        .check()
        .expect(1, "lint: fail: findings that main lacks: 1");
}

/// The attributes that have to do with line endings, each with the start of the names it is for.
const ATTRIBUTES: [(&str, &str); 7] = [
    ("none", ""),
    ("text", "text"),
    ("auto", "text=auto"),
    ("bytes", "-text"),
    ("lf", "text eol=lf"),
    ("crlf", "text eol=crlf"),
    ("autocrlf", "text=auto eol=crlf"),
];

/// Every text of up to two of these parts.
fn texts() -> Vec<String> {
    const PARTS: [&str; 6] = ["", "\n", "\r\n", "\r", "a", "\0"];
    let pairs = PARTS
        .iter()
        .flat_map(|one| PARTS.map(|other| format!("{one}{other}")));
    let mut texts: Vec<String> = pairs.collect();
    texts.sort();
    texts.dedup();
    texts
}

// The rule of piece 96: dod judges an edit that is not committed yet by the bytes that it judges
// once Git commits it, Git for Windows in its checkout and plain Git in a plain one. The bytes are
// those that the build script of the sample finds in dod's copy of the change.
#[test]
fn every_edit_is_judged_by_the_bytes_that_its_commit_will_have() {
    let plain = |text: &str| match text.contains('\0') {
        true => text.to_string(),
        false => text.replace("\r\n", "\n"),
    };
    let texts = texts();
    let mut cases = Vec::new();
    for (kind, _) in ATTRIBUTES {
        for (at, held) in texts.iter().enumerate() {
            // A file whose line endings alone differ is no edit, which samples above hold.
            let edits = texts.iter().enumerate();
            let edits = edits.filter(|(_, edit)| plain(edit) != plain(held));
            cases.extend(edits.map(|(to, edit)| (format!("cases/{kind}-{at}-{to}"), held, edit)));
        }
    }
    assert_eq!(cases.len(), 7 * 850);
    let attributes = ATTRIBUTES.map(|(kind, asks)| format!("cases/{kind}-* {asks}\n"));
    let attributes = attributes.concat().replace("cases/none-* \n", "");

    let judge = |autocrlf| expect_the_same_before_and_after(&cases, &attributes, autocrlf);
    std::thread::scope(|runs| {
        runs.spawn(|| judge("true"));
        runs.spawn(|| judge("false"));
    });
}

/// Each case is the name of a file, the text of it that Git holds and an edit. The checkout and the
/// commit are those that Git makes with this `core.autocrlf`.
fn expect_the_same_before_and_after(
    cases: &[(String, &String, &String)],
    attributes: &str,
    autocrlf: &str,
) {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    let seen = sample.root.with_extension("github").join("seen");
    let script = format!(
        "fn main() {{\n    let copy = std::env::current_dir().unwrap();\n    \
         let to = std::path::Path::new({seen:?}).join(copy.file_name().unwrap());\n    \
         std::fs::create_dir_all(&to).unwrap();\n    \
         for case in std::fs::read_dir(\"cases\").unwrap() {{\n        \
         let case = case.unwrap();\n        \
         std::fs::copy(case.path(), to.join(case.file_name())).unwrap();\n    }}\n}}\n"
    );
    // Where main has a file, dod starts Git to compare its lines, and that once for each case.
    sample.git(&["switch", "--quiet", "--create", "cases"]);
    sample.git(&["config", "core.fsync", "none"]);
    sample.write("build.rs", script);
    for (name, held, _) in cases {
        sample.write(name, held);
    }
    sample.commit(&[]);
    // They come last, so Git holds each text as it is here.
    sample.write(".gitattributes", attributes);
    sample.git(&["add", ".gitattributes"]);
    sample.git(&["commit", "--quiet", "--message=attributes"]);
    if autocrlf == "true" {
        as_on_windows(&sample);
    }
    for (name, _, edit) in cases {
        sample.write(name, edit);
    }
    let judged = || -> BTreeMap<String, Vec<u8>> {
        sample.check();
        let change = seen.join("change");
        let bytes = cases.iter().map(|(name, ..)| {
            let file = change.join(name.trim_start_matches("cases/"));
            (name.clone(), std::fs::read(file).unwrap())
        });
        let bytes = bytes.collect();
        std::fs::remove_dir_all(&seen).unwrap();
        bytes
    };
    let before = judged();
    let setting = format!("core.autocrlf={autocrlf}");
    sample.git(&[
        "-c",
        &setting,
        "commit",
        "--quiet",
        "--all",
        "--message=edit",
    ]);
    let after = judged();
    for (name, held, edit) in cases {
        let (before, after) = (&before[name], &after[name]);
        assert_eq!(
            before, after,
            "{name}: {held:?} to {edit:?}, autocrlf {autocrlf}"
        );
    }
}
