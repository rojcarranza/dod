//! The files that a change only lays out anew. Each holds, byte for byte, what the pinned formatter
//! makes of main's copy under the change's settings, so none of it is the change's own code. Main's
//! formatter settings judge every other file, and Coverage counts no line of these as changed.
//! With another formatter than the pinned one Format is not run, so the change does not pass.

use std::collections::BTreeSet;

use dod_core::is_relaid;

use crate::contents::moved;
use crate::sides::{Sides, Tree};

/// rustfmt may change what it wrote itself. With `max_width = 60` it does so for 15 of 5,000 files
/// of published packages, each settled after two runs. One that never settles would keep dod here.
const MOST_RUNS: usize = 4;

/// Those of `files` that hold only main's code, laid out as the change's settings ask.
///
/// `on_main` are the files that were code in the same language there, so that a text which was none
/// is judged once it turns into code. `lay_out` gives what the formatter makes of a
/// text at a file's place in the change, and writes to none of dod's copies, where it could reach
/// the change's own code before a check does. `is_same_code` compares a file with the one it was on
/// main, for a formatter that also writes other code.
pub fn read(
    sides: &Sides,
    files: &[String],
    on_main: &BTreeSet<String>,
    lay_out: impl Fn(&str, &[u8]) -> Option<Vec<u8>>,
    is_same_code: impl Fn(&str, &str) -> bool,
) -> BTreeSet<String> {
    let Ok(main) = &sides.main else {
        return BTreeSet::new();
    };
    let old_names = moved(main.renames.clone());
    let is_only_moved = |name: &&String| {
        let old = old_names.get(*name).unwrap_or(name);
        if !on_main.contains(old) {
            return false;
        }
        let own = held(&sides.change.tree, name);
        let mains = held(&main.side.tree, old);
        let (Some(own), Some(mains)) = (own, mains) else {
            return false;
        };
        // Where the formatter would change main's text, the change's own settings refuse it.
        own == mains || is_made(&own, mains, |text| lay_out(name, text)) && is_same_code(name, old)
    };
    files.iter().filter(is_only_moved).cloned().collect()
}

fn is_made(own: &[u8], mut text: Vec<u8>, lay_out: impl Fn(&[u8]) -> Option<Vec<u8>>) -> bool {
    for _ in 0..MOST_RUNS {
        let made = lay_out(&text);
        if is_relaid(own, made.as_deref()) {
            return true;
        }
        match made {
            Some(made) if made != text => text = made,
            _ => return false,
        }
    }
    false
}

/// The text of a file, and none for a link, since what it leads to is a file of its own.
fn held(tree: &Tree, name: &str) -> Option<Vec<u8>> {
    let path = tree.root.join(name);
    let is_file = path
        .symlink_metadata()
        .is_ok_and(|found| found.file_type().is_file());
    is_file.then(|| std::fs::read(&path).ok()).flatten()
}
