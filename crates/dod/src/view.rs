//! What a person reads of a report: the numbered list, one issue opened, and the whole of it.
//! `handover` holds what a coding agent reads.

use crate::issues::{Issue, and, or};
use crate::languages;
use crate::limits::thousands;
use crate::proven_merge;
use crate::report::{CheckEntry, LanguageShare, Report};
use crate::terminal::{Line, Look, clip, length, wrap};

/// How many issues of one rule the list shows in a window.
const SHOWN: usize = 10;

/// A report as it is laid out for one width. No width stands for output that is no terminal,
/// where nothing is wrapped, cut or left to be opened.
pub struct View<'a> {
    pub report: &'a Report,
    pub width: Option<usize>,
}

/// Why `dod show` can open nothing.
pub struct Unknown(pub String);

impl View<'_> {
    pub fn room(&self, taken: usize) -> Option<usize> {
        // A window can be narrower than what stands before the words.
        self.width.map(|width| width.saturating_sub(taken).max(20))
    }

    /// The change or the release that the report is of, beside which main.
    pub fn judged(&self) -> String {
        let report = self.report;
        let commit = report.commit.as_deref().map(short);
        let commit = commit.unwrap_or("with no commit yet");
        let mut title = match &report.tag {
            Some(tag) => format!("release {tag} at commit {commit}"),
            None => format!("change {commit}"),
        };
        if report.uncommitted {
            title.push_str(" with uncommitted changes");
        }
        if let Some(main) = &report.main {
            title.push_str(&format!(" beside main {}", short(main)));
        }
        title
    }

    /// What is known before the list: the change, what is met, noted and waited for.
    fn top(&self) -> Vec<Line> {
        let report = self.report;
        let took: u64 = report.checks.iter().filter_map(|c| c.duration_ms).sum();
        let took = match took {
            0..950 => "under 1 s".into(),
            took => format!("{} s", (took + 500) / 1000),
        };
        let mut out = vec![
            Line::new(format!("{}, checked in {took}", self.judged()), Look::Dim),
            Line::default(),
        ];
        let met = report.rules.iter().filter(|rule| rule.result == "pass");
        let met: Vec<&str> = met.map(|rule| rule.rule.as_str()).collect();
        if !met.is_empty() {
            out.extend(self.fact(("✓", Look::Green), "met", &met.join(", ")));
        }
        let noted: usize = report.checks.iter().map(|c| c.listed.len()).sum();
        if noted > 0 {
            let refuse = if noted == 1 { "refuses" } else { "refuse" };
            let noted = format!("{noted} that {refuse} nothing: dod show noted");
            out.extend(self.fact(("·", Look::Yellow), "noted", &noted));
        }
        for wait in &report.waiting {
            out.extend(self.fact(("·", Look::Yellow), "waiting", wait));
        }
        out.extend(self.unread());
        out.extend(self.unknown_main());
        out.push(Line::default());
        out
    }

    /// The rules that the host keeps from being read, which nobody is asked to fix.
    pub fn unread(&self) -> Vec<Line> {
        let rules = &self.report.not_read;
        if rules.is_empty() {
            return Vec::new();
        }
        let says = format!("{}, which dod cannot read on this host", and(rules));
        self.fact(("·", Look::Yellow), "not read", &says)
    }

    /// Said wherever a person reads the report. The hand-over leaves it out, since what is not read
    /// there is no agent's to mend.
    pub fn unknown_main(&self) -> Vec<Line> {
        if !self.is_main_unknown() {
            return Vec::new();
        }
        let says = format!("{}: dod show {}", proven_merge::UNKNOWN, proven_merge::RULE);
        self.fact(("·", Look::Yellow), "unknown", &says)
    }

    fn is_main_unknown(&self) -> bool {
        let is_merge = |rule: &String| rule == proven_merge::RULE;
        let mut checks = self.report.checks.iter();
        self.report.not_read.iter().any(is_merge)
            && !checks.any(|c| is_merge(&c.rule) && proven_merge::is_held(&c.detail))
    }

    pub fn fact(&self, (mark, look): (&str, Look), name: &str, text: &str) -> Vec<Line> {
        let lines = wrap(text, self.room(11)).into_iter().enumerate();
        lines
            .map(|(at, text)| match at {
                0 => Line::new(format!("{mark} "), look)
                    .and(format!("{name:<9}"), Look::Bold)
                    .and(text, Look::Dim),
                _ => Line::new(format!("{:11}{text}", ""), Look::Dim),
            })
            .collect()
    }

    /// The issues under the rule that each is listed at, and the rules with none of their own.
    fn list(&self) -> Vec<Line> {
        let mut out = Vec::new();
        for (rule, issues) in self.groups() {
            let mut head = Line::new("✗ ", Look::Red).and(rule, Look::Bold);
            if !issues.is_empty() {
                head = head.and(format!("  {} to fix", issues.len()), Look::Red);
            }
            let also = self
                .report
                .issues
                .iter()
                .filter(|issue| issue.rules.iter().skip(1).any(|other| other == rule));
            let also: Vec<String> = also.map(|issue| issue.number.to_string()).collect();
            if !also.is_empty() {
                let also = format!(
                    "  {}needs {}",
                    if issues.is_empty() { "" } else { "also " },
                    and(&also)
                );
                head = head.and(also, Look::Dim);
            }
            out.push(head);
            let shown = self.width.map_or(issues.len(), |_| SHOWN.min(issues.len()));
            let most = self.width.map_or(usize::MAX, |width| width / 2);
            let places = issues.iter().map(|issue| length(&issue.place()));
            let wide = places.max().unwrap_or_default().min(most);
            for issue in &issues[..shown] {
                let place = match wide {
                    0 => String::new(),
                    _ => format!("{:<wide$}  ", issue.place()),
                };
                let line =
                    Line::new(format!("{:>4}  ", issue.number), Look::Dim).and(place, Look::Bold);
                let words = match self.width {
                    // A place that fills the window leaves no room, and its words still say why.
                    Some(width) => clip(&one_line(&issue.words), width.saturating_sub(line.len())),
                    None => one_line(&issue.words),
                };
                out.push(line.and(words, Look::Plain));
            }
            if issues.len() > shown {
                let more = issues.len() - shown;
                out.push(Line::new(
                    format!("      {more} more: dod show {rule}"),
                    Look::Dim,
                ));
            }
            for command in self.fix_all(&issues) {
                let command = command.trim_matches('`');
                if self.room(15).is_none_or(|room| length(command) <= room) {
                    let line = Line::new("      fix all: ", Look::Dim);
                    out.push(line.and(command, Look::Plain));
                }
            }
            out.push(Line::default());
        }
        out
    }

    fn groups(&self) -> Vec<(&str, Vec<&Issue>)> {
        let mut groups: Vec<(&str, Vec<&Issue>)> = Vec::new();
        for issue in &self.report.issues {
            for (at, rule) in issue.rules.iter().enumerate() {
                let known = groups.iter().position(|(known, _)| known == rule);
                let known = known.unwrap_or_else(|| {
                    groups.push((rule, Vec::new()));
                    groups.len() - 1
                });
                if at == 0 {
                    groups[known].1.push(issue);
                }
            }
        }
        // A rule that another one's issue named first may have issues of its own further down.
        groups.sort_by_key(|(_, issues)| issues.first().map_or(usize::MAX, |issue| issue.number));
        groups
    }

    /// The commands that each mend more than one of these issues, in backquotes.
    fn fix_all(&self, issues: &[&Issue]) -> Vec<String> {
        let checks = self.report.checks.iter();
        let commands = checks.filter_map(|check| {
            let starts = format!("run `{} ", check.tool);
            let commands = check.fix.as_ref()?.write.strip_prefix("run ")?;
            let own = issues.iter().filter(|issue| issue.fix.starts_with(&starts));
            (own.count() > 1).then_some(commands)
        });
        commands
            .flat_map(|commands| commands.split(" and "))
            .map(String::from)
            .collect()
    }

    /// Done, or exactly how much is left. It names no unchecked rule.
    fn verdict(&self) -> Line {
        let report = self.report;
        let left = report.issues.len();
        if let Some(tag) = &report.tag {
            return match report.verdict.as_str() {
                "done" => Line::new("done", Look::Done)
                    .and(format!("  the release {tag} has all its parts"), Look::Bold),
                _ => Line::new("not done", Look::NotDone)
                    .and(format!("  {left} to fix in the release {tag}"), Look::Bold),
            };
        }
        let mut facts = format!("{} of {} rules met", report.score.met, report.score.of);
        let in_part = &report.judged_in_part;
        for (what, languages) in [
            ("judged in part", in_part),
            ("not judged", &report.unjudged),
        ] {
            let shares = languages.iter();
            let shares = shares.map(|one| format!("{} {}%", one.language, share(one)));
            let shares: Vec<String> = shares.collect();
            if !shares.is_empty() {
                facts.push_str(&format!(", {what}: {}", shares.join(", ")));
            }
        }
        if report.verdict != "done" {
            return Line::new("not done", Look::NotDone)
                .and(format!("  {left} to fix, {facts}"), Look::Bold);
        }
        let in_part = in_part
            .iter()
            .map(|one| format!("{} in part", one.language));
        let judged = report.languages_judged.iter().cloned().chain(in_part);
        let judged: Vec<String> = judged.collect();
        let done = match &judged[..] {
            _ if report.unjudged.is_empty() && report.judged_in_part.is_empty() => "done".into(),
            [] => "done for the languages checked, none".into(),
            judged => format!("done for the languages checked, {}", judged.join(", ")),
        };
        Line::new(done, Look::Done).and(format!("  {facts}"), Look::Bold)
    }

    /// Up to four commands to go on with.
    fn next(&self) -> Vec<Line> {
        let report = self.report;
        let mut next = Vec::new();
        match report.issues.len() {
            0 => {}
            1 => next.push(("1".into(), "opens it, with its code and its fix".into())),
            _ => next.push((
                "1".into(),
                "opens the first, with its code and its fix".into(),
            )),
        }
        let mut most: Option<(&str, usize)> = None;
        for (rule, issues) in self.groups() {
            if issues.len() > most.map_or(1, |(_, most)| most) {
                most = Some((rule, issues.len()));
            }
        }
        if let Some((rule, count)) = most {
            let all = match count {
                2 => "both".into(),
                count => format!("all {count}"),
            };
            next.push((rule.to_string(), format!("opens {all} of that rule")));
        }
        if !report.issues.is_empty() {
            next.push((
                "handover".into(),
                "tells a coding agent how to fix it all".into(),
            ));
        }
        if report.tag.is_none() {
            next.push((
                "rules".into(),
                format!(
                    "names the {} rules dod does not check yet and the {} for agents",
                    self.unchecked_rules().len(),
                    report.rules_for_agents.len()
                ),
            ));
        }
        let wide = next.iter().map(|(name, _)| length(name)).max();
        let wide = wide.unwrap_or_default();
        next.into_iter()
            .map(|(name, does)| {
                Line::new(format!("  dod show {name:<wide$}   "), Look::Plain).and(does, Look::Dim)
            })
            .collect()
    }

    /// What stays in the window once the keys are done with.
    pub fn short(&self) -> Vec<Line> {
        let mut out = self.top();
        out.extend(self.list());
        out.push(self.verdict());
        out
    }

    /// The numbered list by itself.
    pub fn numbered(&self) -> Vec<Line> {
        let mut out = self.short();
        out.extend(self.next());
        out
    }

    /// What the tool quotes. The first letters say what goes and what comes.
    pub fn excerpt(&self, issue: &Issue, before: &str) -> Vec<Line> {
        let look = |line: &str| {
            let after_number = line
                .trim_start()
                .trim_start_matches(|c: char| c.is_ascii_digit());
            let starts = |mark: &str| {
                line.starts_with(mark) || after_number.starts_with(&format!(" {mark}"))
            };
            if starts("-") {
                Look::Red
            } else if starts("+") {
                Look::Green
            } else if line.contains('^') {
                Look::Yellow
            } else {
                Look::Dim
            }
        };
        let lines = issue.code.trim_end().lines();
        lines
            .map(|line| Line::new(format!("{before}{line}"), look(line)))
            .collect()
    }

    /// Such as `  saw: …`. What does not fit goes on under it.
    pub fn words(&self, name: &str, text: &str) -> Vec<Line> {
        let mut out = Vec::new();
        let look = match name {
            "write" | "done when" => Look::Bold,
            "asks" | "met when" => Look::Dim,
            _ => Look::Plain,
        };
        for (at, line) in text.lines().enumerate() {
            if at > 0 {
                out.push(Line::plain(format!("    {line}")));
                continue;
            }
            let label = format!("{name}: ");
            let lines = wrap(&format!("{label}{line}"), self.room(4));
            for (at, line) in lines.into_iter().enumerate() {
                out.push(match line.strip_prefix(&label) {
                    Some(rest) if at == 0 => {
                        Line::new(format!("  {label}"), Look::Dim).and(rest, look)
                    }
                    _ => Line::new(format!("    {line}"), look),
                });
            }
        }
        out
    }

    /// What was seen, why it counts, what to write and what the rule asks.
    pub fn reasons(&self, issue: &Issue) -> Vec<Line> {
        let mut out = self.words("saw", &issue.saw);
        out.extend(self.words("cause", &issue.cause));
        out.extend(self.words("write", &issue.fix));
        if let Some(rule) = self.rule(&issue.rules[0]) {
            out.extend(self.words("asks", &rule.asks));
        }
        out
    }

    pub fn rule(&self, name: &str) -> Option<&crate::report::Rule> {
        self.report.rules.iter().find(|rule| rule.rule == name)
    }

    /// One issue with all that is known of it.
    pub fn opened(&self, issue: &Issue) -> Vec<Line> {
        let mut about = and(&issue.rules);
        if let Some(name) = &issue.name {
            about.push_str(&format!(", {}", one_line(name)));
        }
        let count = format!("{} of {}", issue.number, self.report.issues.len());
        let mut out = vec![Line::new(count, Look::Bold).and(format!("  {about}"), Look::Dim)];
        if issue.file.is_some() {
            out.push(Line::new(issue.place(), Look::Bold));
        }
        out.push(Line::default());
        let code = self.excerpt(issue, "  ");
        if !code.is_empty() {
            out.extend(code);
            out.push(Line::default());
        }
        out.extend(self.reasons(issue));
        out
    }

    fn after(&self, issue: &Issue) -> Line {
        let issues = &self.report.issues;
        let mut line = Line::default();
        if issue.number < issues.len() {
            let next = format!("dod show {}", issue.number + 1);
            line = line.and("  next: ", Look::Dim).and(next, Look::Plain);
        }
        let same = issues.iter().filter(|other| other.file == issue.file);
        if let (Some(file), 2..) = (&issue.file, same.clone().count()) {
            let before = if line.0.is_empty() { "  " } else { "     " };
            let all = format!("{before}all {} in this file: ", same.count());
            line = line
                .and(all, Look::Dim)
                .and(format!("dod show {file}"), Look::Plain);
        }
        if line.0.is_empty() {
            line = Line::new("  then: ", Look::Dim).and(self.command(), Look::Plain);
        }
        line
    }

    pub fn command(&self) -> String {
        match &self.report.tag {
            Some(tag) => format!("dod release {tag}"),
            // The gate refuses each change there.
            None if self.report.on_another_host => "dod report".into(),
            None => "dod check".into(),
        }
    }

    /// Several issues, where what they share is said once, above them. `is_whole` adds when the
    /// rule is met.
    fn opened_all(&self, name: &str, issues: &[&Issue], is_whole: bool) -> Vec<Line> {
        let all = self.fix_all(issues);
        let all = (all.len() == 1).then(|| format!("run {}", all[0]));
        let count = format!("  {} to fix", issues.len());
        let mut out = vec![Line::new(name, Look::Bold).and(count, Look::Red)];
        let (mut asks, mut cause, mut fix) = ("", "", "");
        for issue in issues {
            let count = format!("{} of {}", issue.number, self.report.issues.len());
            let mut head = Line::new(count, Look::Bold);
            if issue.file.is_some() {
                head = head.and(format!("  {}", issue.place()), Look::Bold);
            }
            let label = issue.name.as_deref().map(one_line);
            let others = issue.rules.iter().filter(|rule| *rule != name);
            let others: Vec<String> = others.cloned().collect();
            let about = match (others.is_empty(), issue.rules.len() == others.len()) {
                (true, _) => vec![label],
                // The group is a file, so the rule is news.
                (_, true) => vec![Some(and(&others)), label],
                _ => vec![label, Some(format!("also for {}", and(&others)))],
            };
            let about: Vec<String> = about.into_iter().flatten().collect();
            let about = about.join(", ");
            if !about.is_empty() {
                head = head.and(format!("  {about}"), Look::Dim);
            }
            out.push(head);
            let rule = self.rule(&issue.rules[0]);
            if let Some(rule) = rule.filter(|rule| rule.asks != asks) {
                asks = &rule.asks;
                out.extend(self.words("asks", asks));
                if is_whole {
                    out.extend(self.words("met when", &rule.met_when));
                }
            }
            out.extend(self.words("saw", &issue.saw));
            if issue.cause != cause {
                cause = &issue.cause;
                out.extend(self.words("cause", cause));
            }
            let own = all.as_ref().unwrap_or(&issue.fix);
            if own != fix {
                fix = own;
                out.extend(self.words("write", own));
            }
            out.extend(self.excerpt(issue, "    "));
            out.push(Line::default());
        }
        out
    }

    /// Each check's own lines, of one rule or of all.
    fn record(&self, only: Option<&str>) -> Vec<Line> {
        let mut out = Vec::new();
        let checks = &self.report.checks;
        for (at, check) in checks.iter().enumerate() {
            if only.is_some_and(|rule| rule != check.rule) {
                continue;
            }
            if check.result == "does not apply" && self.report.tag.is_none() {
                out.extend(self.set_aside(check).map(Line::plain));
                continue;
            }
            // One reason, such as a broken marker, may keep every tool of a rule from running.
            let is_said = |c: &CheckEntry| {
                c.rule == check.rule
                    && c.detail == check.detail
                    && (&c.layer, &c.command) == (&check.layer, &check.command)
            };
            if check.duration_ms.is_none() && checks[..at].iter().any(is_said) {
                continue;
            }
            out.extend(self.check(check));
        }
        out
    }

    fn check(&self, check: &CheckEntry) -> Vec<Line> {
        let name = rule_and_layer(check);
        let first = format!("{name}: {}: {}", check.result, check.detail);
        let lines = wrap(&first, self.room(2)).into_iter().enumerate();
        let mut out: Vec<Line> = lines
            .map(|(at, line)| Line::plain(if at > 0 { format!("  {line}") } else { line }))
            .collect();
        if let Some(took) = check.duration_ms {
            let version = check.tool_version.as_deref();
            let version = version.unwrap_or("of no known version");
            let from = match check.answers {
                Some(_) if self.report.on_another_host => " from Git and GitHub",
                Some(_) => " from GitHub",
                None => "",
            };
            let read = format!(
                "  {} {version} read {}{from} in {took} ms",
                check.tool,
                read(check)
            );
            out.push(Line::new(read, Look::Dim));
        }
        if !check.older_findings.is_empty() {
            out.push(Line::plain(format!(
                "  older findings, which main has too: {}",
                check.older_findings.len()
            )));
        }
        // The issues hold what a tool that refuses said.
        if !matches!(check.result.as_str(), "fail" | "not run") && !check.log.trim().is_empty() {
            out.push(Line::plain("  log:"));
            let log = check.log.trim_end().lines();
            out.extend(log.map(|line| Line::plain(format!("    {line}"))));
        }
        out
    }

    /// One line for a rule whose every check is set aside, at the first of them. In a rule that
    /// applies, a kind of test that the project does not need has a line, and a check for a
    /// language that it does not hold says nothing.
    fn set_aside(&self, check: &CheckEntry) -> Option<String> {
        if check.layer.is_some() {
            let name = rule_and_layer(check);
            return Some(format!("{name}: {}: {}", check.result, check.detail));
        }
        let checks = || {
            let checks = self.report.checks.iter();
            checks.filter(|other| other.rule == check.rule)
        };
        let is_first = std::ptr::eq(checks().next()?, check);
        if !self.report.does_not_apply.contains(&check.rule) || !is_first {
            return None;
        }
        let mut languages: Vec<&str> = checks().filter_map(|c| c.language.as_deref()).collect();
        languages.dedup();
        let why = if languages.is_empty() {
            check.detail.clone()
        } else {
            format!("no {} file is tracked", or(&languages))
        };
        Some(format!("{}: {}: {why}", check.rule, check.result))
    }

    fn noted(&self) -> Vec<Line> {
        let mut out = Vec::new();
        for listed in self.report.checks.iter().flat_map(|check| &check.listed) {
            let mut lines = listed.saw.lines();
            let first = lines.next().unwrap_or_default();
            for (at, line) in wrap(first, self.room(6)).into_iter().enumerate() {
                let mark = if at == 0 { "  ·   " } else { "      " };
                out.push(Line::new(mark, Look::Yellow).and(line, Look::Plain));
            }
            out.extend(lines.map(|line| Line::plain(format!("      {line}"))));
            let mut lines = listed.write.lines();
            let first = format!("write: {}", lines.next().unwrap_or_default());
            for (at, line) in wrap(&first, self.room(8)).into_iter().enumerate() {
                let before = if at == 0 { "      " } else { "        " };
                out.push(Line::new(format!("{before}{line}"), Look::Dim));
            }
            out.extend(lines.map(|line| Line::new(format!("        {line}"), Look::Dim)));
        }
        out
    }

    fn unchecked_rules(&self) -> Vec<&str> {
        let rules = self.report.rules.iter();
        let unchecked = rules.filter(|rule| rule.result == "unchecked");
        unchecked.map(|rule| rule.rule.as_str()).collect()
    }

    /// What the verdict leaves out, and which dod judged what.
    fn left_out(&self) -> Vec<Line> {
        let report = self.report;
        let mut out = Vec::new();
        if report.tag.is_none() {
            let unchecked = self.unchecked_rules();
            out.push(Line::new(
                format!(
                    "not checked yet, and no part of the verdict: {} rules",
                    unchecked.len()
                ),
                Look::Bold,
            ));
            let unchecked = wrap(&unchecked.join(", "), self.room(2)).into_iter();
            out.extend(unchecked.map(|line| Line::new(format!("  {line}"), Look::Dim)));
            if !report.does_not_apply.is_empty() {
                out.push(Line::plain(format!(
                    "does not apply, left out of the score: {}",
                    report.does_not_apply.join(", ")
                )));
            }
            for one in &report.judged_in_part {
                out.push(Line::plain(format!(
                    "judged in part: the {} of {} were not checked",
                    languages::UNTESTED,
                    one.language
                )));
            }
            if !report.unjudged.is_empty() {
                let names = report.unjudged.iter().map(|u| match u.language.as_str() {
                    "TLA+" => "TLA+ (beside the models that the model layer runs)",
                    name => name,
                });
                out.push(Line::plain(format!(
                    "not judged: no rule but files and secrets was checked on the code in {}",
                    names.collect::<Vec<_>>().join(", ")
                )));
            }
            out.push(Line::new("rules for agents, not checked:", Look::Bold));
            let agents = report.rules_for_agents.iter();
            out.extend(agents.map(|rule| Line::new(format!("  - {rule}"), Look::Dim)));
            let link = format!("what a pass leaves out: {}", report.leaves_out);
            out.push(Line::plain(link));
            for issue in &report.github_issues {
                if let Some(sha256) = &issue.text_sha256 {
                    let number = issue.number;
                    out.push(Line::plain(format!(
                        "text of issue #{number}, by its SHA-256: {sha256}"
                    )));
                }
            }
            let newest = match (
                report.newest_release.this_dod.as_str(),
                &report.newest_release.tag,
            ) {
                ("unknown", _) => {
                    "not known, so no change to the standard's block in AGENTS.md is listed"
                }
                (_, Some(tag)) => tag,
                (_, None) => "none yet",
            };
            out.push(Line::plain(format!("newest release of dod: {newest}")));
        }
        let commit = match &report.commit {
            Some(commit) if report.uncommitted => {
                format!("commit {commit} with uncommitted changes")
            }
            Some(commit) => format!("commit {commit}"),
            None => "no commit yet".into(),
        };
        let main = match (&report.main, &report.tag) {
            (Some(main), _) => format!(", main {main}"),
            (None, Some(_)) => String::new(),
            (None, None) => ", no main found".into(),
        };
        out.push(Line::plain(format!(
            "dod {} on {}, {commit}{main}",
            report.dod, report.system
        )));
        out
    }

    /// All of the report, which is what a pipe, a log or a file gets. The hand-over is a part of it
    /// only where `dod show` cannot open it later, as in a sandbox that keeps an agent from the
    /// user's cache folder.
    pub fn whole(&self, is_kept: bool) -> Vec<Line> {
        let has_gaps = !self.report.issues.is_empty();
        let mut out = Vec::new();
        if has_gaps && !is_kept {
            out.extend(self.handover());
            out.push(Line::default());
        }
        out.extend(self.record(None));
        out.push(Line::default());
        let noted = self.noted();
        if !noted.is_empty() {
            out.push(Line::new("noted, and no reason to refuse", Look::Bold));
            out.extend(noted);
            out.push(Line::default());
        }
        out.extend(self.left_out());
        out.push(Line::default());
        for (rule, issues) in self.groups() {
            if !issues.is_empty() {
                out.extend(self.opened_all(rule, &issues, true));
            }
        }
        out.extend(self.short());
        if has_gaps && is_kept {
            let handover = "for a coding agent: `dod show handover` prints what to fix in order, and \
                            how to see that each is done";
            out.push(Line::plain(handover));
        }
        out.push(Line::plain(&*self.report.last_line));
        out
    }

    /// Each check on one line, and what the verdict leaves out.
    fn rules(&self) -> Vec<Line> {
        let checks = self.report.checks.iter().filter(|check| {
            let first = self.report.checks.iter().find(|c| c.rule == check.rule);
            let is_first = first.is_some_and(|first| std::ptr::eq(first, *check));
            check.result != "does not apply"
                || is_first && self.report.does_not_apply.contains(&check.rule)
        });
        let rows: Vec<[String; 5]> = checks
            .map(|check| {
                let ran = check.duration_ms;
                let version = check.tool_version.as_deref().unwrap_or_default();
                [
                    rule_and_layer(check),
                    check.result.clone(),
                    ran.map_or(String::new(), |_| format!("{} {version}", check.tool)),
                    ran.map_or(String::new(), |_| read(check)),
                    ran.map_or(String::new(), |ran| format!("{} ms", thousands(ran))),
                ]
            })
            .collect();
        let wide = |column: usize| {
            let cells = rows.iter().map(|row| length(&row[column]));
            cells.max().unwrap_or_default()
        };
        let [name, result, tool, read, took] = std::array::from_fn(wide);
        let mut out = vec![Line::new("rule by rule", Look::Bold)];
        let mut last = "";
        for row in &rows {
            let (mark, look) = match row[1].as_str() {
                "pass" => ("✓ ", Look::Green),
                "fail" => ("✗ ", Look::Red),
                _ => ("· ", Look::Yellow),
            };
            let named = if row[0] == last { "" } else { &row[0] };
            last = &row[0];
            let facts = format!("{:<tool$}  {:>read$}  {:>took$}", row[2], row[3], row[4]);
            out.push(
                Line::new(mark, look)
                    .and(format!("{named:<name$}  "), Look::Plain)
                    .and(format!("{:<result$}  ", row[1]), look)
                    .and(facts.trim_end(), Look::Dim),
            );
        }
        out.push(Line::default());
        out.extend(self.left_out());
        out
    }

    /// What `dod show` prints for a number, a rule, a file or one of its own words.
    pub fn show(&self, part: &str) -> Result<Vec<Line>, Unknown> {
        let issues = &self.report.issues;
        match part {
            "" => return Ok(self.numbered()),
            "all" => return Ok(self.whole(true)),
            "rules" => return Ok(self.rules()),
            "handover" => return Ok(self.handover()),
            "noted" => {
                let noted = self.noted();
                return Ok(match noted.is_empty() {
                    true => vec![Line::plain("nothing is noted")],
                    false => noted,
                });
            }
            _ => {}
        }
        if let Ok(number) = part.parse::<usize>() {
            let issue = issues.iter().find(|issue| issue.number == number);
            let issue = issue.ok_or_else(|| {
                let count = issues.len();
                Unknown(format!(
                    "there is no {number}: this check found {count} to fix"
                ))
            })?;
            let mut out = self.opened(issue);
            out.push(Line::default());
            out.push(self.after(issue));
            return Ok(out);
        }
        let file = part.strip_prefix("./").unwrap_or(part);
        let is_in = |issue: &&Issue| {
            issue.rules.iter().any(|rule| rule == part) || issue.file.as_deref() == Some(file)
        };
        let found: Vec<&Issue> = issues.iter().filter(is_in).collect();
        if !found.is_empty() {
            return Ok(self.opened_all(part, &found, false));
        }
        let record = self.record(Some(part));
        if !record.is_empty() {
            let mut out = vec![Line::new(format!("nothing to fix in {part}"), Look::Green)];
            let waits = self.report.left.iter().any(|rule| rule == part);
            if waits {
                let yet = if part == proven_merge::RULE && self.is_main_unknown() {
                    format!("nothing to fix in {part}, and {}", proven_merge::UNKNOWN)
                } else if self.report.not_read.iter().any(|rule| rule == part) {
                    format!("nothing to fix in {part}: dod cannot read it on this host")
                } else {
                    let waiting = self.report.waiting.join(", ");
                    format!("nothing to fix in {part} yet: {waiting}")
                };
                out = vec![Line::new(yet, Look::Yellow)];
            }
            out.extend(record);
            return Ok(out);
        }
        if let Some(rule) = self.rule(part).filter(|_| self.report.tag.is_none()) {
            let mut out = vec![Line::plain(format!("dod does not check {part} yet"))];
            out.extend(self.words("asks", &rule.asks));
            return Ok(out);
        }
        let mut read = self.report.checks.iter().flat_map(|check| &check.files);
        if read.any(|name| name == file) {
            let clean = format!("nothing to fix in {file}");
            return Ok(vec![Line::new(clean, Look::Green)]);
        }
        Err(Unknown(format!("dod knows no rule, file or number {part}")))
    }
}

/// Such as `tests run, unit on macos`, where not every system that `dod join` read gave the same.
fn rule_and_layer(check: &CheckEntry) -> String {
    let mut name = check.rule.clone();
    if let Some(layer) = &check.layer {
        name.push_str(&format!(", {layer}"));
    }
    if let Some(command) = &check.command {
        name.push_str(&format!(", `{command}`"));
    }
    if !check.systems.is_empty() {
        name.push_str(&format!(" on {}", and(&check.systems)));
    }
    name
}

/// The share of the code that a language is, in percent.
pub fn share(of: &LanguageShare) -> String {
    match of.share_percent {
        0 => "under 1".into(),
        share => share.to_string(),
    }
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// A list has one line for each issue, whatever the tool said.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A check that reads the host's answers reads no files.
fn read(check: &CheckEntry) -> String {
    match check.answers {
        Some(answers) => count(answers, "answer"),
        None => count(check.files.len(), "file"),
    }
}

fn count(count: usize, what: &str) -> String {
    match count {
        1 => format!("1 {what}"),
        count => format!("{count} {what}s"),
    }
}
