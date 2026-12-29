//! The `Systems:` line under `## Test layers` in the rule file, which names the systems that the
//! gate has to pass on.

use dod_core::named_systems;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::files::{Project, text, unmarked};
use crate::issues::and;
use crate::layer_table::HEADING;
use crate::proven_merge;
use crate::report::{Check, Fix};
use crate::rule_file::FILE;

/// Each system that dod runs on, as Rust names it.
const KNOWN: [&str; 2] = ["linux", "macos"];

pub struct Systems {
    /// Main's and the change's together. None where neither side has the line.
    pub named: Vec<String>,
    /// Main's alone. A project whose main names one system or none may have no `dod join`, so a
    /// change cannot leave its lines to that by naming another.
    pub of_main: Vec<String>,
    /// What is wrong with the change's own line.
    fault: Option<Fix>,
}

impl Systems {
    /// Those of the files as they are, beside main's.
    pub fn read(project: &Project, tracked: &[String], main: &Result<String, String>) -> Self {
        let change = text(&project.root, tracked, FILE).ok().flatten();
        Self::beside(project, change.as_deref(), main)
    }

    /// Those of a commit, beside main's.
    pub fn read_at(project: &Project, commit: &str, main: &Result<String, String>) -> Self {
        let change = project.text_at(commit, FILE).ok();
        Self::beside(project, change.as_deref(), main)
    }

    fn beside(project: &Project, change: Option<&str>, main: &Result<String, String>) -> Self {
        let main = main.as_ref().ok();
        let main = main.and_then(|commit| project.text_at(commit, FILE).ok());
        let mains = main.as_deref().and_then(names).unwrap_or_default();
        let change = change.and_then(names);
        // A change has to be able to mend a name on main that dod does not know.
        let known = |names: &[String]| -> Vec<&'static str> {
            let known = KNOWN.into_iter();
            known
                .filter(|known| names.iter().any(|name| name == known))
                .collect()
        };
        let mains = known(&mains);
        Self {
            named: named_systems(&mains, &known(change.as_deref().unwrap_or_default())),
            of_main: named_systems(&mains, &[]),
            fault: change.as_deref().and_then(fault),
        }
    }

    /// The check that refuses a line at fault.
    pub fn check(&self) -> Option<Check> {
        let fault = self.fault.as_ref()?;
        Some(Check::refused(proven_merge::RULE, None, "dod", fault))
    }
}

fn fault(names: &[String]) -> Option<Fix> {
    let unknown = names.iter().filter(|name| !KNOWN.contains(&name.as_str()));
    let unknown: Vec<&str> = unknown.map(String::as_str).collect();
    let saw = match &unknown[..] {
        [] if names.is_empty() => "names no system".into(),
        [] => return None,
        unknown => format!("names {}, which dod does not run on", and(unknown)),
    };
    Some(Fix {
        saw: format!("the `Systems:` line in {FILE} {saw}"),
        cause: "the gate has to pass on every system that this line names".into(),
        write: format!(
            "name {} there, split by commas, or take the line out of a project with one system",
            KNOWN.join(" or ")
        ),
    })
}

/// The names on each such line, in small letters, or `None` where the section has none.
fn names(text: &str) -> Option<Vec<String>> {
    let mut heading = None;
    let (mut is_inside, mut is_code) = (false, false);
    let mut words = String::new();
    for event in Parser::new_ext(unmarked(text), Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::Heading { .. }) if is_inside => break,
            Event::Start(Tag::Heading { .. }) => heading = Some(String::new()),
            Event::End(TagEnd::Heading(_)) => {
                is_inside = heading.take().is_some_and(|name| name.trim() == HEADING);
            }
            // What a fence quotes is an example.
            Event::Start(Tag::CodeBlock(_)) => is_code = true,
            Event::End(TagEnd::CodeBlock) => is_code = false,
            Event::Start(Tag::Paragraph | Tag::Item | Tag::TableCell)
            | Event::SoftBreak
            | Event::HardBreak => words.push('\n'),
            Event::Text(text) | Event::Code(text) => {
                if let Some(heading) = &mut heading {
                    heading.push_str(&text);
                } else if is_inside && !is_code {
                    words.push_str(&text);
                }
            }
            _ => {}
        }
    }
    let lines = words.lines().filter_map(|line| {
        let (label, names) = line.split_once(':')?;
        let is_label = label.trim().eq_ignore_ascii_case("systems");
        is_label.then_some(names)
    });
    let lines: Vec<&str> = lines.collect();
    let names = lines.iter().flat_map(|names| names.split(','));
    let names = names.map(|name| name.trim().to_lowercase());
    let names = names.filter(|name| !name.is_empty()).collect();
    (!lines.is_empty()).then_some(names)
}
