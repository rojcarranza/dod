//! Tells a `skip` of bats from a function of that name that the project has. It is the project's
//! only where that function surely reaches the call: an unrelated one in another script would
//! otherwise hide every skip that a helper holds.

use dod_core::Language;

use crate::marks::{Brought, Loaded};
use crate::sources::{Files, Read};

/// Takes the calls of a project's own `skip` out of the skips.
pub fn take_out(files: &mut Files) {
    let project = Project { files };
    // Without a test of bats no script can skip one.
    let has_tests = project.scripts().any(|(name, _)| is_bats(name));
    let of_bats: Vec<(String, Vec<bool>)> = project
        .scripts()
        .filter(|(_, read)| !read.source.skips.is_empty())
        .map(|(name, read)| {
            let calls = read.source.meanings.of_skips.iter();
            let is_of_bats = |before: &Vec<Brought>| has_tests && !project.is_own(name, before);
            (name.clone(), calls.map(is_of_bats).collect())
        })
        .collect();
    for (name, of_bats) in of_bats {
        if let Some(read) = files.get_mut(&name) {
            let mut of_bats = of_bats.into_iter();
            read.source.skips.retain(|_| of_bats.next() == Some(true));
        }
    }
}

pub fn is_bats(name: &str) -> bool {
    name.ends_with(".bats")
}

struct Project<'f> {
    files: &'f Files,
}

impl<'f> Project<'f> {
    fn scripts(&self) -> impl Iterator<Item = (&'f String, &'f Read)> {
        let files = self.files.iter();
        files.filter(|(_, read)| read.language == Language::Shell)
    }

    /// Whether a call of `skip` in a file is one of the project's, by what came before the call.
    fn is_own(&self, file: &str, before: &[Brought]) -> bool {
        self.gives(file, before, &mut Vec::new()) || self.comes_with_one(file, &mut Vec::new())
    }

    /// Whether one of these gives `skip` another meaning than that of bats.
    fn gives(&self, file: &str, brought: &[Brought], within: &mut Vec<String>) -> bool {
        brought.iter().any(|one| match one {
            Brought::Skip => true,
            Brought::File(loaded) => {
                let found = self.found(file, loaded);
                !found.is_empty() && found.iter().all(|name| self.holds_one(name, within))
            }
        })
    }

    /// Whether a file gives `skip` another meaning to whatever takes it in.
    fn holds_one(&self, file: &str, within: &mut Vec<String>) -> bool {
        // One that takes itself in brings nothing new.
        if within.iter().any(|outer| outer == file) {
            return false;
        }
        within.push(file.into());
        let read = self.files.get(file);
        let holds = read.is_some_and(|read| self.gives(file, &read.source.meanings.after, within));
        within.pop();
        holds
    }

    /// Whether a script is only ever taken in by files that give `skip` another meaning.
    fn comes_with_one(&self, file: &str, within: &mut Vec<String>) -> bool {
        if is_bats(file) || within.iter().any(|outer| outer == file) {
            return false;
        }
        within.push(file.into());
        let mut loading = self.scripts().filter(|(name, read)| {
            let mut loads = read.source.meanings.loads.iter();
            *name != file
                && loads.any(|loaded| match loaded {
                    Some(loaded) => self.found(name, loaded).contains(&file),
                    // A test may take in any script then.
                    None => is_bats(name),
                })
        });
        let mut has_one = |name: &String| {
            self.holds_one(name, &mut Vec::new()) || self.comes_with_one(name, within)
        };
        let is_first = loading.next().is_some_and(|(name, _)| has_one(name));
        let comes = is_first && loading.all(|(name, _)| has_one(name));
        within.pop();
        comes
    }

    /// The scripts that a path may stand for. Where a variable starts it, or a script went to
    /// another folder first, that is each one whose name ends like it.
    fn found(&self, from: &str, loaded: &Loaded) -> Vec<&'f str> {
        let path = &loaded.path;
        let names = if loaded.is_by_bats {
            vec![format!("{path}.bash"), path.clone()]
        } else {
            vec![path.clone()]
        };
        if loaded.is_whole {
            let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
            let base = if loaded.is_by_bats { folder } else { "" };
            let exact = names.iter().filter_map(|name| joined(base, name));
            let mut exact = exact.filter_map(|name| self.files.get_key_value(&name));
            if let Some((name, _)) = exact.next() {
                return vec![name];
            }
        }
        let ends: Vec<&str> = names
            .iter()
            .map(|name| name.rsplit_once("../").map_or(&**name, |(_, end)| end))
            .map(|name| name.trim_start_matches("./"))
            .collect();
        let is_one = |file: &str| {
            let before = |end: &&str| file.strip_suffix(*end);
            let mut before = ends.iter().filter_map(before);
            before.any(|before| before.is_empty() || before.ends_with('/'))
        };
        let names = self.scripts().map(|(name, _)| name.as_str());
        names.filter(|name| is_one(name)).collect()
    }
}

/// A path from the project's root. `None` where it leads out of the project.
pub fn joined(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if path.starts_with('/') {
        return None;
    }
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}
