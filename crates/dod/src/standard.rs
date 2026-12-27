//! The standard's words, built into the program from `standard/`, so that a release holds the
//! words that match it.

/// What `dod block` prints, both markers included.
pub const BLOCK: &str = include_str!("../../../standard/block.md");
const RULES: &str = include_str!("../../../standard/rules.md");

pub struct Rule {
    pub name: String,
    pub asks: &'static str,
    pub met_when: &'static str,
}

/// The rules that a whole run of this dod checks.
pub fn checked() -> Vec<Rule> {
    group("Rules a program checks")
}

/// The rules the first version checks, and then the ones it does not, in the standard's order.
pub fn rules() -> Vec<Rule> {
    let mut rules = checked();
    rules.extend(group("Rules no program checks yet"));
    rules
}

pub fn rules_for_agents() -> Vec<Rule> {
    group("Rules for agents")
}

/// What an agent never does to close a gap.
pub fn never() -> Vec<&'static str> {
    let lines = under("Never").lines();
    lines.filter_map(|line| line.strip_prefix("- ")).collect()
}

fn group(heading: &str) -> Vec<Rule> {
    let rules = under(heading).split("\n### ").skip(1);
    rules.map(rule).collect()
}

fn under(heading: &str) -> &'static str {
    let (_, text) = RULES
        .split_once(&format!("\n## {heading}\n"))
        .unwrap_or_else(|| panic!("standard/rules.md has no heading {heading}"));
    text.split("\n## ").next().unwrap_or(text)
}

fn rule(text: &'static str) -> Rule {
    let name = text.lines().next().unwrap_or_default();
    let words = |label: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(label))
            .unwrap_or_else(|| panic!("standard/rules.md: {name} has no line {label}"))
    };
    Rule {
        name: name.to_lowercase(),
        asks: words("Asks: "),
        met_when: words("Met when: "),
    }
}
