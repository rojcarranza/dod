# Ten properties of roj's core

The trial wrote this Rust, as [the trial's page](README.md#fill) says. It compiles only inside roj's crates, so no build of dod reads it.

```rust
//! Trial property tests for the pilot of dod's testing standard. Each property is a sentence
//! roj's own comments or documents already promise; the quote is above the test.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use crate::forgotten::{Rule, drop_covered};
use crate::merge::{File, Resolve, Tree, merge, result_tree};
use crate::{clock, notes, skill, textdiff, view};
use proptest::prelude::*;
use std::collections::BTreeSet;
use unicode_width::UnicodeWidthStr;

fn line() -> impl Strategy<Value = String> {
    prop_oneof![Just(String::new()), "[a-d ]{0,3}", "- [a-c]{1,2}"]
}
fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(line(), 0..8).prop_map(|l| l.iter().map(|x| format!("{x}\n")).collect())
}
fn tree(data: &str) -> Tree {
    Tree::from([("SKILL.md".into(), File { data: data.as_bytes().to_vec(), exec: false })])
}
fn set(t: &str) -> BTreeSet<&str> {
    t.lines().filter(|l| !l.trim().is_empty()).collect()
}

proptest! {
    // clock.rs: "RFC 3339 in UTC, parsed back from any offset"
    #[test]
    fn a_time_written_reads_back(secs in -62_135_596_800i64..253_402_300_799) {
        prop_assert_eq!(clock::parse(&clock::rfc3339(secs)), Some(secs));
    }
    // clock.rs, parse: "`None` for text that is neither", so any text gets an answer
    #[test]
    fn no_date_text_makes_the_parser_panic(y in any::<i64>(), m in 1u8..=12, d in 1u8..=31) {
        let _ = clock::parse(&format!("{y}-{m:02}-{d:02}"));
    }
    // clock.rs, parse: the same, for the time of day
    #[test]
    fn a_time_of_day_past_the_clock_reads_as_none(h in 24u32..100, m in 60u32..100) {
        let t = format!("2026-01-01T{h}:{m}:00Z");
        prop_assert_eq!(clock::parse(&t), None);
    }
    // textdiff.rs: "`-` for a line taken out, `+` for one put in"; changed_lines counts them
    #[test]
    fn a_diff_applied_to_the_old_text_gives_the_new(old in text(), new in text()) {
        let d = textdiff::diff(&old, &new);
        let (mut out, mut a, mut at) = (Vec::new(), old.lines(), 0usize);
        for l in &d {
            if let Some(h) = l.strip_prefix("@@ -") {
                let start: usize = h.split(' ').next().unwrap().parse().unwrap();
                while at + 1 < start { out.push(a.next().unwrap()); at += 1; }
            } else if let Some(x) = l.strip_prefix('-') {
                prop_assert_eq!(a.next(), Some(x)); at += 1;
            } else { out.push(&l[1..]); }
        }
        out.extend(a);
        prop_assert_eq!(out, new.lines().collect::<Vec<_>>());
        let changed = d.iter().filter(|l| !l.starts_with("@@ -")).count();
        prop_assert_eq!(textdiff::changed_lines(&old, &new), changed);
    }
    // notes.rs, merge_lines: "the other computer's copy, without the lines this computer
    // deleted ..., then the lines this computer added"
    #[test]
    fn notes_merge_keeps_both_additions_and_both_deletions(b in text(), o in text(), t in text()) {
        let merged = notes::merge_lines(&b, &o, &t);
        let (b, o, t) = (set(&b), set(&o), set(&t));
        let want: BTreeSet<&str> = t.iter().copied()
            .filter(|l| !b.contains(l) || o.contains(l))
            .chain(o.iter().copied().filter(|l| !b.contains(l))).collect();
        prop_assert_eq!(set(&merged), want);
    }
    // view.rs, cut: "shortened to at most `room` columns"
    #[test]
    fn a_cut_text_fits_its_room(t in "\\PC{0,30}", room in 1usize..20) {
        let c = view::cut(&t, room);
        prop_assert!(c.width() <= room, "{:?} is {} wide in {}", c, c.width(), room);
    }
    // forgotten.rs, drop_covered: "`text` without the lines ... that `rules` cover, and how many went"
    #[test]
    fn dropping_covered_lines_twice_changes_nothing_more(t in text(), at in any::<i64>()) {
        let rules = [Rule { profile: "p".into(), project: None, before: None, at }];
        let (once, _) = drop_covered(&t, "p", &rules);
        prop_assert_eq!(drop_covered(&once, "p", &rules), (once.clone(), 0));
    }
    // Issue 74: "Control characters in ... descriptions ... never sent raw to a terminal"
    #[test]
    fn a_description_holds_no_control_character(d in "[a-z \\x1b\\x07\\x08]{1,12}") {
        let dir = tempfile::tempdir().unwrap();
        let yaml = serde_json::to_string(&d).unwrap();
        std::fs::write(dir.path().join("SKILL.md"), format!("---\nname: x\ndescription: {yaml}\n---\n")).unwrap();
        let got = skill::description(dir.path());
        prop_assert!(!got.chars().any(char::is_control), "{:?}", got);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    // merge.rs and ADR 0007: the merge keeps the user's edits, and the names of its sides
    #[test]
    fn a_merge_with_one_side_unchanged_takes_the_other(b in text(), x in text()) {
        let s = tempfile::tempdir().unwrap();
        let up = merge(&tree(&b), &tree(&b), &tree(&x), None, s.path()).unwrap();
        prop_assert_eq!(result_tree(&up), tree(&x));
        let mine = merge(&tree(&b), &tree(&x), &tree(&b), None, s.path()).unwrap();
        prop_assert_eq!(result_tree(&mine), tree(&x));
    }
    // merge.rs: "A conflict is reported and never written"; a picked side leaves none
    #[test]
    fn a_picked_side_leaves_no_conflict(b in text(), m in text(), t in text()) {
        let s = tempfile::tempdir().unwrap();
        let free = merge(&tree(&b), &tree(&m), &tree(&t), None, s.path()).unwrap();
        let back = merge(&tree(&b), &tree(&t), &tree(&m), None, s.path()).unwrap();
        prop_assert_eq!(free[0].result.is_none(), back[0].result.is_none());
        for side in [Resolve::Mine, Resolve::Theirs] {
            let p = merge(&tree(&b), &tree(&m), &tree(&t), Some(side), s.path()).unwrap();
            prop_assert!(p[0].result.is_some());
        }
    }
}
```
