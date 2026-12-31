//! Reads the differences that a formatter prints, as `diff -u` writes them.

use crate::format::Part;

/// Each part that changes, with the file as the formatter names it. The count in a part's title
/// says which lines are its own, so that no line of code reads as the title of the next file.
pub fn parts(diff: &str) -> Vec<(String, Part)> {
    let mut parts: Vec<(String, Part)> = Vec::new();
    let mut file = String::new();
    let (mut old, mut new) = (0_usize, 0_usize);
    for line in diff.lines() {
        if let (true, Some((_, part))) = (old + new > 0, parts.last_mut()) {
            match line.as_bytes().first() {
                Some(b'-') => old = old.saturating_sub(1),
                Some(b'+') => new = new.saturating_sub(1),
                // `\ No newline at end of file`
                Some(b'\\') => {}
                _ => (old, new) = (old.saturating_sub(1), new.saturating_sub(1)),
            }
            part.lines.push(line.into());
        } else if let Some(name) = line.strip_prefix("+++ ") {
            // Black writes a time behind the name.
            file = name.split('\t').next().unwrap_or(name).into();
        } else if let Some((from, to)) = line
            .strip_prefix("@@ -")
            .and_then(|at| at.split(" @@").next()?.split_once(" +"))
        {
            let start = from.split(',').next().and_then(|at| at.parse().ok());
            (old, new) = (length(from), length(to));
            let part = Part {
                start: start.unwrap_or(1),
                lines: Vec::new(),
            };
            parts.push((file.clone(), part));
        }
    }
    parts
}

/// The second number of `3,7`. A part of one line leaves it out.
fn length(at: &str) -> usize {
    let length = at.split_once(',').map(|(_, length)| length);
    length.map_or(1, |length| length.parse().unwrap_or_default())
}
