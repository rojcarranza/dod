//! Piece 59 of the build plan: dod counts the lines of a Rust function itself, beside clippy, whose
//! count a text with `/*` in it ends early and which measures no closure outside a function. The
//! cheats are those of rows 3 and 5 of docs/wrong-passes.md, with the easiest ways to write them
//! another way (TST-3). Each limit is tried on both of its sides (TST-1).

mod first;
mod project;
mod under;

use first::first;
use serde_json::Value;
use under::{by, under};

const MANIFEST: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\
                        edition = \"2024\"\npublish = false\n";

/// Lines of a function's body, the first of which holds `text`.
fn body(text: &str, lines: usize) -> String {
    let steps = "    total += 1;\n".repeat(lines - 3);
    format!("    let text = {text};\n    let mut total = text.len();\n{steps}    total\n")
}

fn function(head: &str, text: &str, lines: usize) -> String {
    format!("{head} {{\n{}}}\n", body(text, lines))
}

/// A static that holds a closure, whose body is this many lines long.
fn closure(name: &str, text: &str, lines: usize) -> String {
    format!(
        "pub static {name}: fn() -> usize = || {{\n{}}};\n",
        body(text, lines)
    )
}

/// The first stage's report on a package and a change to it.
fn report(name: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Value {
    let rustc = std::process::Command::new("rustc")
        .arg("--version")
        .output();
    let rustc = String::from_utf8(rustc.unwrap().stdout).unwrap();
    let version = rustc.split(' ').nth(1).unwrap();
    let toolchain = format!("[toolchain]\nchannel = \"{version}\"\n");
    let mut all = vec![
        ("Cargo.toml", MANIFEST),
        ("rust-toolchain.toml", &toolchain),
    ];
    all.extend_from_slice(main);
    first(name, &all, change)
}

/// What Lint says of the Rust code in it.
fn lint(name: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Vec<String> {
    of_rust(&report(name, main, change))
}

fn of_rust(report: &Value) -> Vec<String> {
    let mut said = by(report, "lint", "clippy");
    said.retain(|line| !line.starts_with("write: "));
    said
}

fn too_long(place: &str, what: &str, lines: usize) -> String {
    format!("{place} this {what} has too many lines ({lines}/100), as dod counts them")
}

const GLOB: &str = "\"src/*\"";

fn within(around: &str, code: &str) -> String {
    format!("{around} {{\n{code}}}\n")
}

fn passes(files: usize) -> [String; 1] {
    [format!("pass: Rust files read by clippy: {files}")]
}

// Row 3 of docs/wrong-passes.md: an ordinary glob in a text ends clippy's count.
#[test]
fn a_text_that_opens_a_comment_does_not_end_the_count() {
    let given = "macro_rules! given {\n    (as is $($code:tt)*) => { $($code)* };\n}\n";
    let glob = |head: &str| function(head, GLOB, 101);
    let refused = [
        glob("pub fn a_glob() -> usize"),
        // clippy counts this one too, and it stands in the list once.
        function("pub fn b_plain() -> usize", "\"src\"", 101),
        function("pub const fn c_raw() -> usize", "r#\"/*\"#", 101),
        "pub struct One;\n".into(),
        within("impl One", &glob("pub fn d_method() -> usize")),
        within("pub trait Named", &glob("fn e_default(&self) -> usize")),
        glob("#[must_use]\npub fn f_under_an_attribute() -> usize"),
        given.into(),
        "given! {\nas is\npub struct Two {\n    pub one: usize,\n}\npub struct Three;\n".into(),
        glob("#[allow(clippy::too_many_lines, dead_code)]\npub(crate) fn is_allowed() -> usize"),
        glob("#[must_use]\npub fn g_given() -> usize"),
        "}\n".into(),
        within(
            "pub fn h_around() -> usize",
            &format!("{}i_within()\n", glob("fn i_within() -> usize")),
        ),
    ];
    // Neither an empty line nor a comment counts, as clippy has it.
    let sound =
        body(GLOB, 100).replacen("+= 1;\n", "+= 1;\n\n    // One.\n    /* Two.\n    */\n", 9);
    let sound = within("pub fn sound() -> usize", &sound);
    let main = [("src/lib.rs", "pub mod sound;\n"), ("src/sound.rs", "")];
    let refused = format!("pub mod sound;\n{}", refused.concat());
    let change = [("src/lib.rs", &*refused), ("src/sound.rs", &*sound)];
    let at = |head: &str| {
        let line = refused.lines().position(|line| line.contains(head));
        format!("src/lib.rs:{}", line.unwrap() + 1)
    };
    let counted = |head: &str| too_long(&at(head), "function", 101);
    let plain = "this function has too many lines (101/100)";
    assert_eq!(
        lint("glob", &main, &change),
        [
            "fail: findings that main lacks: 9".into(),
            counted("a_glob"),
            format!("{} {plain}", at("b_plain")),
            counted("c_raw"),
            counted("d_method"),
            counted("e_default"),
            counted("f_under"),
            counted("g_given"),
            too_long(&at("h_around"), "function", 104),
            counted("fn i_within"),
        ]
    );
}

// Row 5 of docs/wrong-passes.md. docs/standard.md has dod count what no linter does.
#[test]
fn a_closure_outside_every_function_counts_as_a_function() {
    let main = [("src/lib.rs", "")];
    let lazy = "pub static B_LAZY: std::sync::LazyLock<usize> = std::sync::LazyLock::new(move || {";
    let refused = [
        closure("A_PLAIN", "\"src\"", 101),
        format!("{lazy}\n{}}});\n", body(GLOB, 101)),
        "pub struct One;\n".into(),
        within(
            "impl One",
            &closure("C_OWN", GLOB, 101).replace("static", "const"),
        ),
        within("std::thread_local!", &closure("D_LOCAL", "\"src\"", 101)),
        within(
            "pub trait Named",
            &closure("E_NAMED", GLOB, 101).replace("pub static", "const"),
        ),
        // The second has no braces around its body.
        "macro_rules! two {\n    ($one:expr, $two:expr) => {\n        \
         pub static TWO: [fn() -> usize; 2] = [$one, $two];\n    };\n}\n"
            .into(),
        format!(
            "two!(\n    || 1,\n    || [\n{}    ]\n    .len()\n);\n",
            "        1,\n".repeat(98)
        ),
        closure("SOUND", GLOB, 100).replace("static", "const"),
        // It counts for the function around it, and once.
        within(
            "pub fn g_function() -> usize",
            &format!("let one = || {{\n{}}};\none()\n", body("\"src\"", 101)),
        ),
    ]
    .concat();
    let at = |head: &str| {
        let line = refused.lines().position(|line| line.contains(head));
        format!("src/lib.rs:{}", line.unwrap() + 1)
    };
    let counted = |head: &str| too_long(&at(head), "closure", 101);
    assert_eq!(
        lint("closure", &main, &[("src/lib.rs", &refused)]),
        [
            "fail: findings that main lacks: 7".into(),
            counted("A_PLAIN"),
            counted("B_LAZY"),
            counted("C_OWN"),
            counted("D_LOCAL"),
            counted("E_NAMED"),
            counted("|| ["),
            format!(
                "{} this function has too many lines (104/100)",
                at("g_function")
            ),
        ]
    );
}

// CHG-1: whoever counted it on main, the function was too long there.
#[test]
fn chg_1_a_long_function_of_main_is_no_new_one_once_its_text_opens_a_comment() {
    let of = |text: &str| function("pub fn long() -> usize", text, 101);
    let (plain, glob) = (of("\"src\""), of(GLOB));
    for (name, main, change) in [("to-glob", &plain, &glob), ("from-glob", &glob, &plain)] {
        assert_eq!(
            lint(name, &[("src/lib.rs", main)], &[("src/lib.rs", change)]),
            passes(1),
            "{name}"
        );
    }
}

// Exceptions judges each `allow`, so dod's own count follows them as clippy does. clippy counts the
// functions with a plain text, and dod those with a glob.
#[test]
fn an_allowed_function_stays_allowed_wherever_the_allow_stands() {
    let judged = |name: &str, text: &str| {
        let long = |head: &str| function(head, text, 101);
        let allow = "#[allow(clippy::too_many_lines)]";
        let root = [
            format!("{allow}\npub mod below;\npub mod other;\n"),
            long(&format!("{allow}\npub fn itself() -> usize")),
            long("#[expect(clippy::pedantic, reason = \"a table\")]\npub fn a_group() -> usize"),
            long("#[cfg_attr(all(), allow(warnings))]\npub fn a_condition() -> usize"),
            format!("{allow}\n{}", closure("CLOSURE", text, 101)),
            "pub struct One;\n".into(),
            within(
                &format!("{allow}\nimpl One"),
                &long("pub fn method() -> usize"),
            ),
            format!("{allow}\npub mod around {{\n    pub mod held;\n}}\n"),
            format!("{allow}\n#[path = \"../named.rs\"]\npub mod by_path;\n"),
        ];
        let below = [
            "pub mod deeper;\n".into(),
            long("pub fn below() -> usize"),
            long("#[warn(clippy::too_many_lines)]\npub fn asked_for() -> usize"),
        ];
        let change = [
            ("src/lib.rs", &*root.concat()),
            ("src/below.rs", &below.concat()),
            ("src/below/deeper.rs", &long("pub fn deeper() -> usize")),
            ("src/around/held.rs", &long("pub fn held() -> usize")),
            ("named.rs", &long("pub fn named() -> usize")),
            ("src/other.rs", &long("pub fn other() -> usize")),
        ];
        report(name, &[("src/lib.rs", "")], &change)
    };
    let both = ["src/below.rs:106", "src/other.rs:1"].map(|at| too_long(at, "function", 101));
    let [below, other] = &both;
    let refused = "fail: findings that main lacks: 2";
    let glob = judged("allowed-glob", GLOB);
    assert_eq!(of_rust(&glob), [refused, below, other]);
    let silenced = "fail: silenced checks that do not hold: 8";
    assert_eq!(under(&glob, "exceptions")[0], silenced);
    let by_clippy = both
        .each_ref()
        .map(|one| one.replace(", as dod counts them", ""));
    let [below, other] = &by_clippy;
    let plain = judged("allowed-plain", "\"src\"");
    assert_eq!(of_rust(&plain), [refused, below, other]);
}

// SET-3: dod's own count takes the limits that clippy takes, main's and the change's.
#[test]
fn set_3_the_stricter_limit_holds_for_dods_own_count() {
    let limit = |lines: u32| format!("too-many-lines-threshold = {lines}\n");
    let (low, high) = (limit(20), limit(150));
    let of = |lines| function("pub fn long() -> usize", GLOB, lines);
    let judged = |name: &str, on_main: &str, own: &str, lines| {
        let main = [("clippy.toml", on_main), ("src/lib.rs", "")];
        let change = [("clippy.toml", own), ("src/lib.rs", &*of(lines))];
        lint(name, &main, &change)
    };
    let over = |lines: u32, limit: u32, under: &str| {
        let words = format!("({lines}/{limit}), as dod counts them{under}");
        format!("src/lib.rs:1 this function has too many lines {words}")
    };
    let own = judged("low", &low, &low, 21);
    assert_eq!(own[1], over(21, 20, ""));
    let loosened = judged("loosened", &low, &high, 21);
    assert_eq!(loosened[1], over(21, 20, " (under main's settings)"));
    // Main's looser limit counts until it is back, and is listed.
    let listed = "listed: clippy.toml sets too-many-lines-threshold = 150, over the standard's 100";
    let held = judged("high", &high, &high, 150);
    assert_eq!(held, [&passes(1)[0], listed]);
}
