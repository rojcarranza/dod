# The pictures in the README

Each picture shows a real run of a released dod.
Take a new one when what dod prints no longer matches it, and change no picture by hand.

## check.gif and issue.png

dod 0.1.1 judged this change to [dod-gate-trial](https://github.com/rojcarranza/dod-gate-trial), a small project that exists to try dod.
The change starts at its commit `1a3a559`, was made up for the recording, and was never pushed:

```diff
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -4,8 +4,9 @@ pub fn double(n: u32) -> u64 {
     u64::from(n) * 2
 }
 
+#[allow(clippy::needless_return)]
 pub fn triple(n: u32) -> u64 {
-    u64::from(n) * 3
+    return u64::from(n * 3);
 }
 
 #[cfg(test)]
@@ -19,4 +20,10 @@ mod tests {
     fn triples_two() {
         assert_eq!(super::triple(2), 6);
     }
+
+    #[test]
+    #[ignore]
+    fn triples_the_largest() {
+        assert_eq!(super::triple(u32::MAX), 12_884_901_885);
+    }
 }
--- /dev/null
+++ b/tests/int_triple.rs
@@ -0,0 +1,4 @@
+#[test]
+fn triples_three() {
+    assert_eq!(dod_gate_trial::triple(3), 9);
+}
```

`n * 3` runs over the largest `u32`. The one test that shows it is skipped, so the test run stays green.

To record them again:

1. Clone dod-gate-trial, make a branch at `1a3a559` and apply the change.
2. Commit it as `feat: triple in one step`, with `Closes #2` in the body.
3. Install the tools that its `mise.toml` pins, and run `cargo nextest run` once so that the build is not in the picture.
4. Run `vhs check.tape` and then `vhs issue.tape` there, with [vhs](https://github.com/charmbracelet/vhs) 2.0.0 and the font JetBrains Mono.
5. Make the recording start on its closing view, which is what a reader sees when pictures stand still, with [gifsicle](https://www.lcdf.org/gifsicle/).
   `FRAME` is the number of the first frame after the list closes, and `BEFORE` the number of the one before it:

```sh
gifsicle -U check.gif "#FRAME-" "#0-BEFORE" -O3 -o check.gif
```

[check.tape](check.tape) leaves out the time in which dod works, up to 20 seconds. Nothing else is cut.
[issue.tape](issue.tape) opens the first issue of the same report in a window of less height.

## pull-request.png and pull-request-dark.png

This is the comment that dod's workflow left on [pull request #170](https://github.com/rojcarranza/dod/pull/170) of dod, in GitHub's light and dark look.
GitHub shows its age in words, such as "2 days ago". The pictures show its date instead, so that they stay true.
