//! Tells the files that hold tests alone from the product's own.

use std::path::Path;

use dod_core::{File, Language};
use toml::Value;

use crate::sides::Tree;
use crate::{languages, toml_text};

pub struct TestFiles {
    /// The folder of each package of Rust.
    packages: Vec<String>,
    /// Whether the product may take in code from a folder of tests. dod does not follow which, so no
    /// file of Rust is then one of tests alone.
    is_shared: bool,
}

impl TestFiles {
    pub fn new(tree: &Tree, tracked: &[File]) -> Self {
        let manifests = tracked.iter().map(|file| file.path.as_str());
        let manifests: Vec<&str> = manifests
            .filter(|path| Path::new(path).file_name().is_some_and(|n| n == MANIFEST))
            .collect();
        let read = |name: &str| {
            let text = std::fs::read(tree.root.join(name)).unwrap_or_default();
            String::from_utf8_lossy(&text).into_owned()
        };
        let folder = |path: &&str| path.trim_end_matches(MANIFEST).trim_end_matches('/').into();
        let mut files = Self {
            packages: manifests.iter().map(folder).collect(),
            is_shared: false,
        };
        let sources = languages::only(Language::Rust, tracked);
        let mut products = sources.iter().filter(|name| !files.is_rust_test(name));
        files.is_shared = manifests.iter().any(|name| builds_tests(&read(name)))
            || products.any(|name| names_tests(&read(name)));
        files
    }

    pub fn holds(&self, language: Language, name: &str) -> bool {
        match language {
            Language::Rust => !self.is_shared && self.is_rust_test(name),
            Language::Shell => {
                let mut folders = Path::new(name).parent().into_iter().flatten();
                name.ends_with(".bats") || folders.any(|folder| folder == "test" || folder == TESTS)
            }
            // `languages::TESTED` leaves Python out, so no rule on tests asks for its files.
            Language::Python => false,
        }
    }

    /// Whether the file stands in the folder `tests` of its package, which cargo builds for tests
    /// alone.
    fn is_rust_test(&self, name: &str) -> bool {
        let name = Path::new(name);
        let packages = self.packages.iter();
        let inside = packages.filter_map(|package| name.strip_prefix(package).ok());
        // The nearest package leaves the shortest path.
        let nearest = inside.min_by_key(|path| path.components().count());
        nearest.is_some_and(|path| path.starts_with(TESTS))
    }
}

const MANIFEST: &str = "Cargo.toml";
const TESTS: &str = "tests";

/// Whether a source takes in a file by a path with a folder of tests in it.
fn names_tests(text: &str) -> bool {
    text.match_indices(TESTS).any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + TESTS.len()..]);
        before.ends_with(['/', '"']) && after.starts_with(['/', '"']) && takes_in(before)
    })
}

/// Whether the name at the end of this text stands where one takes in code: after `include!`, whose
/// name may be put together over a few lines, or after a `path`, in Rust or in a manifest.
fn takes_in(before: &str) -> bool {
    let mut lines = before.rsplit('\n');
    let is_path = lines.next().is_some_and(|line| {
        let line = line.trim_start();
        let is_attribute = line.starts_with("#[") || line.starts_with("path");
        is_attribute && line.contains("path")
    });
    is_path
        || before
            .rsplit('\n')
            .take(LINES)
            .any(|line| line.contains("include!"))
}

/// How far above a name its `include!` may stand.
const LINES: usize = 5;

/// Whether a manifest builds something else than a test from a folder of tests. One that cannot be
/// read may.
fn builds_tests(text: &str) -> bool {
    let Ok(manifest) = toml_text::table(text) else {
        return true;
    };
    let one = |target: &Value| {
        let path = target.get("path").and_then(Value::as_str);
        path.is_some_and(|path| Path::new(path).iter().any(|part| part == TESTS))
    };
    ["lib", "bin", "example", "bench"].iter().any(|kind| {
        let targets = manifest.get(*kind);
        targets.is_some_and(|target| match target {
            Value::Array(targets) => targets.iter().any(one),
            target => one(target),
        })
    })
}
