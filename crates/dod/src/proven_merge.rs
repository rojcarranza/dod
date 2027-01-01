//! Proven merge: whether the branch holds main's newest commit on the host, and what is missing
//! from the merge rule there, which is only listed. On another host than GitHub nothing that dod can
//! read stops a merge, so a branch that holds main reads as not run there.

use dod_core::{Age, Site, Status, proven_merge_status, tag_version};

use crate::files::Project;
use crate::github::{ADDRESS, Gap, Host, Rule};
use crate::issues::Wait;
use crate::report::{Check, Fix, Listed};

pub const RULE: &str = "proven merge";

const HOLDS: &str = "the checked-out commit holds main's newest commit on GitHub, ";
const LACKS: &str = "the checked-out commit lacks main's newest commit on GitHub, ";
const HOLDS_THERE: &str = "the checked-out commit holds main's newest commit on its host, ";
const LACKS_THERE: &str = "the checked-out commit lacks main's newest commit on its host, ";

/// How this dod stands against its newest release on GitHub.
pub struct Standing {
    pub age: Age,
    pub newest: Option<String>,
    /// Why that release could not be read.
    gap: Option<Gap>,
}

impl Standing {
    pub fn of(release: &Result<Option<String>, Gap>) -> Self {
        let released = release.as_ref().ok().map(Option::as_slice);
        let newest = release.as_ref().ok().cloned().flatten();
        Self {
            age: dod_core::age(env!("CARGO_PKG_VERSION"), released),
            newest: newest.filter(|tag| tag_version(tag).is_some()),
            gap: release.as_ref().err().cloned(),
        }
    }

    /// Why a dod that is not the newest one judges nothing.
    pub fn stop(&self) -> Option<Fix> {
        let newest = self.newest.as_deref().unwrap_or_default();
        (self.age == Age::Older).then(|| Fix {
            saw: format!(
                "dod {} is older than its newest release, {newest}",
                env!("CARGO_PKG_VERSION")
            ),
            cause: "every project answers to the newest version of the standard, so an older \
                    dod judges nothing"
                .into(),
            write: format!("install the release {newest} of dod, then run dod again"),
        })
    }

    /// Why the answer of a dod that may not be the newest one does not count.
    pub fn unknown(&self) -> Option<Fix> {
        let (why, write) = match &self.gap {
            Some(gap) => (gap.why.as_str(), gap.write()),
            None => (
                "it names no version",
                "name each release at https://github.com/rojcarranza/dod/releases by its \
                 version, such as v1.2.3, then run dod again"
                    .into(),
            ),
        };
        (self.age == Age::Unknown).then(|| Fix {
            saw: format!("dod could not learn its newest release: {why}"),
            cause: "a newer dod may ask for more, so this one's answer does not count".into(),
            write,
        })
    }
}

/// Whether the branch holds main's newest commit on the host, or why that is not known.
pub fn holds(project: &Project, host: &Host) -> Result<bool, Fix> {
    let main = host.main.as_ref().map_err(|gap| Fix {
        saw: format!("dod could not read main's newest commit: {}", gap.why),
        cause: match host.site {
            Site::GitHub => "only GitHub can say whether main moved on",
            Site::Elsewhere => "only the project's host can say whether main moved on",
        }
        .into(),
        write: gap.write(),
    })?;
    project.holds(main).ok_or_else(|| Fix {
        saw: "the history here is cut short, so main's newest commit may be missing from it alone"
            .into(),
        cause: "only a whole history shows whether the branch holds all of main".into(),
        write: format!(
            "run `git fetch --unshallow origin`, then run dod {} again",
            match host.site {
                Site::GitHub => "check",
                Site::Elsewhere => "report",
            }
        ),
    })
}

/// What the report says where main's newest commit is not known, so that nobody takes it for a branch
/// that holds it.
pub const UNKNOWN: &str = "dod could not tell whether the branch holds main's newest commit";

/// Whether this is what the check says of a branch that holds all of main.
pub fn is_held(detail: &str) -> bool {
    detail.starts_with(HOLDS) || detail.starts_with(HOLDS_THERE)
}

/// The commit of main that the branch lacks, where this is what the check says of one.
pub fn lacked(saw: &str) -> Option<&str> {
    saw.strip_prefix(LACKS)
        .or_else(|| saw.strip_prefix(LACKS_THERE))
}

/// What the check names of the project there: main's newest commit, and the page of its rules.
pub fn names(host: &Host) -> Vec<String> {
    let newest = host.main.iter().cloned();
    newest
        .chain(host.repository.iter().map(|name| settings(name)))
        .collect()
}

fn settings(repository: &str) -> String {
    format!("https://github.com/{repository}/settings/rules")
}

/// `holds` is whether the branch holds main's newest commit there, or why that is not known.
pub fn check(host: &Host, standing: &Standing, holds: &Result<bool, Fix>) -> Check {
    let status = proven_merge_status(host.site, standing.age, holds.as_ref().ok().copied());
    let main = host.main.as_deref().unwrap_or_default();
    let branch = host.branch.as_deref().unwrap_or("main");
    let rule = host.rules.as_deref().map(MergeRule::of);
    let (detail, fix) = match (status, holds) {
        (Status::NotRun, _) if host.site == Site::Elsewhere => {
            (unread(standing, holds, main), None)
        }
        (Status::Pass, _) => {
            let mut detail = format!("{HOLDS}{main}");
            if let Some(rule) = rule.as_ref().ok().filter(|rule| !rule.checks.is_empty()) {
                let checks = if rule.checks.len() == 1 {
                    "check"
                } else {
                    "checks"
                };
                let names = rule.checks.join(", ");
                detail.push_str(&format!(", and a merge there needs the {checks} {names}"));
            }
            (detail, None)
        }
        (_, Ok(false)) => {
            let (lacks, again) = match host.site {
                Site::GitHub => (LACKS, "check"),
                Site::Elsewhere => (LACKS_THERE, "report"),
            };
            let fix = Fix {
                saw: format!("{lacks}{main}"),
                cause: "main moved on after the branch began, and two changes that pass alone \
                        can fail together"
                    .into(),
                write: format!(
                    "run `git fetch origin {branch}`, bring the branch up to date with \
                     origin/{branch}, then run dod {again} again"
                ),
            };
            (fix.saw.clone(), Some(fix))
        }
        (_, Err(fix)) => (fix.saw.clone(), Some(fix.clone())),
        (_, Ok(true)) => {
            let fix = standing.unknown();
            (
                fix.as_ref().map_or_else(String::new, |fix| fix.saw.clone()),
                fix,
            )
        }
    };
    Check {
        status,
        detail,
        ran: Some(host.ran),
        answers: Some(host.came),
        waits: (fix.is_none() && status == Status::NotRun).then_some(Wait::Host),
        fix,
        listed: listed(host, branch, rule),
        ..Check::new(RULE, None, "dod")
    }
}

/// Why the rule is not read on another host, which leaves an agent nothing to fix.
fn unread(standing: &Standing, holds: &Result<bool, Fix>, main: &str) -> String {
    let saw = match (holds, standing.unknown()) {
        (Err(why), _) => format!("{}. To mend that, {}", why.saw, why.write),
        (Ok(_), Some(why)) => format!("{HOLDS_THERE}{main}, and {}", why.saw),
        (Ok(_), None) => {
            format!("{HOLDS_THERE}{main}, and nothing that dod can read there stops a merge")
        }
    };
    format!(
        "{saw}. On a host other than GitHub this rule is never met. If origin is a short name for \
         a project on GitHub, run `git remote set-url origin {ADDRESS}`"
    )
}

/// What the active rulesets ask of a merge.
struct MergeRule<'a> {
    checks: Vec<&'a str>,
    /// What they leave open, each as GitHub names its setting.
    missing: Vec<&'static str>,
}

impl<'a> MergeRule<'a> {
    fn of(rules: &'a [Rule]) -> Self {
        let has = |kind: &str| rules.iter().any(|rule| rule.kind == kind);
        let required = |rule: &&Rule| {
            rule.kind == "required_status_checks" && !rule.parameters.checks.is_empty()
        };
        let mut checks: Vec<&str> = rules
            .iter()
            .filter(required)
            .flat_map(|rule| rule.parameters.checks.iter().map(|c| c.context.as_str()))
            .collect();
        checks.sort_unstable();
        checks.dedup();
        let up_to_date = rules
            .iter()
            .filter(required)
            .any(|rule| rule.parameters.up_to_date);
        let settings = [
            (
                !checks.is_empty(),
                "Require status checks to pass, with the check that runs dod",
            ),
            (
                up_to_date,
                "Require branches to be up to date before merging",
            ),
            (has("deletion"), "Restrict deletions"),
            (has("non_fast_forward"), "Block force pushes"),
        ];
        let missing = settings.into_iter().filter(|(there, _)| !there);
        Self {
            missing: missing.map(|(_, setting)| setting).collect(),
            checks,
        }
    }
}

/// Asks GitHub for the merge rule on main, unless it already `refused` to answer.
pub fn ask_rule(host: &mut Host, refused: Option<&Gap>) {
    host.ask_rules(refused, |rules| !MergeRule::of(rules).missing.is_empty());
}

/// The merge rule's faults, which refuse nothing: only the project's owner can set it.
fn listed(host: &Host, branch: &str, rule: Result<MergeRule, &Gap>) -> Vec<Listed> {
    if let (Site::Elsewhere, Err(gap)) = (host.site, &rule) {
        return vec![Listed {
            saw: format!("the merge rule on {branch} is not known: {}", gap.why),
            write: format!(
                "{}: a merge should need a branch that holds all of {branch}, and nobody should \
                 be able to delete {branch} or to force a push to it",
                gap.mend
            ),
        }];
    }
    // Where the branch itself could not be read, the check already says why.
    let (Some(repository), Ok(_)) = (&host.repository, &host.main) else {
        return Vec::new();
    };
    let rule = match rule {
        Ok(rule) => rule,
        Err(gap) => {
            return vec![Listed {
                saw: format!("the merge rule on {branch} could not be read: {}", gap.why),
                write: gap.write(),
            }];
        }
    };
    if rule.missing.is_empty() {
        return Vec::new();
    }
    let settings = settings(repository);
    let missing = rule.missing.join("; ");
    vec![if host.is_classic {
        Listed {
            saw: format!(
                "{branch} has classic branch protection, which dod cannot read, and its rulesets \
                 do not ask for: {missing}"
            ),
            write: format!(
                "add those to an active ruleset for {branch} at {settings}, which anyone can \
                 read, and then remove the classic protection"
            ),
        }
    } else {
        Listed {
            saw: match host.rules.as_ref().map(Vec::len) {
                Ok(0) => format!("no merge rule holds {branch} on GitHub"),
                _ => format!("the merge rule on {branch} does not ask for: {missing}"),
            },
            write: format!("set in an active ruleset for {branch} at {settings}: {missing}"),
        }
    }]
}
