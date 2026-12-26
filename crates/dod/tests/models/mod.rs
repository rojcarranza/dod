//! A design in TLA+ for the samples whose model TLC checks, with a config that keeps its promises
//! and one that breaks one.

pub const SPEC: &str = "\
---- MODULE Sync ----
\\* A sender counts the messages it sent, and a receiver those it got.
EXTENDS Naturals
CONSTANT Checks
VARIABLES sent, got
vars == <<sent, got>>
Init == sent = 0 /\\ got = 0
Send == sent < 3 /\\ sent' = sent + 1 /\\ UNCHANGED got
Take == (Checks => got < sent) /\\ got < 3 /\\ got' = got + 1 /\\ UNCHANGED sent
Done == sent = 3 /\\ got = 3 /\\ UNCHANGED vars
Next == Send \\/ Take \\/ Done
Spec == Init /\\ [][Next]_vars /\\ WF_vars(Next)
NoneInvented == got <= sent
AllArrive == <>(got = 3)
====
";
pub const HOLDS: &str = include_str!("Sync.cfg");
/// The step that keeps the promise is left out.
pub const BREAKS: &str = include_str!("Sync.broken.cfg");
/// The design and both configs, by their place in a sample.
pub const MODELS: [(&str, &str); 3] = [
    ("models/Sync.tla", SPEC),
    ("models/Sync.cfg", HOLDS),
    ("models/Sync.broken.cfg", BREAKS),
];
