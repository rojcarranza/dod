//! The files that a change only lays out anew. Each holds, byte for byte, what the pinned formatter
//! makes of main's copy under the change's settings, so none of it is the change's own code. Main's
//! formatter settings judge every other file, and Coverage counts no line of these as changed.

use std::collections::{BTreeMap, BTreeSet};

use dod_core::is_relaid;

use crate::contents::moved;
use crate::sides::{Sides, Tree, put};

/// rustfmt may change what it wrote itself, and settles after a run or two. One that never does
/// would keep dod here.
const MOST_RUNS: usize = 4;

/// A file that the change edits.
struct Edited {
    own: Vec<u8>,
    /// Main's copy, and after each run what the formatter made of it.
    made: Vec<u8>,
}

/// Those of `files` that hold only main's code, laid out as the change's settings ask. `format`
/// lays out the files that it is given, at their places in a copy of the change.
pub fn read(
    sides: &Sides,
    files: &[String],
    copy: &str,
    format: impl Fn(&Tree, &[String]),
) -> Result<BTreeSet<String>, String> {
    let Ok(main) = &sides.main else {
        return Ok(BTreeSet::new());
    };
    let on_main = moved(main.renames.clone());
    let mut relaid = BTreeSet::new();
    let mut edited: BTreeMap<String, Edited> = BTreeMap::new();
    for name in files {
        let own = held(&sides.change.tree, name);
        let mains = held(&main.side.tree, on_main.get(name).unwrap_or(name));
        match (own, mains) {
            // Where the formatter would change it, the change's own settings refuse it.
            (Some(own), Some(made)) if own == made => {
                relaid.insert(name.clone());
            }
            (Some(own), Some(made)) => {
                edited.insert(name.clone(), Edited { own, made });
            }
            _ => {}
        }
    }
    if edited.is_empty() {
        return Ok(relaid);
    }
    let tree = sides.copy_of_change(copy)?;
    for (name, file) in &edited {
        put(&tree.root, name, &file.made)?;
    }
    // One that did not take main's text would be compared with the change's own.
    edited.retain(|name, file| held(&tree, name).as_ref() == Some(&file.made));
    for _ in 0..MOST_RUNS {
        let names: Vec<String> = edited.keys().cloned().collect();
        if names.is_empty() {
            break;
        }
        format(&tree, &names);
        edited.retain(|name, file| {
            let made = held(&tree, name);
            if is_relaid(&file.own, made.as_deref()) {
                relaid.insert(name.clone());
                return false;
            }
            let Some(made) = made.filter(|made| *made != file.made) else {
                return false;
            };
            file.made = made;
            true
        });
    }
    Ok(relaid)
}

/// The text of a file, and none for a link, since what it leads to is a file of its own.
fn held(tree: &Tree, name: &str) -> Option<Vec<u8>> {
    let path = tree.root.join(name);
    let is_file = path
        .symlink_metadata()
        .is_ok_and(|found| found.file_type().is_file());
    is_file.then(|| std::fs::read(&path).ok()).flatten()
}
