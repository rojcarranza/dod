//! The types rule: `cargo check` builds the whole project, and the examples in its documentation
//! compile too, whoever brought an error into it.

use dod_core::{Language, Pin, Status, ToolRun};

use crate::cargo::{self, Tool};
use crate::check::{Code, Outcome, Rule};
use crate::doc_examples::{self, Examples};
use crate::lint::Found;
use crate::pins;
use crate::report::{Fix, Listed};
use crate::toolchain::Toolchain;

pub const NAME: &str = "types";

pub const RULE: Rule<Toolchain> = Rule {
    name: NAME,
    language: Language::Rust,
    tool: "cargo",
    pinned: &pins::RUST,
    version: |rust| rust.tools.release(&rust.sides.change.tree.root, &["cargo"]),
    looser: |_| Vec::new(),
    judge,
};

fn judge(rust: &Code<Toolchain>, pin: Pin) -> Outcome {
    let tree = &rust.sides.change.tree;
    let ran = cargo::run(&rust.tools, tree, Tool::Check);
    if ran.run == ToolRun::Clean {
        let examples = doc_examples::compile(&rust.tools, tree);
        if examples.run != ToolRun::Clean {
            return faulty(rust.status(pin, Some(examples.run)), examples);
        }
    }
    let status = rust.status(pin, Some(ran.run));
    match status {
        Status::Pass => {
            let files = cargo::only_rust(ran.read);
            let unread: Vec<&str> = rust
                .files
                .iter()
                .filter(|file| !files.contains(file))
                .map(String::as_str)
                .collect();
            let mut outcome = Outcome::new(
                status,
                format!("Rust files built by cargo check: {}", files.len()),
            );
            if !unread.is_empty() {
                outcome.listed.push(Listed {
                    saw: format!(
                        "no build reads {}, so no type or lint in it was judged",
                        unread.join(", ")
                    ),
                    write: "have a target or a `mod` line read it, or take it out".into(),
                });
            }
            outcome.counts = Some((files.len(), 0));
            outcome.files = Some(files);
            outcome
        }
        Status::Fail => {
            let places: Vec<String> = ran.errors.iter().map(Found::place).collect();
            let cause = "the whole project has to build, whichever change broke it";
            let fix = Fix {
                saw: if places.is_empty() {
                    "cargo check could not build the project".into()
                } else {
                    places.join(", ")
                },
                cause: cause.into(),
                write: "mend each error that the log names, then run dod check again".into(),
            };
            Outcome {
                fix: Some(fix),
                issues: ran.errors.iter().map(|error| error.issue(cause)).collect(),
                log: ran.log,
                ..Outcome::new(status, "the project does not build".into())
            }
        }
        _ => {
            let fix = Fix {
                saw: "cargo check did not do its work".into(),
                cause: "cargo stopped before it built anything, as it does on a manifest or a \
                        dependency it cannot read"
                    .into(),
                write: "mend what the log names, then run dod check again".into(),
            };
            Outcome::refused(status, fix, ran.log)
        }
    }
}

/// For a project that builds and whose documentation has an example that does not.
fn faulty(status: Status, examples: Examples) -> Outcome {
    if status != Status::Fail {
        let fix = Fix {
            saw: "cargo test --doc did not do its work".into(),
            cause: "cargo stopped before it compiled every example in the documentation".into(),
            write: "mend what the log names, then run dod check again".into(),
        };
        return Outcome::refused(status, fix, examples.log);
    }
    let cause = "an example in the documentation is code that its readers copy";
    let places: Vec<String> = examples.errors.iter().map(Found::place).collect();
    let fix = Fix {
        saw: places.join(", "),
        cause: cause.into(),
        write: "mend each error that the log names, or mark what is no Rust as `text`, then run \
                dod check again"
            .into(),
    };
    let detail = "documentation examples that do not compile";
    Outcome {
        fix: Some(fix),
        issues: examples
            .errors
            .iter()
            .map(|error| error.issue(cause))
            .collect(),
        log: examples.log,
        ..Outcome::new(status, format!("{detail}: {}", examples.failed))
    }
}
