//! Piece 20 of the build plan: the `/dod` skill holds dod's own rules, commands and never list, and
//! no other (SKL-1, SKL-2). Each is read from what the program prints, so the skill and the program
//! of one release say the same.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const SKILL: &str = include_str!("../../../skill/dod/SKILL.md");

/// A project of one document, for which dod prints its rules and commands with no test to run.
struct Project {
    root: PathBuf,
    beside: PathBuf,
}

impl Project {
    fn new(name: &str) -> Self {
        let beside = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("skill-{name}"));
        std::fs::remove_dir_all(&beside).ok();
        let root = beside.join("project");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("plan.md"), "# Plan\n").unwrap();
        for args in [["init", "--quiet"], ["add", "plan.md"]] {
            let git = Command::new("git").current_dir(&root).args(args).status();
            assert!(git.unwrap().success(), "git {args:?}");
        }
        // The stand-in for curl then answers as with no network, so that no test asks GitHub.
        let curl = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/github/curl");
        std::os::unix::fs::symlink(curl, beside.join("curl")).unwrap();
        std::fs::write(beside.join("offline"), "").unwrap();
        Self { root, beside }
    }

    fn dod(&self, args: &[&str]) -> String {
        let path = std::env::var_os("PATH").unwrap();
        let path = [self.beside.clone()]
            .into_iter()
            .chain(std::env::split_paths(&path));
        let out = Command::new(env!("CARGO_BIN_EXE_dod"))
            .current_dir(&self.root)
            .args(args)
            .env("PATH", std::env::join_paths(path).unwrap())
            .env("XDG_CACHE_HOME", self.beside.join("cache"))
            .output()
            .unwrap();
        let printed = [out.stdout, out.stderr].concat();
        String::from_utf8(printed).unwrap()
    }

    /// What dod answers to a command that it does not take: each one that it does.
    fn usage(&self) -> String {
        self.dod(&["--help"]).trim_end().into()
    }
}

/// The lines of the skill's section under this heading.
fn section(heading: &str) -> Vec<&'static str> {
    let mut lines = SKILL.lines();
    assert!(
        lines.any(|line| line.strip_prefix("## ") == Some(heading)),
        "the skill has no section {heading}"
    );
    lines.take_while(|line| !line.starts_with("## ")).collect()
}

fn items(heading: &str) -> Vec<&'static str> {
    let lines = section(heading).into_iter();
    lines.filter_map(|line| line.strip_prefix("- ")).collect()
}

#[test]
fn skl_1_the_skill_lists_each_rule_as_the_report_tells_it() {
    let project = Project::new("rules");
    let file = project.beside.join("report.json");
    project.dod(&["check", "--static", "--json", file.to_str().unwrap()]);
    let report: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let told = |is_checked: bool| -> Vec<String> {
        let rules = report["rules"].as_array().unwrap().iter();
        rules
            .filter(|rule| (rule["result"] != "unchecked") == is_checked)
            .map(|rule| {
                let word = |key: &str| rule[key].as_str().unwrap();
                format!("**{}**: {}", word("rule"), word("asks"))
            })
            .collect()
    };
    assert_eq!(items("What dod checks"), told(true));
    assert_eq!(items("What dod does not check yet"), told(false));
}

// SKL-2: the rules for agents stand there as rules, each with what it asks.
#[test]
fn skl_1_the_skill_holds_the_rules_for_agents_and_the_never_list_of_the_hand_over() {
    let project = Project::new("agents");
    project.dod(&["check", "--static"]);
    let handover = project.dod(&["show", "handover"]);
    let (_, end) = handover.split_once("\nrules for agents, ").unwrap();
    let (rules, nevers) = end.split_once("\nwhat an agent never does:\n").unwrap();
    let told = |text: &'static str, list: &str| {
        let list: Vec<&str> = list
            .lines()
            .filter_map(|line| line.strip_prefix("  - "))
            .collect();
        assert_eq!(items(text), list);
    };
    told("Rules you follow", rules);
    told("What you never do", nevers);
}

#[test]
fn skl_1_the_skill_lists_each_command_as_dod_takes_it() {
    let usage = Project::new("commands").usage();
    let usage = usage.replace(", or dod ", ", dod ");
    let commands = usage.strip_prefix("usage: dod ").unwrap();
    let commands: Vec<&str> = commands.split(", dod ").collect();
    let rows = section("Commands").into_iter();
    let listed: Vec<&str> = rows
        .filter_map(|row| row.strip_prefix("| `dod ")?.split_once("` |"))
        .map(|(command, _)| command)
        .collect();
    assert_eq!(listed, commands);
}

#[test]
fn skl_1_dod_takes_each_command_that_the_skill_has_an_agent_run() {
    let project = Project::new("written");
    let usage = project.usage();
    // Between two backquotes, or between the three around a block. One with a `<name>` or an
    // `[option]` is a form, and no command yet.
    let code = SKILL.split('`').skip(1).step_by(2).flat_map(str::lines);
    let mut commands: Vec<Vec<&str>> = code
        .filter_map(|line| line.strip_prefix("dod "))
        .filter(|command| !command.contains(['<', '[']))
        .map(|command| command.split_whitespace().collect())
        .collect();
    commands.sort_unstable();
    commands.dedup();
    assert!(commands.contains(&vec!["check"]), "{commands:?}");
    for command in commands {
        let printed = project.dod(&command);
        assert!(!printed.contains(&usage), "dod takes no {command:?}");
    }
}

// An agent app finds a skill by the name in its front matter, and most ask that its folder has it.
#[test]
fn skl_1_the_skill_is_called_dod() {
    let front = SKILL.strip_prefix("---\n").unwrap();
    let (front, _) = front.split_once("\n---\n").unwrap();
    let lines = front.lines();
    let names: Vec<&str> = lines
        .filter_map(|line| line.strip_prefix("name: "))
        .collect();
    assert_eq!(names, ["dod"]);
}
