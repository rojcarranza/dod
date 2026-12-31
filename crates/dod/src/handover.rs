//! What a coding agent gets of a report: each gap in the order to mend them, with the command that
//! shows it is done, the rules that no program checks, and what an agent never does.

use crate::standard;
use crate::terminal::{Line, Look, wrap};
use crate::view::{View, one_line};
use crate::{asked_for, coverage, tests_run};

/// The rules with gaps that only a run of the tests shows, so that `dod check --static` can leave one
/// out that still stands.
const NEED_THE_TESTS: [&str; 3] = [tests_run::RULE, coverage::RULE, asked_for::RULE];

impl View<'_> {
    /// The hand-over ends with what an agent never does, so that nothing after it reads as leave.
    pub fn handover(&self) -> Vec<Line> {
        let report = self.report;
        let left = match report.issues.len() {
            0 => "nothing to fix".into(),
            left => format!("{left} to fix"),
        };
        let mut out = vec![
            Line::new(
                format!("hand-over of {}: {left}", self.judged()),
                Look::Bold,
            ),
            Line::default(),
        ];
        if !report.issues.is_empty() {
            for (at, step) in self.steps().iter().enumerate() {
                out.extend(self.item(&format!("{}. ", at + 1), step));
            }
            out.push(Line::default());
        }
        self.gaps(&mut out);
        let mut waits = self.unread();
        for wait in &report.waiting {
            waits.extend(self.fact(("·", Look::Yellow), "waiting", wait));
        }
        if !waits.is_empty() {
            out.extend(waits);
            out.push(Line::default());
        }
        let agents = "rules for agents, not checked, and they hold all the same:";
        out.push(Line::new(agents, Look::Bold));
        for rule in standard::rules_for_agents() {
            out.extend(self.item("  - ", &format!("{}: {}", rule.name, rule.asks)));
        }
        out.push(Line::default());
        out.push(Line::new("what an agent never does:", Look::Bold));
        for never in standard::never() {
            out.extend(self.item("  - ", never));
        }
        out
    }

    /// How to go through the gaps, and what comes after the last one.
    fn steps(&self) -> [String; 3] {
        let first = "Mend what stands below from the top down, one at a time.".into();
        let new_file = "Git has to know a new file first: `git add <file>`.";
        if self.report.stages == "joined" {
            return [
                first,
                format!("After each one, `dod check` shows what this system can judge. {new_file}"),
                "After the last one, commit and push, so that the gate runs on every system again."
                    .into(),
            ];
        }
        let gate = self.command();
        let last = if self.report.on_another_host {
            "`dod show handover` then says \"nothing to fix\", or what it found next. It never ends \
             with `pass`, since dod cannot read every rule on this host."
        } else {
            "It ends with `pass` once nothing is left. Until then, `dod show handover` prints what \
             it found next."
        };
        [
            first,
            format!("After each one, run what stands at \"done when\". {new_file}"),
            format!("After the last one, commit and run `{gate}`. {last}"),
        ]
    }

    /// Every issue under its number in the list. What a rule asks and a cause that the one before
    /// it has too are said once.
    fn gaps(&self, out: &mut Vec<Line>) {
        let issues = &self.report.issues;
        let (mut rule, mut cause) = ("", "");
        for issue in issues {
            let mut head = Line::new(format!("{} of {}", issue.number, issues.len()), Look::Bold)
                .and(format!("  {}", issue.rules.join(", ")), Look::Bold);
            if issue.file.is_some() {
                head = head.and(format!("  {}", issue.place()), Look::Bold);
            }
            if let Some(name) = &issue.name {
                head = head.and(format!("  {}", one_line(name)), Look::Dim);
            }
            out.push(head);
            if issue.rules[0] != rule {
                rule = &issue.rules[0];
                if let Some(rule) = self.rule(rule) {
                    out.extend(self.words("asks", &rule.asks));
                    out.extend(self.words("met when", &rule.met_when));
                }
            }
            out.extend(self.words("saw", &issue.saw));
            if issue.cause != cause {
                cause = &issue.cause;
                out.extend(self.words("cause", cause));
            }
            out.extend(self.words("write", &issue.fix));
            out.extend(self.excerpt(issue, "    "));
            out.extend(self.words("done when", &self.done_when(&issue.rules[0])));
            out.push(Line::default());
        }
    }

    /// The command that lists a gap of this rule for as long as it stands.
    fn done_when(&self, rule: &str) -> String {
        if self.report.stages == "joined" {
            return "`dod join` no longer lists it, given what a new `dod check --json <file>` \
                    wrote on each system"
                .into();
        }
        let has_stages = self.report.tag.is_none();
        let command = if has_stages && !NEED_THE_TESTS.contains(&rule) {
            "dod check --static".into()
        } else {
            self.command()
        };
        format!("`{command}` no longer lists it")
    }

    fn item(&self, mark: &str, text: &str) -> Vec<Line> {
        let lines = wrap(text, self.room(mark.len())).into_iter().enumerate();
        lines
            .map(|(at, line)| match at {
                0 => Line::plain(format!("{mark}{line}")),
                _ => Line::plain(format!("{:1$}{line}", "", mark.len())),
            })
            .collect()
    }
}
