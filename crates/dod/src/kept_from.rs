//! Tells a `# shellcheck source=` that keeps shellcheck from a script of the project from one that
//! says where that script is. shellcheck finds nothing that the hidden script brings about, such as
//! a variable that needs quotes. It asks for the directive itself where it cannot find a script, so
//! one above a script that the project does not have silences nothing.

use std::collections::BTreeSet;

use dod_core::Language;

use crate::marks::Told;
use crate::sides::Tree;
use crate::sources::Files;

/// Adds each directive that hides a script to the silenced checks.
pub fn silence(files: &mut Files, tree: &Tree) {
    let shell = files.iter();
    let shell = shell.filter(|(_, read)| read.language == Language::Shell);
    let project = Project {
        scripts: shell.map(|(name, _)| name.clone()).collect(),
        tree,
    };
    for (name, read) in files {
        let source = &mut read.source;
        let mut told = std::mem::take(&mut source.told);
        told.retain(|told| project.is_hidden(name, told));
        if told.is_empty() {
            continue;
        }
        for Told { place, .. } in told {
            if !source.silenced.contains(&place) {
                source.silenced.push(place);
            }
        }
        source.silenced.sort_by_key(|place| place.at);
    }
}

struct Project<'a> {
    scripts: BTreeSet<String>,
    tree: &'a Tree,
}

impl Project<'_> {
    fn is_hidden(&self, script: &str, told: &Told) -> bool {
        let read = self.found(&told.loaded.path);
        if read.is_empty() {
            return false;
        }
        let (folder, named) = match told.named.strip_prefix("SCRIPTDIR/") {
            Some(named) => (
                script.rsplit_once('/').map_or("", |(folder, _)| folder),
                named,
            ),
            None => ("", &*told.named),
        };
        // shellcheck looks there first, and then in each `source-path`, which may be any folder.
        match self.opened(folder, named) {
            Some(first) => !read.contains(&first),
            None => read.is_disjoint(&self.found(named)),
        }
    }

    /// The scripts that a path may lead to. The script that takes one in may go to another folder
    /// first, or have a variable name it, so that is each one with this path from some folder.
    fn found(&self, path: &str) -> BTreeSet<String> {
        let folders = self.tree.folders().into_iter();
        let folders = folders.filter_map(|folder| folder.to_str());
        folders
            .filter_map(|folder| self.opened(folder, path))
            .filter(|name| self.scripts.contains(name))
            .collect()
    }

    /// The file of the project at a path from one of its folders. shellcheck takes a path from the
    /// computer's root for one from the project's too.
    fn opened(&self, folder: &str, path: &str) -> Option<String> {
        let path = path.trim_start_matches('/');
        self.tree.real_name(&self.tree.root.join(folder).join(path))
    }
}
