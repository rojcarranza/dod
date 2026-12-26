//! Finds where a failed test stands, and what it said, in what its runner printed.

use crate::issues::Issue;
use crate::sides::Tree;

/// A failed test, with the place that it names and what it said of it.
pub fn failure(name: &str, said: &str, tree: &Tree) -> Issue {
    let (target, own) = name.split_once(' ').unwrap_or((name, name));
    let mut lines = said.lines();
    // `thread 'two' (7) panicked at src/lib.rs:10:9:`, or bats' `(in test file two.bats, line 3)`.
    let panicked = lines.find_map(|line| {
        let mut place = line
            .split_once(" panicked at ")?
            .1
            .trim_end_matches(':')
            .rsplitn(3, ':');
        let column = place.next()?.parse().ok()?;
        let line = place.next()?.parse().ok()?;
        Some((place.next()?, line, Some(column)))
    });
    let is_note = |line: &&str| {
        line.starts_with("note: run with `RUST_BACKTRACE") || line.starts_with("stack backtrace:")
    };
    let after: Vec<&str> = lines.take_while(|line| !is_note(line)).collect();
    let in_bats = said.lines().find_map(|line| {
        let place = line.trim_start_matches('(').strip_suffix(')')?;
        let (file, line) = place.split_once("test file ")?.1.rsplit_once(", line ")?;
        Some((file, line.parse().ok()?, None))
    });
    let place = panicked.or(in_bats);
    let place = place.filter(|(file, ..)| tree.tracked.iter().any(|name| name == file));
    let file = place.map(|(file, ..)| file);
    // bats and `dod prop` call a test by its file.
    let file = file.or_else(|| {
        tree.tracked
            .iter()
            .map(String::as_str)
            .find(|f| *f == target)
    });
    let code = if panicked.is_some() {
        after.join("\n")
    } else {
        said.into()
    };
    Issue {
        file: file.map(String::from),
        line: place.map(|(_, line, _)| line),
        column: place.and_then(|(_, _, column)| column),
        name: Some(own.into()),
        code: code.trim_matches('\n').into(),
        ..Issue::default()
    }
}
