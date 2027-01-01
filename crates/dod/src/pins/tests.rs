use toml::Table;

use super::*;

/// The gate has mise install these on each system before it judges a change, so a pin that stands
/// here is one that mise installs. A test that asked mise itself would need the network.
const OWN: &str = include_str!("../../../../mise.toml");
const LOCK: &str = include_str!("../../../../mise.lock");
const GUIDE: &str = include_str!("../../../../docs/usage.md");
const GATE: &str = include_str!("../../../../.github/workflows/gate.yml");
const MAIN: &str = include_str!("../../../../.github/workflows/main.yml");
const MAC_CHECK: &str = include_str!("../../../../scripts/mac-check.sh");
/// Every tool that mise installs. rustup installs Rust.
const FROM_MISE: [&Pinned; 13] = [
    &SHFMT,
    &SHELLCHECK,
    &NEXTEST,
    &BATS,
    &LLVM_COV,
    &SEMVER_CHECKS,
    &BASHCOV,
    &BETTERLEAKS,
    &JAVA,
    &PYTHON,
    &RUFF,
    &BLACK,
    &MYPY,
];

/// What only a project's own files bring, whose fixes name no line of mise's.
const FROM_THE_PROJECT: [&Pinned; 2] = [&PYTEST, &COVERAGE_PY];

fn tools(toml: &str) -> Table {
    match table(toml).map(|mut file| file.remove("tools")) {
        Ok(Some(Value::Table(tools))) => tools,
        read => panic!("{read:?} in {toml}"),
    }
}

/// Lines such as `bats = "1.14.0"`, as they stand under `[tools]`.
fn lines<'t>(lines: impl Iterator<Item = &'t str>) -> Table {
    tools(&format!(
        "[tools]\n{}",
        lines.collect::<Vec<_>>().join("\n")
    ))
}

/// What the fixes write for a project that pins nothing.
fn from_the_fixes() -> Table {
    let written = |state: State| state.fix.unwrap().write;
    let none = Path::new("");
    let fixes = FROM_MISE.map(|tool| written(tool.judge(none, &[], Ok("1.0.0".into()), "", "")));
    let mut pins = lines(fixes.iter().filter_map(|fix| fix.split('`').nth(1)));
    let file = written(tla2tools(none, &[], Err(String::new()), ""));
    pins.extend(tools(file.split_once('\n').unwrap().1));
    pins
}

fn from_the_guide() -> Table {
    let rows = GUIDE.lines();
    let rows = rows.filter_map(|row| row.split_once(" under `[tools]` in `mise.toml`"));
    let mut pins = lines(rows.flat_map(|(pins, _)| pins.split('`').skip(1).step_by(2)));
    let blocks = GUIDE.split("```toml\n").skip(1);
    let blocks = blocks.filter_map(|block| block.split("```").next());
    for block in blocks.filter(|block| block.starts_with("[tools.")) {
        pins.extend(tools(block));
    }
    pins
}

// Piece 46 of the build plan: two fixes named a pin that mise could not install.
#[test]
fn each_pin_that_dod_names_is_one_that_its_own_gate_installs() {
    let source = include_str!("../pins.rs")
        .lines()
        .filter(|line| line.starts_with("pub const "));
    let declared = source.filter(|line| line.contains(": Pinned = ")).count();
    assert_eq!(
        FROM_MISE.len() + FROM_THE_PROJECT.len() + [RUST].len(),
        declared,
        "FROM_MISE leaves out a tool"
    );

    let own = tools(OWN);
    let (fixes, guide) = (from_the_fixes(), from_the_guide());
    for (name, pin) in &guide {
        assert_eq!(
            own.get(name),
            Some(pin),
            "{name} in mise.toml and in docs/usage.md"
        );
    }
    // Each name of the guide is in mise.toml by now, so each name of the fixes is too.
    let names = |pins: &Table| pins.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(&fixes), names(&guide), "the fixes and docs/usage.md");
    // Its fix holds a version, an address and a checksum too.
    let file = TLA2TOOLS[0];
    assert_eq!(
        fixes.get(file),
        guide.get(file),
        "the fix for {file} and docs/usage.md"
    );
}

// Issue #167: the gate installs with `mise install --locked`, which stops at a Python tool whose
// packages are not in the lock. A plain `mise install` takes such a tool all the same.
#[test]
fn each_python_tool_of_mise_has_its_packages_in_the_lock() {
    let locked = tools(LOCK);
    let pinned = tools(OWN);
    let pinned: Vec<_> = pinned
        .iter()
        .filter(|(name, _)| name.starts_with("pipx:"))
        .collect();
    assert!(!pinned.is_empty(), "{OWN}");
    for (name, pin) in pinned {
        let entries = locked.get(name).and_then(Value::as_array);
        let has_packages = entries.into_iter().flatten().any(|entry| {
            versions(entry) == versions(pin) && entry.get("uv").is_some_and(Value::is_table)
        });
        assert!(
            has_packages,
            "mise.lock holds no packages for {name} = {pin}. Run `mise lock {name}`"
        );
    }
}

// A project pinned 1.10.1, since the guide did not say which release dod needs.
#[test]
fn the_guide_names_the_oldest_betterleaks_that_dod_can_use() {
    let mut rows = GUIDE.lines();
    let row = rows.find(|row| row.contains("[betterleaks]")).unwrap();
    let (before, _) = row.split_once(" or later").expect(row);
    let named = before.split_whitespace().last().unwrap();
    assert_eq!(named, BETTERLEAKS.oldest.unwrap().release);
}

// Issue #137: an older mise can fail the install of bats, and dod's own gate and Mac check install bats.
#[test]
fn the_gate_installs_with_the_mise_that_the_guide_asks_for() {
    let release = |text: &str, before: &str| -> Vec<u32> {
        let (_, after) = text.split_once(before).expect(before);
        let version = after.split_whitespace().next().unwrap();
        version
            .split('.')
            .map(|part| part.parse().unwrap())
            .collect()
    };
    let asked = release(GUIDE, "keeps a `mise.lock` needs mise ");
    let step = |workflow: &'static str| {
        let step = workflow.split_once("jdx/mise-action@");
        step.expect("no step for mise").1
    };
    let installs = [
        ("gate.yml", release(step(GATE), "version: ")),
        ("main.yml", release(step(MAIN), "version: ")),
        ("mac-check.sh", release(MAC_CHECK, "\nmise=")),
    ];
    for (file, installed) in installs {
        assert!(
            installed >= asked,
            "{file}: {installed:?} is older than {asked:?}"
        );
    }
}
