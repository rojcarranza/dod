//! Finds the files that Rust code takes in as code whatever they are called, by `include!` or by a
//! module's `path`. A change could otherwise keep its code out of what dod reads.

use std::path::Path;

use dod_core::{File, Language};

use crate::languages;
use crate::sides::Tree;

pub struct Included<'a> {
    tree: &'a Tree,
    tracked: &'a [File],
    /// Every tracked Rust file and `Cargo.toml`, read once a file asks.
    texts: Option<Vec<String>>,
}

impl<'a> Included<'a> {
    pub fn new(tree: &'a Tree, tracked: &'a [File]) -> Self {
        Self {
            tree,
            tracked,
            texts: None,
        }
    }

    pub fn holds(&mut self, name: &str) -> bool {
        let Some(name) = Path::new(name).file_name().and_then(|name| name.to_str()) else {
            return false;
        };
        let named = format!("{name}\"");
        self.texts().iter().any(|text| {
            let mut places = text.match_indices(&named);
            places.any(|(at, _)| takes_in(&text[..at]))
        })
    }

    fn texts(&mut self) -> &[String] {
        let (tree, tracked) = (self.tree, self.tracked);
        self.texts.get_or_insert_with(|| {
            let manifests = tracked.iter().map(|file| &file.path);
            let manifests = manifests.filter(|path| {
                Path::new(path)
                    .file_name()
                    .is_some_and(|name| name == "Cargo.toml")
            });
            let mut files = languages::only(Language::Rust, tracked);
            files.extend(manifests.cloned());
            let texts = files.iter().map(|file| std::fs::read(tree.root.join(file)));
            let texts = texts.flatten();
            texts
                .map(|text| String::from_utf8_lossy(&text).into_owned())
                .collect()
        })
    }
}

/// Whether the name at the end of this text stands where one takes in code: after `include!`, whose
/// name may be put together over a few lines, or after a `path`, in Rust or in a manifest.
pub fn takes_in(before: &str) -> bool {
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
