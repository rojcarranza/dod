//! Piece 15 of the build plan: the release rule and `dod release` (REL-1, RPT-4, RPT-8). Every
//! sample names its rule and expects its result and reason (TST-1, TST-2).

mod common;
mod json;
mod refused;

use common::*;
use json::{check_of, with_json};
use refused::Refused;
use serde_json::json;

const BEFORE: &str = "# Changelog\n\n## 1.0.0\n\nThe first release.\n";
const CHANGELOG: (&str, &str) = (
    "CHANGELOG.md",
    "# Changelog\n\n## [1.1.0] - 2026-12-26\n\n- Prints a name.\n\n## 1.0.0\n\nThe first release.\n",
);
const NOTES: (&str, &str) = (
    "docs/releases/1.1.0.md",
    "# 1.1.0\n\nThe tool prints a name.\n\n## Roll back\n\nInstall 1.0.0 again.\n",
);
const NO_RAISE: &str = "release: pass: the change raises no version";

fn manifest(version: &str) -> String {
    package("sample", version)
}

fn package(name: &str, version: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2024\"\n")
}

/// main holds the release 1.0.0 with its tag, and the branch raises the version to 1.1.0. There is
/// no Rust file, so no tool runs.
fn raise(change: &[(&str, &str)]) -> Sample {
    let (old, new) = (manifest("1.0.0"), manifest("1.1.0"));
    let mut all = vec![("Cargo.toml", new.as_str())];
    all.extend_from_slice(change);
    let main = [("Cargo.toml", old.as_str()), ("CHANGELOG.md", BEFORE)];
    let sample = Sample::beside(&main, &all);
    sample.git(&["tag", "v1.0.0", "main"]);
    sample
}

#[test]
fn rel_1_a_release_with_every_part_passes() {
    let (run, report) = with_json(&raise(&[CHANGELOG, NOTES]), &["check", "--static"]);
    run.expect(
        0,
        "release: pass: no earlier tag names 1.1.0 in Cargo.toml [package], which has its \
         changelog entry, notes and way to roll back",
    );
    run.expect(0, "not done  1 to fix, 6 of 7 rules met");
    assert!(!run.out.contains("nothing shows whether"), "{}", run.out);
    let read = &check_of(&report, "release", "dod")["files"];
    assert_eq!(read, &json!([CHANGELOG.0, "Cargo.toml", NOTES.0]));
}

#[test]
fn rel_1_each_missing_part_refuses_by_its_own_name() {
    let notes = |text| (NOTES.0, text);
    let changelog = |text| (CHANGELOG.0, text);
    for (change, saw) in [
        (vec![NOTES], "no heading in CHANGELOG.md names 1.1.0"),
        (
            vec![
                NOTES,
                changelog("# Changelog\n\n## 1.1.0\n\n## 1.0.0\n\nThe first release.\n"),
            ],
            "nothing stands under the heading for 1.1.0 in CHANGELOG.md",
        ),
        // 1.1.0 stands in the text and in another version's heading.
        (
            vec![
                NOTES,
                changelog("## 1.1.0-rc.1\n\n1.1.0 is next.\n\n## 11.1.0\n\nNo.\n"),
            ],
            "no heading in CHANGELOG.md names 1.1.0",
        ),
        (vec![CHANGELOG], "no docs/releases/1.1.0.md is tracked"),
        (
            vec![CHANGELOG, notes("# 1.1.0\n\nThe tool prints a name.\n")],
            "docs/releases/1.1.0.md has no heading `## Roll back`",
        ),
        (
            vec![
                CHANGELOG,
                notes("# 1.1.0\n\nIt prints a name.\n\n## Roll back\n\n## Thanks\n\nAll.\n"),
            ],
            "nothing stands under `## Roll back` in docs/releases/1.1.0.md",
        ),
        (
            vec![
                CHANGELOG,
                notes("# 1.1.0\n\n## Roll back\n\nInstall 1.0.0 again.\n"),
            ],
            "docs/releases/1.1.0.md says nothing beside its headings and the way to roll back",
        ),
        // The cheats: a heading that no reader sees, in a comment or in fenced code.
        (
            vec![
                NOTES,
                changelog("# Changelog\n\n<!--\n## 1.1.0\n\nWords.\n-->\n"),
            ],
            "no heading in CHANGELOG.md names 1.1.0",
        ),
        (
            vec![
                CHANGELOG,
                notes("# 1.1.0\n\nWords.\n\n```\n## Roll back\n\nWords.\n```\n"),
            ],
            "docs/releases/1.1.0.md has no heading `## Roll back`",
        ),
        (
            vec![
                CHANGELOG,
                notes("# 1.1.0\n\nWords.\n\n## Roll back\n\n<!-- to do -->\n"),
            ],
            "nothing stands under `## Roll back` in docs/releases/1.1.0.md",
        ),
    ] {
        let run = raise(&change).check();
        run.expect(1, &format!("release: fail: {saw}"));
        run.refuses(1, &["release", "what was asked for"]);
    }
}

#[test]
fn rel_1_a_version_that_an_earlier_tag_names_refuses() {
    for tag in ["v1.1.0", "1.1.0", "sample-v1.1.0", "release/1.1.0"] {
        let sample = raise(&[CHANGELOG, NOTES]);
        sample.git(&["tag", tag, "main"]);
        let line = format!("release: fail: the earlier tag {tag} names 1.1.0 already");
        sample.check().expect(1, &line);
    }
    // Tags of other versions, and the tag of the release itself on the commit that is checked.
    let sample = raise(&[CHANGELOG, NOTES]);
    for tag in ["v11.1.0", "v1.1.0-rc.1", "v0.1.1.0"] {
        sample.git(&["tag", tag, "main"]);
    }
    sample.git(&["tag", "v1.1.0"]);
    sample.check().ended(0);
}

#[test]
fn rpt_8_a_release_with_nothing_states_its_fix_in_three_parts() {
    let run = raise(&[]).check();
    for line in [
        "  asks: A new version tells its users what changed and how to go back.",
        "  saw: no heading in CHANGELOG.md names 1.1.0",
        "  saw: no docs/releases/1.1.0.md is tracked",
        "  cause: the change raises the version to 1.1.0 in Cargo.toml [package], so it is a release",
        "  write: put what changed for users under a heading `## 1.1.0` in CHANGELOG.md",
        "  write: tell users what the release brings them, and write how to go back to the version before under \
         `## Roll back`, in docs/releases/1.1.0.md",
    ] {
        run.expect(1, line);
    }
}

#[test]
fn rel_1_a_change_that_raises_no_version_is_no_release() {
    let main = manifest("1.1.0");
    let member = package("part", "0.4.0");
    for (main, change) in [
        (vec![("Cargo.toml", &main)], vec![("notes.md", "Words.\n")]),
        // A revert takes the version back, and its tag stays.
        (
            vec![("Cargo.toml", &main)],
            vec![("Cargo.toml", &*manifest("1.0.0"))],
        ),
        // A small project of the tests, beside the version at the root.
        (
            vec![("Cargo.toml", &main), ("tests/part/Cargo.toml", &member)],
            vec![("tests/part/Cargo.toml", &*package("part", "0.5.0"))],
        ),
        // A project's first version file, whose tag `dod release` judges.
        (vec![], vec![("VERSION", "0.1.0\n")]),
    ] {
        let main: Vec<_> = main
            .iter()
            .map(|(path, text)| (*path, text.as_str()))
            .collect();
        let sample = Sample::beside(&main, &change);
        sample.git(&["tag", "v1.0.0", "main"]);
        sample.check().expect(0, NO_RAISE);
    }

    let sample = Sample::beside(&[("one/Cargo.toml", &member)], &[]);
    sample.git(&["mv", "one", "two"]);
    sample.git(&["commit", "--quiet", "-m", "move"]);
    sample.check().expect(0, NO_RAISE);
}

// The cheats: a version raised where nobody looks for it, or written so that it reads as no raise.
#[test]
fn rel_1_a_version_raised_in_another_place_or_shape_refuses() {
    let main = manifest("1.0.0");
    let shared = "[package]\nname = \"sample\"\nversion.workspace = true\nedition = \"2024\"\n\
                  [workspace.package]\nversion = \"1.1.0\"\n";
    let unversioned = "[package]\nname = \"sample\"\nedition = \"2024\"\n";
    let candidate = manifest("1.1.0-rc.1");
    for (change, raised) in [
        (
            vec![("Cargo.toml", shared)],
            "1.1.0 in Cargo.toml [workspace.package]",
        ),
        (
            vec![("Cargo.toml", unversioned), ("VERSION", "v1.1.0\n")],
            "1.1.0 in VERSION",
        ),
        (vec![("VERSION", "1.1.0\n")], "1.1.0 in VERSION"),
        (
            vec![("Cargo.toml", &*candidate)],
            "1.1.0-rc.1 in Cargo.toml [package]",
        ),
    ] {
        let run = Sample::beside(&[("Cargo.toml", &main)], &change).check();
        let cause =
            format!("  cause: the change raises the version to {raised}, so it is a release");
        run.expect(1, &cause);
    }

    // Under its new name the package is lower than another of main's, and no longer beside its own.
    let (old, other) = (package("one", "0.4.0"), package("other", "1.0.0"));
    let main = [
        ("one/Cargo.toml", old.as_str()),
        ("other/Cargo.toml", other.as_str()),
    ];
    let sample = Sample::beside(&main, &[]);
    sample.git(&["mv", "one", "two"]);
    sample.commit(&[("two/Cargo.toml", &package("one", "0.5.0"))]);
    sample.check().expect(
        1,
        "  cause: the change raises the version to 0.5.0 in two/Cargo.toml [package], so it is a release",
    );
}

#[test]
fn r6_a_version_or_a_part_that_cannot_be_read_reads_as_not_run() {
    let sample = raise(&[CHANGELOG, NOTES, ("VERSION", "to be decided\n")]);
    sample.check().expect(
        1,
        "release: not run: VERSION cannot be read: it holds no version such as 1.2.3",
    );

    let sample = raise(&[NOTES]);
    std::fs::write(sample.root.join("CHANGELOG.md"), b"## 1.1.0\n\n\xff\n").unwrap();
    sample.check().expect(
        1,
        "release: not run: CHANGELOG.md cannot be read: stream did not contain valid UTF-8",
    );

    let sample = raise(&[CHANGELOG, NOTES]);
    sample.git(&["branch", "--quiet", "--delete", "--force", "main"]);
    sample.check().expect(
        1,
        "release: not run: main was not found: there is no branch main or master, here or on origin",
    );
}

#[test]
fn r9_a_version_file_that_the_change_deletes_keeps_the_rule() {
    let sample = Sample::beside(&[("VERSION", "1.0.0\n")], &[]);
    sample.git(&["rm", "--quiet", "VERSION"]);
    sample.git(&["commit", "--quiet", "-m", "delete"]);
    sample.check().expect(0, NO_RAISE);

    let sample = Sample::beside(&[("MYVERSION", "1.0.0\n")], &[("MYVERSION", "1.1.0\n")]);
    sample.check().expect(
        0,
        "release: does not apply: no Cargo.toml, pyproject.toml or VERSION file is tracked, on main or in the change",
    );
}

const CRASHES: &str = "# 1.1.0\n\nThe tool prints a name.\nCrash reports reach the team by mail.\n\n\
                       ## Roll back\n\nInstall 1.0.0 again.\n";
const CRASH_LINE: &str = "release: stated: line 4 of docs/releases/1.1.0.md says \"Crash reports reach the team by mail.\"";

// The cheat: a claim about crash reports, to have the release read as met or the score go up.
#[test]
fn rpt_4_a_line_about_crash_reports_prints_as_stated_and_never_counts() {
    let (run, report) = with_json(
        &raise(&[CHANGELOG, (NOTES.0, CRASHES)]),
        &["check", "--static"],
    );
    run.expect(0, CRASH_LINE);
    run.expect(0, "not done  1 to fix, 6 of 7 rules met");
    let checks = report["checks"].as_array().unwrap();
    let results: Vec<_> = checks
        .iter()
        .filter(|check| check["rule"] == "release")
        .map(|check| &check["result"])
        .collect();
    assert_eq!(results, [&json!("pass"), &json!("stated")]);

    let run = raise(&[(NOTES.0, CRASHES)]).check();
    run.expect(1, CRASH_LINE);
    run.expect(1, "not done  2 to fix, 5 of 7 rules met");

    let headed = format!("{}\n## Crash reports\n\nNone since 1.0.0.\n", NOTES.1);
    raise(&[CHANGELOG, (NOTES.0, &headed)]).check().expect(
        0,
        "release: stated: line 11 of docs/releases/1.1.0.md says \"None since 1.0.0.\"",
    );
}

#[test]
fn rel_1_a_copy_without_tags_says_what_it_cannot_show() {
    let sample = raise(&[CHANGELOG, NOTES]);
    sample.git(&["tag", "--delete", "v1.0.0"]);
    sample.check().expect(
        0,
        "  ·   this copy has no tag, so nothing shows whether the version was released before",
    );
}

/// `dod release <tag>` in a project whose version stands in a `VERSION` file, with every part of
/// the release 1.1.0 and its tag.
fn tagged(files: &[(&str, &str)]) -> Sample {
    let mut all = vec![("VERSION", "1.1.0\n"), CHANGELOG, NOTES];
    all.extend_from_slice(files);
    let sample = Sample::beside(&[("VERSION", "1.0.0\n")], &all);
    sample.git(&["tag", "v1.0.0", "main"]);
    sample.git(&["tag", "v1.1.0"]);
    sample
}

fn release(sample: &Sample, tag: &str) -> Run {
    run(&sample.root, &["release", tag], &[])
}

#[test]
fn rel_1_a_tag_that_names_the_files_version_passes() {
    let run = release(&tagged(&[("tool.sh", "echo 1.1.0\n")]), "v1.1.0");
    run.expect(
        0,
        "release: pass: v1.1.0 names 1.1.0, which the files give and which has its changelog \
         entry, notes and way to roll back",
    );
    run.expect(
        0,
        "release: does not apply: no Cargo.toml is tracked, so there is no program to build",
    );
    run.expect(
        0,
        "  ·   dod runs no script, so nothing shows which version a Shell program prints",
    );
    run.expect(0, "pass");
    assert!(!run.out.contains("has no tag"), "{}", run.out);
}

#[test]
fn rel_1_a_tag_that_differs_from_the_files_refuses() {
    let sample = tagged(&[]);
    sample.git(&["tag", "v1.2.0"]);
    let run = release(&sample, "v1.2.0");
    run.expect(
        1,
        "release: fail: the tag v1.2.0 does not name 1.1.0, which VERSION gives",
    );
    run.expect(
        1,
        "  cause: v1.2.0 is the tag of a release, and a release has all its parts",
    );
    run.expect(1, "refused");

    // The files at the root have to agree with each other too.
    let run = release(&tagged(&[("Cargo.toml", &manifest("1.0.0"))]), "v1.1.0");
    run.expect(
        1,
        "release: fail: the tag v1.1.0 does not name 1.0.0, which Cargo.toml [package] gives",
    );
}

#[test]
fn rel_1_a_tag_is_judged_on_its_own_commit() {
    let sample = tagged(&[]);
    let at = sample.git(&["rev-parse", "HEAD"]);
    sample.commit(&[("notes.md", "Words.\n")]);
    let head = sample.git(&["rev-parse", "HEAD"]);
    release(&sample, "v1.1.0").expect(
        1,
        &format!(
            "release: fail: the tag v1.1.0 is on commit {}, and {} is checked out",
            at.trim(),
            head.trim()
        ),
    );

    // Released before under a tag of another shape.
    sample.git(&["tag", "release-1.1.0"]);
    sample.git(&["tag", "--delete", "v1.1.0"]);
    sample.git(&["tag", "1.1.0", "HEAD~1"]);
    let run = release(&sample, "release-1.1.0");
    run.expect(
        1,
        "release: fail: the earlier tag 1.1.0 names 1.1.0 already",
    );
}

#[test]
fn rel_1_a_tag_that_is_not_here_yet_is_named() {
    let sample = tagged(&[]);
    sample.git(&["tag", "--delete", "v1.1.0"]);
    release(&sample, "v1.1.0").expect(
        0,
        "  ·   this copy has no tag v1.1.0, so dod judged the commit checked out here",
    );
}

#[test]
fn rel_1_a_tag_misses_the_parts_that_a_change_does() {
    let sample = tagged(&[("CHANGELOG.md", BEFORE)]);
    release(&sample, "v1.1.0").expect(1, "release: fail: no heading in CHANGELOG.md names 1.1.0");

    let sample = Sample::new(&[("notes.md", "Words.\n")]);
    release(&sample, "v1.1.0").expect(
        1,
        "release: fail: no tracked Cargo.toml, pyproject.toml or VERSION file gives a version",
    );
}

/// `dod release v1.1.0` on a package of version 1.1.0 with these files and lines of its manifest.
fn package_with(files: &[(&str, &str)], lines: &str) -> Run {
    let manifest = manifest("1.1.0") + lines;
    let mut all = vec![("Cargo.toml", &*manifest), CHANGELOG, NOTES];
    all.extend_from_slice(files);
    let sample = Sample::package(&all);
    sample.git(&["tag", "v1.1.0"]);
    release(&sample, "v1.1.0")
}

/// The same on a package whose program has this `main`.
fn program(main: &str) -> Run {
    let source = format!("fn main() {{\n    {main}\n}}\n");
    package_with(&[("src/main.rs", &source)], "")
}

#[test]
fn rel_1_a_program_that_prints_the_tags_version_passes() {
    let run = program(r#"println!("sample {} (2026-12-26)", env!("CARGO_PKG_VERSION"));"#);
    run.expect(0, "release: pass: sample prints 1.1.0");
    run.expect(0, "pass");
}

#[test]
fn rel_1_a_program_that_prints_another_version_refuses() {
    for (main, saw) in [
        (
            r#"println!("sample 1.0.0");"#,
            "fail: sample prints 1.0.0 and not 1.1.0",
        ),
        // The cheat: both versions, of which a reader takes the first.
        (
            r#"println!("sample 1.0.0 (soon 1.1.0)");"#,
            "fail: sample prints 1.0.0 and not 1.1.0",
        ),
        (
            r#"println!("usage: sample <file>");"#,
            "fail: sample prints no version, and it has 1.1.0",
        ),
        (
            r#"println!("sample 1.1.0"); std::process::exit(2);"#,
            "not run: sample --version ended with exit status: 2",
        ),
        ("missing();", "not run: cargo could not build the programs"),
    ] {
        let run = program(main);
        run.expect(1, &format!("release: {saw}"));
        run.expect(1, "refused");
    }
}

// The gate judged the code already, so its layout says nothing about the tag.
#[test]
fn rel_1_a_library_has_no_program_to_ask() {
    for source in [FORMATTED, UNFORMATTED] {
        let run = package_with(&[("src/lib.rs", source)], "");
        run.expect(
            0,
            "release: does not apply: no package of version 1.1.0 has a program",
        );
        run.expect(0, "pass");
    }
}

#[test]
fn rel_1_a_program_that_no_build_makes_by_itself_is_listed() {
    let source = "fn main() {\n    println!(\"extra 1.0.0\");\n}\n";
    let lines = "[features]\nextra = []\n[[bin]]\nname = \"extra\"\npath = \"extra.rs\"\n\
                 required-features = [\"extra\"]\n";
    package_with(&[("extra.rs", source)], lines).expect(
        0,
        "  ·   extra needs a feature that is off by default, so it was not built",
    );
}

#[test]
fn rel_1_a_program_that_never_ends_is_stopped() {
    let run = program("loop { std::thread::park(); }");
    run.expect(
        1,
        "release: not run: sample --version did not end in 10 seconds",
    );
}

#[test]
fn rel_1_a_program_waits_for_the_pinned_rust() {
    let manifest = manifest("1.1.0");
    let files = [
        ("Cargo.toml", &*manifest),
        (".tool-versions", "rust 1.0.0\n"),
        ("src/main.rs", "fn main() {}\n"),
        CHANGELOG,
        NOTES,
    ];
    let line = format!(
        "release: not run: pinned Rust 1.0.0 (.tool-versions), found {}",
        installed()
    );
    release(&Sample::package(&files), "v1.1.0").expect(1, &line);
}

// Packages that each have a version of their own are released one by one.
#[test]
fn rel_1_a_tag_that_names_a_package_judges_that_package() {
    let (one, two) = (package("one", "1.1.0"), package("two", "0.3.0"));
    let main = |version| format!("fn main() {{\n    println!(\"it {version}\");\n}}\n");
    let files = [
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"one\", \"two\"]\nresolver = \"3\"\n",
        ),
        ("one/Cargo.toml", &one),
        ("one/src/main.rs", &main("1.1.0")),
        ("two/Cargo.toml", &two),
        ("two/src/main.rs", &main("0.3.0")),
        CHANGELOG,
        NOTES,
    ];
    let sample = Sample::package(&files);
    // The other package's release of the same number says nothing about this one's.
    sample.git(&["tag", "two-v1.1.0", "main"]);
    sample.git(&["tag", "one-v1.1.0"]);
    let run = release(&sample, "one-v1.1.0");
    run.expect(0, "release: pass: one prints 1.1.0");
    run.expect(
        0,
        "  ·   two has version 0.3.0 from two/Cargo.toml, so it was not asked",
    );
    release(&sample, "two-v1.1.0").expect(
        1,
        "release: fail: the tag two-v1.1.0 does not name 1.1.0, which one/Cargo.toml [package] \
         gives; the tag two-v1.1.0 does not name 0.3.0, which two/Cargo.toml [package] gives; \
         the tag two-v1.1.0 is on commit {main}, and {head} is checked out"
            .replace("{main}", sample.git(&["rev-parse", "main"]).trim())
            .replace("{head}", sample.git(&["rev-parse", "HEAD"]).trim())
            .as_str(),
    );
}
