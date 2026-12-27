# A property of roj's program

The trial wrote this Rust, as [the trial's page](README.md#fill) says. It compiles only inside roj's crates, so no build of dod reads it.

```rust
//! Intent: trial property tests through the real program, for the pilot of dod's testing standard.
//! Layer: property, end to end.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use super::support::*;
use proptest::prelude::*;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    // main.rs and ADR 0027: every failure is roj's own error, never a panic (exit 101)
    #[test]
    fn no_argument_makes_roj_panic(
        cmd in prop::sample::select(vec!["list", "load", "show", "search", "route", "note", "history", "--format"]),
        arg in prop::collection::vec(1u8..=255, 0..6),
    ) {
        let h = Home::new();
        let out = h.roj().arg(cmd).arg(OsString::from_vec(arg)).output().unwrap();
        let code = out.status.code();
        prop_assert!(matches!(code, Some(0..=9)), "{:?}: {}", code, String::from_utf8_lossy(&out.stderr));
    }
}
```
