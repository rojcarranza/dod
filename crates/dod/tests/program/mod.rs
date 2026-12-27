//! A program for the samples whose project needs smoke and contract tests.

pub const PROGRAM: &str = "fn main() {\n    println!(\"{}\", sample::double(3));\n}\n";
/// A smoke test and a contract test of that program.
pub const STARTS: &str = "\
#[test]
fn prints_six() {
    let mut program = std::process::Command::new(env!(\"CARGO_BIN_EXE_sample\"));
    assert_eq!(program.output().unwrap().stdout, b\"6\\n\");
}
";
