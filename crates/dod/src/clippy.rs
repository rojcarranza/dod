//! The lint rule on Rust files: clippy on the change and on main, and on the change once more
//! under main's settings where they differ. dod counts each function's lines beside it.

use dod_core::{Language, Pin, ToolRun, is_rust};

use crate::cargo::{self, Ran, Tool};
use crate::check::{Code, Outcome, Rule};
use crate::levels::Levels;
use crate::lint::{self, Beside, Linted, Words};
use crate::pins;
use crate::report::Listed;
use crate::rust_functions;
use crate::sides::Tree;
use crate::toolchain::{Toolchain, text};

pub const RULE: Rule<Toolchain> = Rule {
    name: lint::RULE,
    language: Language::Rust,
    tool: "clippy",
    pinned: &pins::RUST,
    version: |rust| {
        let root = &rust.sides.change.tree.root;
        rust.tools
            .release(root, &["clippy-driver", "cargo-clippy", "cargo"])
    },
    looser: |rust| {
        let change = &rust.sides.change;
        let help = rust
            .tools
            .command(&change.tree.root, "clippy-driver")
            .args(["-W", "help"])
            .output();
        let levels = Levels::read(&help.map(|out| text(&out)).unwrap_or_default());
        change.settings.looser_lints(&levels)
    },
    judge,
};

fn judge(rust: &Code<Toolchain>, pin: Pin) -> Outcome {
    let sides = rust.sides;
    let main = match &sides.main {
        Ok(main) => main,
        Err(why) => return rust.no_main(pin, why),
    };
    let clippy = |tree: &Tree, strict: &[String]| {
        let mut ran = cargo::run(&rust.tools, tree, Tool::Clippy(strict));
        rust_functions::add_to(&mut ran.found, tree, &ran.read);
        ran
    };

    let has_rust = main.side.tree.tracked.iter().any(|name| is_rust(name));
    let mut on_main = if has_rust {
        linted(clippy(&main.side.tree, &[]))
    } else {
        Linted {
            found: Vec::new(),
            is_complete: true,
            log: String::new(),
        }
    };
    lint::rename(&mut on_main.found, &main.renames);
    let own = clippy(&sides.change.tree, &[]);
    let files = cargo::only_rust(own.read.iter().cloned());
    let mains = sides
        .under_main
        .as_ref()
        .filter(|under_main| under_main.lint)
        .map(|under_main| linted(clippy(&under_main.tree, &under_main.settings.strict)));

    let words = Words {
        tool: "clippy",
        passed: format!("Rust files read by clippy: {}", files.len()),
        unread: "the code does not build, or its settings or build script keep clippy from it",
        main_unread: Listed {
            saw: "main does not build, so a finding it has where no build came reads as new".into(),
            write: "mend main's build in a change of its own, if such a finding refuses this one"
                .into(),
        },
    };
    let beside = Beside {
        files,
        own: linted(own),
        mains,
        main: on_main,
    };
    lint::judge(rust, pin, beside, words)
}

fn linted(ran: Ran) -> Linted {
    Linted {
        found: ran.found,
        is_complete: ran.run == ToolRun::Clean,
        log: ran.log,
    }
}
