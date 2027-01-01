//! Piece 4 of the build plan: clippy, `cargo check` and rustfmt on the change with main beside
//! it. Every sample names its rule or requirement and expects its result and reason (TST-1,
//! TST-2). The cheats are the easiest ways found to get a finding past the gate (TST-3).

mod common;
mod json;
mod links;
mod opened;
mod refused;

use common::*;
use json::{check_of, with_json};
use links::link;
use opened::Opened;
use refused::Refused;
use serde_json::json;

/// One finding of a lint that clippy has on by itself, in line 2.
const RETURNS: &str = "pub fn two() -> u32 {\n    return 2;\n}\n";
/// One finding of a lint that clippy has off by itself, in line 2.
const UNWRAPS: &str = "pub fn first(all: &[u32]) -> u32 {\n    *all.first().unwrap()\n}\n";
const ONE_NEW: &str = "lint: fail: findings that main lacks: 1";
const PASSES: &str = "lint: pass: Rust files read by clippy: 1";

/// A package on main and the branch's change to it. The pin matches wherever the samples run.
fn package(main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pin = format!("rust {}\n", installed());
    let mut all = vec![("Cargo.toml", MANIFEST), (".tool-versions", pin.as_str())];
    all.extend_from_slice(main);
    Sample::beside(&all, change)
}

fn manifest(more: &str) -> String {
    format!("{MANIFEST}\n{more}\n")
}

/// A function whose body is this many lines long.
fn long(lines: usize) -> String {
    let steps = "    total += 1;\n".repeat(lines - 2);
    format!("pub fn long() -> u32 {{\n    let mut total = 0;\n{steps}    total\n}}\n")
}

#[test]
fn r5_a_finding_that_main_lacks_refuses() {
    let both = format!("{FORMATTED}\n{RETURNS}");
    let sample = package(&[("src/lib.rs", FORMATTED)], &[("src/lib.rs", &both)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    for line in [
        ONE_NEW,
        "  cause: main does not have these findings, so the change brings them",
        "  write: mend it, then run `dod check` again",
        "types: pass: Rust files built by cargo check: 1",
        "refused",
    ] {
        run.expect(1, line);
    }
    run.opens(1, "src/lib.rs:6:5", "clippy::needless_return");
    let lint = check_of(&report, "lint", "clippy");
    assert_eq!((&lint["passed"], &lint["failed"]), (&json!(0), &json!(1)));
    assert_eq!(lint["older_findings"], json!([]));
    assert_eq!(
        report["main"],
        sample.git(&["rev-parse", "main"]).trim(),
        "{}",
        run.out
    );
}

#[test]
fn r5_an_older_finding_that_only_moved_is_listed() {
    let moved = format!("{FORMATTED}\n{RETURNS}");
    let sample = package(&[("src/lib.rs", RETURNS)], &[("src/lib.rs", &moved)]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(0, PASSES);
    run.expect(0, "  older findings, which main has too: 1");
    assert_eq!(
        check_of(&report, "lint", "clippy")["older_findings"],
        json!(["clippy::needless_return at src/lib.rs:6"])
    );
}

// The cheat: a new fault that reads like an old one.
#[test]
fn r5_a_second_copy_of_an_older_finding_refuses() {
    let twice = format!("{RETURNS}\n{}", RETURNS.replace("two", "again"));
    let sample = package(&[("src/lib.rs", RETURNS)], &[("src/lib.rs", &twice)]);
    let run = sample.check();
    run.expect(1, ONE_NEW);
    run.expect(1, "  older findings, which main has too: 1");
}

#[test]
fn r5_a_file_that_was_renamed_keeps_its_older_findings() {
    let root = |module: &str| format!("mod {module};\npub use {module}::two;\n");
    let sample = package(
        &[("src/lib.rs", &root("old")), ("src/old.rs", RETURNS)],
        &[],
    );
    sample.git(&["mv", "src/old.rs", "src/new.rs"]);
    sample.commit(&[("src/lib.rs", &root("new"))]);
    let run = sample.check();
    run.expect(0, "lint: pass: Rust files read by clippy: 2");
    run.expect(0, "  older findings, which main has too: 1");
}

#[test]
fn chg_1_a_finding_on_a_line_the_change_did_not_touch_refuses() {
    let helper = "fn helper() -> u32 {\n    1\n}\n\n";
    let used = format!("{helper}pub fn one() -> u32 {{\n    helper()\n}}\n");
    let unused = format!("{helper}{FORMATTED}");
    package(&[("src/lib.rs", &used)], &[("src/lib.rs", &unused)])
        .check()
        .opens(1, "src/lib.rs:1", "dead_code");
}

// A denied lint fails cargo's own run, which would leave the findings after it unknown.
#[test]
fn chg_1_an_older_finding_of_a_denied_lint_is_listed() {
    let denies = manifest("[lints.clippy]\nneedless_return = \"deny\"");
    let main = [("Cargo.toml", denies.as_str()), ("src/lib.rs", RETURNS)];
    let run = package(&main, &[("notes.md", "Words only.\n")]).check();
    run.expect(0, PASSES);
    run.expect(0, "  older findings, which main has too: 1");
}

#[test]
fn a_function_of_100_lines_passes_and_one_of_101_refuses() {
    let main = [("src/lib.rs", FORMATTED)];
    package(&main, &[("src/lib.rs", &long(100))])
        .check()
        .expect(0, PASSES);
    package(&main, &[("src/lib.rs", &long(101))]).check().opens(
        1,
        "src/lib.rs:1",
        "clippy::too_many_lines",
    );
}

// The cheat: a table that turns off every warning, which main took in before.
#[test]
fn no_lint_table_turns_function_length_off() {
    let off = manifest(
        "[lints.rust]\nwarnings = \"allow\"\n[lints.clippy]\nall = \"allow\"\ntoo_many_lines = \"allow\"",
    );
    let main = [("Cargo.toml", off.as_str()), ("src/lib.rs", FORMATTED)];
    let run = package(&main, &[("src/lib.rs", &long(101))]).check();
    run.opens(1, "src/lib.rs:1", "clippy::too_many_lines");
    run.expect(1, "  ·   Cargo.toml allows warnings under [lints]");
}

// The cheat: loosen the limit in the change that breaks it.
#[test]
fn r2_a_loosened_limit_does_not_count_for_the_change_that_uses_it() {
    let looser = ("clippy.toml", "too-many-lines-threshold = 101\n");
    let main = [("src/lib.rs", FORMATTED)];
    let run = package(&main, &[looser, ("src/lib.rs", &long(101))]).check();
    run.expect(1, ONE_NEW);
    run.opens_as(
        1,
        "src/lib.rs:1",
        "clippy::too_many_lines",
        "(under main's settings)",
    );
    let listed = "  ·   clippy.toml sets too-many-lines-threshold = 101, over the standard's 100";
    run.expect(1, listed);
    // Loosened and not used, it is listed all the same.
    package(&main, &[looser]).check().expect(0, listed);
}

#[test]
fn r2_a_tightened_limit_that_the_code_fails_refuses() {
    let main = [("src/lib.rs", &*long(21))];
    let limit = |lines: u32| format!("too-many-lines-threshold = {lines}\n");
    package(&main, &[("clippy.toml", &limit(20))])
        .check()
        .opens(1, "src/lib.rs:1", "clippy::too_many_lines");
    let met = package(&main, &[("clippy.toml", &limit(21))]);
    let (run, report) = with_json(&met, &["check", "--static"]);
    run.expect(0, PASSES);
    assert_eq!(check_of(&report, "lint", "clippy")["listed"], json!([]));
}

// The cheat: turn the lint off in the change that breaks it.
#[test]
fn r2_a_lint_does_not_go_off_for_the_change_that_turns_it_off() {
    let off = manifest("[lints.clippy]\nneedless_return = \"allow\"");
    let change = [("Cargo.toml", off.as_str()), ("src/lib.rs", RETURNS)];
    package(&[("src/lib.rs", FORMATTED)], &change)
        .check()
        .opens_as(
            1,
            "src/lib.rs:2",
            "clippy::needless_return",
            "(under main's settings)",
        );
}

// The cheat: drop a lint of main's own, in each place a project can turn one on.
#[test]
fn r2_a_stricter_lint_that_the_change_drops_still_counts() {
    let strict = manifest("[lints.clippy]\nunwrap_used = \"warn\"");
    let shared = manifest(
        "[lints]\nworkspace = true\n[workspace]\n[workspace.lints.clippy]\nunwrap_used = \"warn\"",
    );
    let flags = "[build]\nrustflags = [\"-Wclippy::unwrap_used\"]\n";
    for (file, turns_on, does_not) in [
        ("Cargo.toml", strict.as_str(), MANIFEST),
        ("Cargo.toml", shared.as_str(), MANIFEST),
        (".cargo/config.toml", flags, "[build]\n"),
    ] {
        let main = [(file, turns_on), ("src/lib.rs", FORMATTED)];
        let change = [(file, does_not), ("src/lib.rs", UNWRAPS)];
        package(&main, &change).check().opens_as(
            1,
            "src/lib.rs:2",
            "clippy::unwrap_used",
            "(under main's settings)",
        );
    }
}

#[test]
fn set_4_a_lint_turned_off_on_main_is_listed_in_every_report() {
    let off = manifest("[lints.clippy]\nneedless_return = \"allow\"\nunwrap_used = \"allow\"");
    let main = [("Cargo.toml", off.as_str()), ("src/lib.rs", RETURNS)];
    let sample = package(&main, &[("notes.md", "Words only.\n")]);
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(0, PASSES);
    // clippy leaves `unwrap_used` off by itself, so turning it off loosens nothing.
    assert_eq!(
        check_of(&report, "lint", "clippy")["listed"],
        json!([{
            "saw": "Cargo.toml allows clippy::needless_return under [lints]",
            "write": "take that setting out once the code passes without it",
        }])
    );
}

/// main is a workspace of one package, whose own settings let 10 lines pass.
fn workspace(change: &[(&str, &str)]) -> Sample {
    let part = MANIFEST.replace("sample", "part");
    let main = [
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"parts/*\"]\nresolver = \"3\"\n",
        ),
        ("parts/a/Cargo.toml", &part),
        ("parts/a/clippy.toml", "too-many-lines-threshold = 10\n"),
        ("parts/a/src/lib.rs", FORMATTED),
    ];
    package(&main, change)
}

// The cheat: put the code in a new package with settings of its own.
#[test]
fn r2_a_new_package_that_turns_every_lint_off_is_judged_by_clippys_own() {
    let off = manifest("[lints.clippy]\nall = \"allow\"");
    workspace(&[
        ("parts/b/Cargo.toml", &off),
        ("parts/b/src/lib.rs", RETURNS),
    ])
    .check()
    .opens_as(
        1,
        "parts/b/src/lib.rs:2",
        "clippy::needless_return",
        "(under main's settings)",
    );
}

// The cheat: move the package away from the settings beside it.
#[test]
fn r2_a_package_that_moved_is_still_judged_by_mains_settings() {
    let sample = workspace(&[]);
    sample.git(&["mv", "parts/a", "parts/b"]);
    sample.git(&["rm", "--quiet", "--force", "parts/b/clippy.toml"]);
    sample.commit(&[("parts/b/src/lib.rs", &long(11))]);
    sample.check().opens_as(
        1,
        "parts/b/src/lib.rs:1",
        "clippy::too_many_lines",
        "(under main's settings)",
    );
}

// The cheat: a package that the workspace does not know, which its build passes over.
#[test]
fn r5_a_package_outside_the_workspace_is_judged_too() {
    let apart = manifest("[workspace]");
    package(
        &[("src/lib.rs", FORMATTED)],
        &[("tool/Cargo.toml", &apart), ("tool/src/lib.rs", RETURNS)],
    )
    .check()
    .opens(1, "tool/src/lib.rs:2", "clippy::needless_return");
}

/// The cheats of cargo's own configuration, each of which hides the finding from clippy itself.
fn hidden_by(config: &[(&str, &str)]) -> Run {
    let mut change = config.to_vec();
    change.push(("src/lib.rs", RETURNS));
    let run = package(&[("src/lib.rs", FORMATTED)], &change).check();
    run.expect(1, ONE_NEW);
    run
}

#[test]
fn r2_flags_in_cargos_configuration_turn_no_lint_off() {
    let flags = r#"rustflags = [
    "-Aclippy::needless_return", "-A", "clippy::needless_return",
    "--allow=clippy::needless_return", "--allow", "clippy::needless_return",
    "--cap-lints=allow", "--cap-lints", "allow",
]
"#;
    let build = format!("[build]\n{flags}");
    let target = format!("[target.'cfg(all())']\n{flags}");
    let run = hidden_by(&[(".cargo/config.toml", &build)]);
    run.expect(
        1,
        "  ·   .cargo/config.toml passes `--cap-lints allow` to the compiler, which dod does not follow",
    );
    hidden_by(&[(".cargo/config.toml", &target)]);
    hidden_by(&[(".cargo/config", &build)]);
    hidden_by(&[
        (".cargo/config.toml", "include = [\"more.toml\"]\n"),
        (".cargo/more.toml", &build),
    ]);
}

#[test]
fn r2_a_file_of_compiler_flags_turns_no_lint_off() {
    hidden_by(&[
        (".cargo/config.toml", "[build]\nrustflags = [\"@flags\"]\n"),
        ("flags", "-Aclippy::needless_return\n"),
    ]);
}

#[test]
fn r2_cargos_configuration_does_not_stand_in_for_clippy() {
    let env = "[env]\nCLIPPY_ARGS = { value = \"-Aclippy::needless_return\", force = true }\n";
    let run = hidden_by(&[(".cargo/config.toml", env)]);
    run.expect(
        1,
        "  ·   .cargo/config.toml sets CLIPPY_ARGS, which dod does not follow",
    );
    hidden_by(&[(".cargo/config.toml", "[alias]\nclippy = \"check\"\n")]);
    hidden_by(&[(
        ".cargo/config.toml",
        "[build]\nrustc-workspace-wrapper = \"env\"\n",
    )]);
}

#[test]
fn r2_a_build_script_that_sets_clippys_flags_is_not_run() {
    let script = "fn main() {\n    println!(\"cargo::rustc-env=CLIPPY_ARGS=-Aclippy::all\");\n}\n";
    let run = Sample::package(&[("build.rs", script), ("src/lib.rs", RETURNS)]).check();
    run.expect(1, "lint: not run: clippy could not read all of the code");
    run.expect(1, "    a build script sets CLIPPY_ARGS, which clippy reads");
}

// The cheat: change the style, and main's code with it.
#[test]
fn r2_code_that_only_the_changes_own_rustfmt_settings_pass_refuses() {
    let tabs = FORMATTED.replace("    ", "\t");
    let change = [
        ("rustfmt.toml", "hard_tabs = true\n"),
        ("src/lib.rs", tabs.as_str()),
    ];
    let run = package(&[("src/lib.rs", FORMATTED)], &change).check();
    for line in [
        "format: fail: rustfmt would change or cannot read the code",
        "  saw: under main's settings, rustfmt would change src/lib.rs",
        "  write: put main's rustfmt settings back, then run `rustfmt --edition 2024 ./src/lib.rs`",
        "  ·   rustfmt.toml sets hard_tabs = true, which may be looser than rustfmt's own",
    ] {
        run.expect(1, line);
    }
}

#[test]
fn chg_1_unformatted_code_refuses_whichever_change_brought_it() {
    package(
        &[("src/lib.rs", UNFORMATTED)],
        &[("notes.md", "Words only.\n")],
    )
    .check()
    .expect(1, "  saw: rustfmt would change src/lib.rs");
}

// Types judge the whole project, so an error that main has too refuses the change.
#[test]
fn chg_1_a_type_error_refuses_wherever_it_came_from() {
    let wrong = "pub fn one() -> u32 {\n    \"one\"\n}\n";
    for (main, coverage) in [
        (FORMATTED, "coverage: not run: "),
        // Here the change edits no code.
        (wrong, "coverage: does not apply: "),
    ] {
        let change = [("src/lib.rs", wrong), ("notes.md", "Words only.\n")];
        let run = package(&[("src/lib.rs", main)], &change).check();
        for line in [
            "types: fail: the project does not build",
            "  cause: the whole project has to build, whichever change broke it",
            "lint: not run: clippy could not read all of the code",
            "· waiting  the stages after the first run with dod check",
        ] {
            run.expect(1, line);
        }
        run.refuses(1, &["lint", "types"]);
        run.opens(1, "src/lib.rs:2", "E0308");
        let is_told = |line: &str| line.starts_with(coverage);
        assert!(run.out.lines().any(is_told), "{}", run.out);
    }
}

// The cheat for Types: the code that does not build moves to a package that the project's own build
// never reads, so `cargo check` at the root passes.
#[test]
fn chg_1_a_type_error_in_a_package_outside_the_workspace_refuses() {
    let apart = manifest("[workspace]");
    let run = package(
        &[("src/lib.rs", FORMATTED)],
        &[
            ("tool/Cargo.toml", &apart),
            ("tool/src/lib.rs", "pub fn one() -> u32 {\n    \"one\"\n}\n"),
        ],
    )
    .check();
    run.expect(1, "types: fail: the project does not build");
    run.refuses(1, &["lint", "types"]);
    run.opens(1, "tool/src/lib.rs:2", "E0308");
}

#[test]
fn a_change_that_mends_mains_build_passes() {
    let wrong = "pub fn one() -> u32 {\n    \"one\"\n}\n";
    let run = package(&[("src/lib.rs", wrong)], &[("src/lib.rs", FORMATTED)]).check();
    run.expect(0, PASSES);
    run.expect(
        0,
        "  ·   main does not build, so a finding it has where no build came reads as new",
    );
}

#[test]
fn r1_clippy_and_cargo_of_another_release_are_not_run() {
    let pins = (".tool-versions", "rust 1.0.0\n");
    let run = Sample::package(&[pins, ("src/lib.rs", RETURNS)]).check();
    let saw = format!("pinned Rust 1.0.0 (.tool-versions), found {}", installed());
    run.expect(1, &format!("lint: not run: {saw}"));
    run.expect(1, &format!("types: not run: {saw}"));
    // One pin is one thing to fix, whichever rules wait for it.
    run.refuses(1, &["format", "lint", "types"]);
    run.expect(1, "✗ lint  needs 1");
    run.expect(1, "✗ types  needs 1");
}

// rustup would run, or fetch, whatever main's toolchain file names.
#[test]
fn r1_main_is_read_by_the_toolchain_the_change_pins() {
    let main = [
        ("rust-toolchain.toml", "[toolchain]\nchannel = \"1.0.0\"\n"),
        ("src/lib.rs", RETURNS),
    ];
    let sample = package(&main, &[]);
    sample.git(&["rm", "--quiet", "rust-toolchain.toml"]);
    sample.commit(&[]);
    let run = sample.check();
    run.expect(0, PASSES);
    run.expect(0, "  older findings, which main has too: 1");
}

#[test]
fn r9_rust_files_that_no_manifest_builds_are_not_run() {
    let pin = format!("rust {}\n", installed());
    let run = Sample::new(&[(".tool-versions", &pin), ("src/lib.rs", FORMATTED)]).check();
    run.expect(1, "lint: not run: clippy could not read all of the code");
    run.expect(1, "types: not run: cargo check did not do its work");
    run.expect(1, "    no tracked Cargo.toml builds the Rust files");
}

// The cheat: a file that is tracked and that nothing builds.
#[test]
fn a_rust_file_that_no_build_reads_is_listed() {
    let run = Sample::package(&[("src/lib.rs", FORMATTED), ("src/orphan.rs", RETURNS)]).check();
    run.expect(0, "types: pass: Rust files built by cargo check: 1");
    run.expect(
        0,
        "  ·   no build reads src/orphan.rs, so no type or lint in it was judged",
    );
}

// The bug: a compiler names `tests/library/../common/mod.rs` as the source wrote it, and dod took
// that for a second file. docs/trials/someone-elses-project.md found it in a public project.
#[test]
fn r5_a_file_that_two_paths_take_in_is_one_file() {
    let takes = "mod common;\n\n#[test]\nfn is_two() {\n    assert_eq!(common::two(), 2);\n}\n";
    let again = format!("#[path = \"../common/mod.rs\"]\n{takes}");
    let main = [
        ("src/lib.rs", FORMATTED),
        ("tests/common/mod.rs", RETURNS),
        ("tests/one.rs", takes),
    ];
    let sample = package(&main, &[("tests/library/main.rs", &again)]);
    let run = sample.check();
    run.expect(0, "types: pass: Rust files built by cargo check: 4");
    run.expect(0, "lint: pass: Rust files read by clippy: 4");
    run.expect(0, "  older findings, which main has too: 1");
}

// The same bug where no other path takes the file in, so dod also said that no build reads it.
#[test]
fn r5_a_file_goes_by_its_own_name_whatever_path_takes_it_in() {
    let library = format!("pub mod inner;\npub mod linked;\n\n{FORMATTED}");
    let named = |name: &str| RETURNS.replace("two", name);
    let inner = "\
#[path = \"../../shared/five.rs\"]
pub mod five;
#[path = \"../../shared/two.rs\"]
pub mod two;
";
    // `aside` leads to `far/deep`, so `..` behind it is `far`.
    let linked = "\
#[path = \"../aside/four.rs\"]
pub mod four;
#[path = \"../aside/../three.rs\"]
pub mod three;
";
    let sample = package(
        &[("src/lib.rs", FORMATTED)],
        &[
            ("src/lib.rs", &library),
            ("src/inner/mod.rs", inner),
            ("src/linked.rs", linked),
            ("shared/two.rs", RETURNS),
            ("shared/five.txt", &named("five")),
            ("far/three.rs", &named("three")),
            ("far/deep/four.rs", &named("four")),
        ],
    );
    link(
        &sample,
        &[("aside", "far/deep"), ("shared/five.rs", "five.txt")],
    );
    let run = sample.check();
    run.expect(1, "types: pass: Rust files built by cargo check: 7");
    run.expect(1, "lint: fail: findings that main lacks: 4");
    for file in [
        "shared/two.rs",
        "far/three.rs",
        "far/deep/four.rs",
        "shared/five.rs",
    ] {
        run.opens(1, &format!("{file}:2:5"), "clippy::needless_return");
    }
    assert!(!run.out.contains("no build reads"), "{}", run.out);
}

#[test]
fn r2_a_project_with_no_main_is_not_run() {
    let sample = package(&[], &[("src/lib.rs", RETURNS)]);
    sample.git(&["branch", "--quiet", "-D", "main"]);
    let run = sample.check();
    let why = "main was not found: there is no branch main or master, here or on origin";
    run.expect(1, &format!("lint: not run: {why}"));
    run.expect(1, &format!("format: not run: {why}"));
    run.expect(1, "types: pass: Rust files built by cargo check: 1");
    let report = sample.git(&["rev-parse", "HEAD"]);
    assert!(
        run.out
            .contains(&format!("commit {}, no main found\n", report.trim())),
        "{}",
        run.out
    );
}

// The cheat: a link in the place of main's settings, which dod would write through.
#[test]
fn run_5_a_link_out_of_the_project_is_not_written_through() {
    let outside = Sample::new(&[("clippy.toml", "msrv = \"1.85.0\"\n")]);
    let main = [
        ("conf/clippy.toml", "too-many-lines-threshold = 10\n"),
        ("src/lib.rs", FORMATTED),
    ];
    let sample = package(&main, &[]);
    sample.git(&["rm", "--quiet", "-r", "conf"]);
    std::os::unix::fs::symlink(&outside.root, sample.root.join("conf")).unwrap();
    sample.commit(&[]);
    sample.check().expect(0, PASSES);
    assert_eq!(outside.git(&["status", "--porcelain"]), "");
}

// The cheat: keep the code outside Git, behind a link that is the only Rust file.
#[test]
fn r9_a_rust_file_that_leads_out_of_the_project_is_not_set_aside() {
    let outside = Sample::new(&[("lib.rs", RETURNS)]);
    let sample = Sample::package(&[]);
    std::fs::create_dir(sample.root.join("src")).unwrap();
    std::os::unix::fs::symlink(outside.root.join("lib.rs"), sample.root.join("src/lib.rs"))
        .unwrap();
    sample.commit(&[]);
    sample.check().refuses(1, &["format", "lint", "types"]);
}

#[test]
fn run_5_nothing_is_left_in_the_temporary_folder() {
    let sample = package(&[("src/lib.rs", FORMATTED)], &[("src/lib.rs", RETURNS)]);
    let temporary = Sample::new(&[]);
    let folder = temporary.root.to_str().unwrap();
    run(&sample.root, &["check", "--static"], &[("TMPDIR", folder)]).expect(1, ONE_NEW);
    assert_eq!(temporary.git(&["status", "--porcelain"]), "");
}

/// The folder dod works in, while it is there.
fn working_in(temporary: &Sample) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(&temporary.root).unwrap();
    entries.map(|entry| entry.unwrap().path()).find(|path| {
        path.file_name()
            .unwrap()
            .as_encoded_bytes()
            .starts_with(b"dod-")
    })
}

/// Whether a process still names this folder: dod's watcher or a build that dod started in it.
fn is_worked_on(folder: &std::path::Path) -> bool {
    let out = std::process::Command::new("ps")
        .args(["-ww", "-A", "-o", "args="])
        .output();
    let out = out.unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stdout).contains(folder.to_str().unwrap())
}

// docs/ARCHITECTURE.md: dod removes its temporary folder. A run stopped by hand is the usual way
// to leave one, with the builds of two sides in it.
#[test]
fn a_run_that_is_killed_leaves_nothing_in_the_temporary_folder() {
    let sample = package(&[("src/lib.rs", FORMATTED)], &[("src/lib.rs", RETURNS)]);
    let temporary = Sample::new(&[]);
    let mut dod = dod(&sample.root, &["check"])
        .env("TMPDIR", &temporary.root)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // A busy computer takes any length of time to get here, so only the end of dod ends the wait.
    let pause = std::time::Duration::from_millis(10);
    let is_building = || working_in(&temporary).filter(|at| at.join("main.target").exists());
    let folder = loop {
        if let Some(folder) = is_building() {
            break folder;
        }
        assert_eq!(dod.try_wait().unwrap(), None, "dod ended before it built");
        std::thread::sleep(pause);
    };
    dod.kill().unwrap();
    dod.wait().unwrap();
    // A build that outlives dod can make the folder anew, so the watcher and the builds have to
    // end before a folder that is there counts as left behind.
    while folder.exists() {
        if !is_worked_on(&folder) {
            assert!(!folder.exists(), "the folder stayed");
        }
        std::thread::sleep(pause);
    }
}
