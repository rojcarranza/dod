//! A sample whose tests dod can run.

use std::process::Command;

use crate::common::{LAYERS, MANIFEST, Sample, installed};

/// Rust with a unit test, 10 lines of code. The files after it hold 4, 4, 7 and 8.
pub const DOUBLE: &str = "\
pub fn double(n: u32) -> u64 {
    u64::from(n) * 2
}

#[cfg(test)]
mod tests {
    #[test]
    fn doubles_two() {
        assert_eq!(super::double(2), 4);
    }
}
";
pub const END_TO_END: &str = "\
#[test]
fn doubles_four() {
    assert_eq!(sample::double(4), 8);
}
";
pub const INTEGRATION: &str = "\
#[test]
fn doubles_three() {
    assert_eq!(sample::double(3), 6);
}
";
pub const PROPERTY: &str = "\
use proptest::prelude::*;

proptest! {
    #[test]
    fn doubles_any(n in any::<u32>()) {
        prop_assert_eq!(sample::double(n), u64::from(n) + u64::from(n));
    }
}
";
pub const FUZZ: &str = "\
#[test]
fn doubles_what_comes_in() {
    bolero::check!().for_each(|bytes: &[u8]| {
        for byte in bytes {
            assert_eq!(sample::double((*byte).into()) % 2, 0);
        }
    });
}
";
const MAKERS: &str = "
[dev-dependencies]
bolero = { version = \"0.13\", default-features = false, features = [\"std\"] }
proptest = { version = \"1\", default-features = false, features = [\"std\"] }
";
/// What `cargo generate-lockfile` writes for a package that asks for both.
const LOCK: &str = include_str!("sample.lock");

/// main holds a package with one test in each layer of cargo-nextest, all of which pass, and the
/// branch adds `change`. The property test needs proptest itself and the fuzz test bolero, whose
/// builds take seconds. The models wait for the merge, so dod reads their configs and starts nothing.
pub fn tested(change: &[(&str, &str)]) -> Sample {
    tested_beside(&[], change)
}

/// The same, where `on_main` adds to main's files or stands in for some.
pub fn tested_beside(on_main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let (pins, manifest) = (pins(), manifest());
    let mut main = vec![
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", LAYERS),
        ("Cargo.toml", &manifest),
        ("Cargo.lock", LOCK),
        ("src/lib.rs", DOUBLE),
        ("tests/e2e_double.rs", END_TO_END),
        ("tests/int_double.rs", INTEGRATION),
        ("tests/prop_double.rs", PROPERTY),
        ("tests/fuzz_double.rs", FUZZ),
        ("models/Sync.cfg", include_str!("../models/Sync.cfg")),
        (
            "models/Sync.broken.cfg",
            include_str!("../models/Sync.broken.cfg"),
        ),
    ];
    main.extend_from_slice(on_main);
    Sample::beside(&main, change)
}

/// The manifest of a package whose tests make their inputs.
pub fn manifest() -> String {
    format!("{MANIFEST}{MAKERS}")
}

/// Pins of the programs on this computer that run a sample's tests and note what they reached.
pub fn pins() -> String {
    format!(
        "rust {}\ncargo-nextest {}\ncargo-llvm-cov {}\n",
        installed(),
        nextest(),
        llvm_cov()
    )
}

/// The release of the cargo-nextest that runs these samples.
pub fn nextest() -> String {
    subcommand("nextest")
}

/// The release of the cargo-llvm-cov here.
pub fn llvm_cov() -> String {
    subcommand("llvm-cov")
}

/// The release of the program that adds a command to cargo.
pub fn subcommand(name: &str) -> String {
    let program = format!("cargo-{name}");
    let out = Command::new(&program).args([name, "--version"]).output();
    let out = out.unwrap_or_else(|why| panic!("the samples need {program}: {why}"));
    assert!(out.status.success(), "{out:?}");
    let printed = String::from_utf8(out.stdout).unwrap();
    printed.split_whitespace().nth(1).unwrap().to_string()
}
