//! The files that a change only lays out anew. Each holds, byte for byte, what the pinned formatter
//! makes of main's copy under the change's settings, so none of it is the change's own code. Main's
//! formatter settings judge every other file, and Coverage counts no line of these as changed.
//! With another formatter than the pinned one Format is not run, so the change does not pass.

use std::collections::{BTreeMap, BTreeSet};

use dod_core::is_relaid;

use crate::contents::moved;
use crate::sides::{Sides, Tree};

/// A formatter may change what it wrote itself. With `max_width = 60` rustfmt does so for 15 of
/// 5,000 files of published packages, each settled after two runs. One that never settles would keep
/// dod here.
const MOST_RUNS: usize = 4;

/// What files hold, by their names in the change.
pub type Texts = BTreeMap<String, Vec<u8>>;

/// One text on both sides, and its name on main.
struct Beside<'a> {
    old: &'a str,
    own: Vec<u8>,
    mains: Vec<u8>,
}

/// Those of `files` that hold only main's code, laid out as the change's settings ask.
///
/// `on_main` are the files that the formatter read as code there, so a text that turns into code is
/// not among those. `lay_out` gives what the formatter makes of each text at its file's place in the
/// change, without those that it cannot read, and writes to none of dod's copies, where it could
/// reach the change's own code before a check does. `is_same_code` compares the text of a file on
/// main, by its name there, with the change's, for a formatter that also writes other code.
pub fn read(
    sides: &Sides,
    files: &[String],
    on_main: &BTreeSet<String>,
    lay_out: impl Fn(&Texts) -> Texts,
    is_same_code: impl Fn(&str, &[u8], &[u8]) -> bool,
) -> BTreeSet<String> {
    let Ok(main) = &sides.main else {
        return BTreeSet::new();
    };
    let old_names = moved(main.renames.clone());
    let read = |tree: &Tree, name: &str| std::fs::read(tree.root.join(name)).ok();
    let beside = |name: &String| {
        let old = old_names.get(name).unwrap_or(name);
        let old = on_main.get(old)?;
        Some(Beside {
            old,
            own: read(&sides.change.tree, name)?,
            mains: read(&main.side.tree, old)?,
        })
    };
    let all: BTreeMap<&String, Beside> = files
        .iter()
        .filter_map(|name| Some((name, beside(name)?)))
        .collect();
    // Where the formatter would change main's text, the change's own settings refuse it.
    let (same, edited): (Vec<_>, Vec<_>) = all.iter().partition(|(_, file)| file.own == file.mains);
    let mut relaid: BTreeSet<String> = same.into_iter().map(|(name, _)| (*name).clone()).collect();
    let texts = edited.into_iter();
    let mut texts: Texts = texts
        .map(|(name, file)| ((*name).clone(), file.mains.clone()))
        .collect();
    for _ in 0..MOST_RUNS {
        if texts.is_empty() {
            break;
        }
        let mut left = Texts::new();
        for (name, made) in lay_out(&texts) {
            let Beside { old, own, mains } = &all[&name];
            if is_relaid(own, Some(&made)) {
                if is_same_code(old, mains, own) {
                    relaid.insert(name);
                }
            } else if texts[&name] != made {
                left.insert(name, made);
            }
        }
        texts = left;
    }
    relaid
}

/// For a formatter that lays out one text at a time.
pub fn each(lay_out: impl Fn(&str, &[u8]) -> Option<Vec<u8>>) -> impl Fn(&Texts) -> Texts {
    move |texts| {
        let made = texts.iter();
        made.filter_map(|(name, text)| Some((name.clone(), lay_out(name, text)?)))
            .collect()
    }
}
