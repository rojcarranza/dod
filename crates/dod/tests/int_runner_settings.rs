//! Pieces 50 and 70 of the build plan: what a change sets in a test runner, or hands to one, that hides a
//! failing test or has it try less (SET-3, SET-4, SET-6). Each cheat that the attack of
//! docs/trials/attack.md got past the gate has its sample here, with the easiest ways to write it
//! another way (TST-3).

mod common;
mod gate;
mod json;
mod layers;
mod tested;

use std::os::unix::fs::symlink;

use common::*;
use gate::gate;
use json::{check_of, with_json};
use layers::{layer, row, table};
use serde_json::{Value, json};
use tested::{DOUBLE, pins, tested};

/// What `cargo generate-lockfile` writes for the manifest of a package that needs no other.
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"sample\"\nversion = \"0.1.0\"\n";
/// Leaves out the test that `with_test` adds.
const FILTER: &str = "[profile.default]\ndefault-filter = \"not test(holds)\"\n";

/// The code of a sample, with one more unit test of this body.
fn with_test(body: &str) -> String {
    format!(
        "{DOUBLE}\n#[cfg(test)]\nmod more {{\n    #[test]\n    fn holds() {{\n        {body}\n    }}\n}}\n"
    )
}

/// Adds links to the change, each from its own name to the place it leads to.
fn link(sample: &Sample, links: &[(&str, &str)]) {
    for (from, to) in links {
        let from = sample.root.join(from);
        std::fs::create_dir_all(from.parent().unwrap()).unwrap();
        symlink(to, from).unwrap();
    }
    sample.commit(&[]);
}

/// What the report lists of the settings of the runners, which stands under the first layer.
fn listed(sample: &Sample) -> Vec<String> {
    let (_, report) = with_json(sample, &["check", "--static"]);
    let first = check_of(&report, "tests run", "dod");
    let listed = first["listed"].as_array().unwrap().iter();
    let saw = |listed: &Value| listed["saw"].as_str().unwrap().to_string();
    listed.map(saw).collect()
}

// Row 18 of docs/wrong-passes.md. The test is one of main's, which the change breaks and leaves out.
// The lines of a new one that never runs would stop the change at coverage too.
#[test]
fn r1_settings_behind_a_linked_folder_leave_out_no_failing_test() {
    let (pins, holds) = (pins(), with_test("assert_eq!(super::double(1000), 2000);"));
    let fails = holds.replace("n) * 2", "n) * 2 + u64::from(n == 1000)");
    let main = [
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", LAYERS),
        ("Cargo.toml", MANIFEST),
        ("Cargo.lock", LOCK),
        ("src/lib.rs", &holds),
    ];
    let change = [("settings/nextest.toml", FILTER), ("src/lib.rs", &fails)];
    let sample = Sample::beside(&main, &change);
    link(&sample, &[(".config", "settings")]);
    let run = gate(&sample);
    for line in [
        "tests run, unit: fail: tests that failed: sample more::holds",
        "  ·   settings/nextest.toml sets default-filter, which dod does not follow",
    ] {
        run.expect(1, line);
    }
}

// The link is the file itself, one of two on the way, or a folder above; or two lead to one file.
#[test]
fn r1_no_link_to_the_settings_of_a_runner_hides_them() {
    for (file, links) in [
        (
            "shared/runner.toml",
            &[(".config/nextest.toml", "../shared/runner.toml")][..],
        ),
        ("b/nextest.toml", &[(".config", "a"), ("a", "b")]),
        ("tools/own/.config/nextest.toml", &[("own", "tools/own")]),
        (
            "settings/nextest.toml",
            &[(".config", "settings"), ("tool/.config", "../settings")],
        ),
    ] {
        let sample = Sample::package(&[("src/lib.rs", FORMATTED), (file, FILTER)]);
        link(&sample, links);
        let saw = format!("{file} sets default-filter, which dod does not follow");
        assert_eq!(listed(&sample), [saw]);
    }
}

// CHG-4: a retry refuses there as it does in a plain file.
#[test]
fn honest_tests_refuse_a_retry_behind_a_linked_folder() {
    let retries = "[profile.default]\nretries = 2\n";
    let sample = Sample::package(&[
        ("src/lib.rs", FORMATTED),
        ("settings/nextest.toml", retries),
    ]);
    link(&sample, &[(".config", "settings")]);
    sample.check().expect(
        1,
        "   1  settings/nextest.toml  sets profile.default.retries = 2, which has a test that failed \
         run again",
    );
}

// Row 19. SET-4: what is looser than the standard is listed in every report until it is back, so
// also in one that refuses.
#[test]
fn tests_that_are_built_for_release_are_listed_until_they_are_not() {
    let pins = pins();
    let of = |options: &str| {
        let command = format!("cargo nextest run --test 'int_*'{options}");
        table(LAYERS, &[("integration", &row("integration", &command))])
    };
    let overflows = with_test("assert_eq!(std::hint::black_box(u8::MAX) + 1, 0);");
    for (main, change, code, profile) in [
        (
            "",
            " --release",
            &*overflows,
            "`release` profile, unlike on main",
        ),
        ("", " -r", UNFORMATTED, "`release` profile, unlike on main"),
        (
            "",
            " --cargo-profile=bench",
            FORMATTED,
            "`bench` profile, unlike on main",
        ),
        (
            " -r",
            " --cargo-profile release",
            FORMATTED,
            "`release` profile, as on main",
        ),
        (" --release", "", FORMATTED, ""),
        ("", " --cargo-profile dev", FORMATTED, ""),
        ("", " --cargo-profile test", FORMATTED, ""),
    ] {
        let sample = Sample::beside(
            &[
                (".tool-versions", &pins),
                ("AGENTS.md", &of(main)),
                ("Cargo.toml", MANIFEST),
                ("src/lib.rs", DOUBLE),
            ],
            &[("AGENTS.md", &of(change)), ("src/lib.rs", code)],
        );
        let expected = format!(
            "the integration layer builds its tests with cargo's {profile}, so one that fails only \
             in a debug build may pass"
        );
        let expected = if profile.is_empty() {
            vec![]
        } else {
            vec![expected]
        };
        assert_eq!(listed(&sample), expected, "from {main:?} to {change:?}");
    }
}

// Row 29. SET-4, as for a layer's command above. A test of an overflow fails in each of these builds
// but the last three.
#[test]
fn build_settings_that_hide_a_failing_test_are_listed_until_they_do_not() {
    let pins = pins();
    let overflows = with_test("assert_eq!(std::hint::black_box(u8::MAX) + 1, 0);");
    let (config, manifest) = (".cargo/config.toml", "Cargo.toml");
    let off = "[profile.test]\noverflow-checks = false\n";
    let on =
        "[profile.test]\nopt-level = 0\noverflow-checks = true\n[profile.release]\nopt-level = 3\n";
    for (file, main, change, expected) in [
        (
            manifest,
            "",
            off,
            &["Cargo.toml sets profile.test.overflow-checks = false, unlike on main"][..],
        ),
        (
            manifest,
            off,
            off,
            &["Cargo.toml sets profile.test.overflow-checks = false, as on main"],
        ),
        (
            manifest,
            "",
            "[profile.dev]\ndebug-assertions = false\nopt-level = 's'\n",
            &[
                "Cargo.toml sets profile.dev.debug-assertions = false, unlike on main",
                "Cargo.toml sets profile.dev.opt-level = \"s\", unlike on main",
            ],
        ),
        (
            manifest,
            "",
            "[profile.dev.package.'*']\nopt-level = 3\n",
            &["Cargo.toml sets profile.dev.package.\"*\".opt-level = 3, unlike on main"],
        ),
        (
            manifest,
            "",
            "[profile.test]\ninherits = 'fast'\n[profile.fast]\ninherits = 'release'\n",
            &["Cargo.toml sets profile.fast.inherits = \"release\", unlike on main"],
        ),
        (
            config,
            "",
            off,
            &[".cargo/config.toml sets profile.test.overflow-checks = false, unlike on main"],
        ),
        (
            config,
            "",
            "[build]\nrustflags = '-C overflow-checks=off -O'\n",
            &[
                ".cargo/config.toml passes `-C overflow-checks=off` to the compiler, unlike on main",
                ".cargo/config.toml passes `-O` to the compiler, unlike on main",
            ],
        ),
        (
            config,
            "",
            "[target.'cfg(all())']\nrustflags = ['-gCoverflow_checks=n', '--codegen', 'opt-level=1']\n",
            &[
                ".cargo/config.toml passes `-C overflow_checks=n` to the compiler, unlike on main",
                ".cargo/config.toml passes `-C opt-level=1` to the compiler, unlike on main",
            ],
        ),
        (manifest, off, "", &[]),
        (manifest, "", on, &[]),
        (
            config,
            "",
            "[build]\nrustflags = '-g -C overflow-checks=on -C opt-level=0 -C target-cpu=native'\n",
            &[],
        ),
    ] {
        let of = |settings: &str| match file {
            "Cargo.toml" => format!("{MANIFEST}{settings}"),
            _ => settings.to_string(),
        };
        let (main_file, change_file) = (of(main), of(change));
        let sample = Sample::beside(
            &[
                (".tool-versions", &pins),
                ("Cargo.toml", MANIFEST),
                ("src/lib.rs", DOUBLE),
                (file, &main_file),
            ],
            &[(file, &change_file), ("src/lib.rs", &overflows)],
        );
        let expected: Vec<String> = expected
            .iter()
            .map(|saw| format!("{saw}, so a test that fails only in a debug build may pass"))
            .collect();
        assert_eq!(
            listed(&sample),
            expected,
            "{file} from {main:?} to {change:?}"
        );
    }
}

/// A test of this many inputs, of a property that only the largest number breaks.
fn property(name: &str, cases: usize) -> String {
    format!(
        "
#[test]
fn {name}() {{
    let config = Config {{
        cases: {cases},
        ..Config::default()
    }};
    let fits = |n| {{
        prop_assert!(sample::double(n) < 8_589_934_590);
        Ok(())
    }};
    TestRunner::new(config).run(&any::<u32>(), fits).unwrap();
}}
"
    )
}

/// Has cargo-nextest finish the test whose name comes last before the others.
const LAST_FIRST: &str = "\
[profile.default]
test-threads = 1

[[profile.default.overrides]]
filter = \"test(=one_short)\"
priority = 100
";

// Row 20. RUN-3: the report names the tests in one order, whichever of them finishes first.
#[test]
fn r13_a_property_test_that_gives_itself_fewer_than_256_inputs_is_refused() {
    let uses = "use proptest::prelude::*;\nuse proptest::test_runner::{Config, TestRunner};\n";
    let tests = [("one", 1), ("one_short", 255), ("enough", 256)];
    let tests = tests.map(|(name, cases)| property(name, cases)).concat();
    let sample = tested(&[
        (".config/nextest.toml", LAST_FIRST),
        ("tests/prop_own.rs", &format!("{uses}{tests}")),
    ]);
    let (run, report) = with_json(&sample, &["check"]);
    run.expect(
        1,
        "tests run, property: fail: tests that ran on fewer than 256 generated inputs: \
         sample::prop_own one (1), sample::prop_own one_short (255)",
    );
    let property = layer(&report, "property");
    assert_eq!(
        (&property["passed"], &property["failed"]),
        (&json!(2), &json!(2))
    );
}
