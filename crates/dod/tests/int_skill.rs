//! Piece 20 of the build plan: the `/dod` skill holds dod's own rules, commands and never list, and
//! no other (SKL-1, SKL-2). Each is read from what the program prints, so the skill and the program
//! of one release say the same.

mod project;

use project::Project;
use serde_json::Value;

const SKILL: &str = include_str!("../../../skill/dod/SKILL.md");

fn plan(name: &str) -> Project {
    Project::new(&format!("skill-{name}"), "plan.md", "# Plan\n")
}

/// All that dod prints.
fn printed(project: &Project, args: &[&str]) -> String {
    let out = project.dod(args);
    String::from_utf8([out.stdout, out.stderr].concat()).unwrap()
}

/// What dod answers to a command that it does not take: each one that it does.
fn usage(project: &Project) -> String {
    printed(project, &["--help"]).trim_end().into()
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
    let project = plan("rules");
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
    let project = plan("agents");
    project.dod(&["check", "--static"]);
    let handover = printed(&project, &["show", "handover"]);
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
    let usage = usage(&plan("commands"));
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
    let project = plan("written");
    let usage = usage(&project);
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
        let printed = printed(&project, &command);
        assert!(!printed.contains(&usage), "dod takes no {command:?}");
    }
}

// WRK-5: a project on another host has no use for GitHub's own program. The skill names it only for a
// project on GitHub, and what stands for another host names none.
#[test]
fn wrk_5_the_skill_names_gh_for_a_project_on_github_alone() {
    let heading = "### Where the project is not on GitHub\n";
    let (before, rest) = SKILL.split_once(heading).unwrap();
    let (elsewhere, after) = rest.split_once("\n### ").unwrap();
    assert!(!elsewhere.contains("`gh "), "{elsewhere}");
    let lines = before.lines().chain(after.lines());
    let named: Vec<&str> = lines.filter(|line| line.contains("`gh ")).collect();
    assert_eq!(named.len(), 3, "{named:#?}");
    for line in named {
        let (words, _) = line.split_once("`gh ").unwrap();
        assert!(words.to_lowercase().contains("on github, "), "{line}");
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
