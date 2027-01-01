//! What was asked for: whether the issues that the change names have acceptance lines, and whether
//! the test that each line names ran and passed. dod reads issues on GitHub alone.

use std::collections::BTreeSet;

use dod_core::{Lines, Named, RanTest, Site, asked_status, named};

use crate::acceptance_lines::{self, Line};
use crate::check;
use crate::files::Project;
use crate::github::{self, Gap, Host};
use crate::issues::{Issue, Wait};
use crate::report::{Check, Fix, GithubIssue, checksum, timed};

pub const RULE: &str = "what was asked for";

const PASSED: &str = "acceptance lines whose test passed: ";
const CAUSE: &str = "a change does what was asked once each acceptance line of its issue names a \
                     test that ran and passed";

/// An issue on GitHub.
struct Asks {
    number: u64,
    /// Its acceptance lines and the checksum of its text, or why it could not be read.
    read: Result<(Vec<Line>, String), Gap>,
}

impl Asks {
    fn refused(&self) -> Option<&Gap> {
        self.read.as_ref().err().filter(|gap| gap.is_refused)
    }
}

/// What the change names, as GitHub has it now.
pub struct AskedFor {
    site: Site,
    /// Or why nobody knows which issues the change names.
    issues: Result<Vec<Asks>, Fix>,
    /// Numbers that a commit names and that are pull requests.
    pull_requests: Vec<u64>,
    /// Whether the change has a commit that main lacks.
    has_commit: bool,
    ran: Option<(u64, u64)>,
    answers: usize,
}

impl AskedFor {
    /// `holds` is whether the branch holds main's newest commit, or why that is not known.
    pub fn read(
        project: &Project,
        host: &mut Host,
        holds: &Result<bool, Fix>,
        main: &Result<String, String>,
    ) -> Result<Self, String> {
        let mut asked = Self {
            site: host.site,
            issues: Ok(Vec::new()),
            pull_requests: Vec::new(),
            has_commit: true,
            ran: None,
            answers: 0,
        };
        if host.site == Site::Elsewhere {
            return Ok(asked);
        }
        let commits = match commits(project, holds, main)? {
            Ok(commits) => commits,
            Err(why) => {
                asked.issues = Err(why);
                return Ok(asked);
            }
        };
        asked.has_commit = !commits.is_empty();
        let messages = commits.iter().map(|(_, message)| message);
        let numbers: BTreeSet<u64> = messages
            .flat_map(|text| acceptance_lines::named(text))
            .collect();
        let Some(repository) = host.repository.clone().filter(|_| !numbers.is_empty()) else {
            return Ok(asked);
        };
        let before = github::came(&host.answers);
        let (read, ran) = timed(|| {
            let mut read: Vec<Asks> = Vec::new();
            for number in numbers {
                // Whoever goes on asking past a limit may be shut out for longer.
                let refused = read.last().and_then(Asks::refused).cloned();
                let issue = match refused {
                    Some(gap) => Err(gap),
                    None => github::issue(&mut host.answers, &repository, number),
                };
                match issue {
                    Ok(None) => asked.pull_requests.push(number),
                    Ok(Some(text)) => read.push(Asks {
                        number,
                        read: Ok((acceptance_lines::of(&text), checksum(text.as_bytes()))),
                    }),
                    Err(gap) => read.push(Asks {
                        number,
                        read: Err(gap),
                    }),
                }
            }
            read
        });
        asked.issues = Ok(read);
        asked.ran = Some(ran);
        asked.answers = github::came(&host.answers) - before;
        Ok(asked)
    }

    /// Why GitHub refused to answer, where it did.
    pub fn refused(&self) -> Option<&Gap> {
        self.issues.iter().flatten().find_map(Asks::refused)
    }

    /// `waits` says why a layer did not run or pass, so that a test that is missing may be in that
    /// one.
    pub fn check(&self, ran: &[RanTest], waits: Option<&(Wait, Fix)>) -> Check {
        let known = self.issues.as_ref().ok();
        let lines: Option<Vec<Option<Lines>>> = known.map(|issues| {
            let read = issues.iter().map(|issue| issue.read.as_ref().ok());
            read.map(|read| read.map(|(lines, _)| acceptance_lines::tests(lines, ran)))
                .collect()
        });
        let status = asked_status(self.site, lines.as_deref(), ran, waits.is_none());
        if self.site == Site::Elsewhere {
            return Check {
                status,
                detail:
                    "dod reads no issue on a host other than GitHub, so it cannot see what was \
                         asked for. Hold the change against its request yourself"
                        .into(),
                waits: Some(Wait::Host),
                ..Check::new(RULE, None, "dod")
            };
        }
        let check = match &self.issues {
            Ok(issues) => self.said(issues, ran, waits),
            Err(why) => Check::refused(RULE, None, "dod", why),
        };
        Check {
            status,
            answers: Some(self.answers),
            ran: self.ran,
            ..check
        }
    }

    /// What a pass says, or everything that is at fault. What only waits is named where nothing is.
    fn said(&self, issues: &[Asks], ran: &[RanTest], waits: Option<&(Wait, Fix)>) -> Check {
        let mut faults = Faults::default();
        let mut waiting = Vec::new();
        if issues.is_empty() {
            let (saw, write) = self.unnamed();
            faults.one(saw, write);
        }
        for issue in issues {
            let number = issue.number;
            let lines = match &issue.read {
                Ok((lines, _)) => lines,
                Err(gap) => {
                    let saw = format!("dod could not read issue #{number}: {}", gap.why);
                    faults.one(saw, &gap.mend);
                    continue;
                }
            };
            if lines.is_empty() {
                faults.one(
                    format!("issue #{number} has no acceptance line"),
                    "give the issue a task-list line for each thing it asks, such as \
                     `- [ ] It doubles two. Test: doubles_two`",
                );
            }
            let no_test = lines.iter().filter(|line| line.test(ran).is_none());
            let no_test: Vec<String> = no_test.map(|l| format!("\"{}\"", plain(&l.says))).collect();
            if !no_test.is_empty() {
                let write = "end each acceptance line with `Test: <name>`, the name of a test that shows it";
                faults.add(
                    format!(
                        "acceptance lines of issue #{number} that name no test: {}",
                        no_test.join(", ")
                    ),
                    write,
                );
                for line in no_test {
                    let saw =
                        format!("an acceptance line of issue #{number} names no test: {line}");
                    faults.issue(saw, write, None);
                }
            }
            let (failed, missing) = (
                tests(lines, ran, Named::Failed),
                tests(lines, ran, Named::Missing),
            );
            if !failed.is_empty() {
                // Each is an issue of its layer already.
                faults.add(
                    format!(
                        "tests that issue #{number} names and that did not pass: {}",
                        failed.join(", ")
                    ),
                    "mend the code or the test",
                );
            }
            if waits.is_some() {
                waiting.extend(missing);
            } else if !missing.is_empty() {
                let write =
                    "write the test in a layer that dod runs, or correct its name in the issue";
                faults.add(
                    format!(
                        "tests that issue #{number} names and that no layer ran: {}",
                        missing.join(", ")
                    ),
                    write,
                );
                for test in missing {
                    let saw = format!("no layer ran `{test}`, which issue #{number} names");
                    faults.issue(saw, write, Some(test));
                }
            }
        }
        let fix = match waits {
            _ if !faults.saw.is_empty() => faults.fix(),
            Some((_, why)) if !waiting.is_empty() => Fix {
                saw: format!(
                    "tests that did not run yet: {}, since {}",
                    waiting.join(", "),
                    why.saw
                ),
                cause: CAUSE.into(),
                write: why.write.clone(),
            },
            _ => {
                return Check {
                    detail: passed(issues),
                    ..Check::new(RULE, None, "dod")
                };
            }
        };
        let waits = waits.filter(|_| faults.issues.is_empty());
        Check {
            waits: waits.map(|(wait, _)| wait.clone()),
            issues: faults.issues,
            ..Check::refused(RULE, None, "dod", &fix)
        }
    }

    /// Why no issue is named, and what names one.
    fn unnamed(&self) -> (String, &'static str) {
        if !self.has_commit {
            let saw = "the change has no commit that main lacks, so none names an issue";
            return (
                saw.into(),
                "commit the change on a branch, with `Closes #<number>` for its issue in the message",
            );
        }
        let mut saw = String::from("no commit of the change names an issue");
        if !self.pull_requests.is_empty() {
            let numbers = self.pull_requests.iter().map(|number| format!("#{number}"));
            let numbers: Vec<String> = numbers.collect();
            saw.push_str(&format!(
                ". It names a pull request: {}",
                numbers.join(", ")
            ));
        }
        let write = "add `Closes #<number>`, `Fixes #<number>` or `Refs #<number>` for the issue \
                     that asks for the change to the message of one of its commits";
        (saw, write)
    }

    /// What the report keeps of each issue.
    pub fn entries(&self) -> Vec<GithubIssue> {
        let issues = self.issues.as_deref().unwrap_or_default().iter();
        let entry = |issue: &Asks| GithubIssue {
            number: issue.number,
            text_sha256: issue.read.as_ref().ok().map(|(_, sha256)| sha256.clone()),
        };
        issues.map(entry).collect()
    }
}

/// Why the rule refuses: all of it in one text, and one issue for each thing to fix.
#[derive(Default)]
struct Faults {
    saw: Vec<String>,
    write: Vec<String>,
    issues: Vec<Issue>,
}

impl Faults {
    /// For the text alone.
    fn add(&mut self, saw: String, write: &str) {
        self.saw.push(saw);
        if !self.write.iter().any(|said| said == write) {
            self.write.push(write.into());
        }
    }

    fn issue(&mut self, saw: String, write: &str, name: Option<String>) {
        self.issues.push(Issue {
            name,
            ..Issue::of(&Fix {
                saw,
                cause: CAUSE.into(),
                write: format!("{write}, then run `dod check` again"),
            })
        });
    }

    /// One thing to fix, which the text and the issue say in the same words.
    fn one(&mut self, saw: String, write: &str) {
        self.add(saw.clone(), write);
        self.issue(saw, write, None);
    }

    fn fix(&self) -> Fix {
        Fix {
            saw: self.saw.join("; "),
            cause: CAUSE.into(),
            write: format!("{}, then run dod check again", self.write.join("; ")),
        }
    }
}

/// The change's commits, or why nobody knows all of them.
fn commits(
    project: &Project,
    holds: &Result<bool, Fix>,
    main: &Result<String, String>,
) -> Result<Result<Vec<(String, String)>, Fix>, String> {
    // The commits of a main that is older than GitHub's would count as the change's own.
    if let Err(why) = holds {
        return Ok(Err(Fix {
            cause: "the issues are on GitHub, and only main's newest commit there says which \
                    commits are the change's"
                .into(),
            ..why.clone()
        }));
    }
    let main = match main {
        Ok(main) => main,
        Err(why) => {
            return Ok(Err(Fix {
                cause: "the change is every commit that main lacks".into(),
                ..check::no_main(why)
            }));
        }
    };
    let commits = project.messages(main)?;
    let names: Vec<&str> = commits.iter().map(|(name, _)| name.as_str()).collect();
    Ok(match project.cut(&names)? {
        None => Ok(commits),
        Some(cut) => Err(Fix {
            saw: format!("this clone's history is cut off at {cut}, a commit of the change"),
            cause: "a commit before that one may name another issue".into(),
            write: "run `git fetch --unshallow origin`, then run dod check again".into(),
        }),
    })
}

/// The tests that became this, each once, as the lines name them.
fn tests(lines: &[Line], ran: &[RanTest], which: Named) -> Vec<String> {
    let tests = lines.iter().filter_map(|line| line.test(ran));
    let tests: BTreeSet<&str> = tests.filter(|name| named(name, ran) == which).collect();
    tests.into_iter().map(plain).collect()
}

fn passed(issues: &[Asks]) -> String {
    let lines = issues.iter().flat_map(|issue| &issue.read);
    let lines: usize = lines.map(|(lines, _)| lines.len()).sum();
    let numbers: Vec<String> = issues.iter().map(|i| format!("#{}", i.number)).collect();
    let issue = if issues.len() == 1 { "issue" } else { "issues" };
    format!("{PASSED}{lines}, in {issue} {}", numbers.join(", "))
}

/// How many acceptance lines a pass names, and of which issues.
pub fn points(detail: &str) -> Option<(usize, Vec<u64>)> {
    let (lines, issues) = detail.strip_prefix(PASSED)?.split_once(", in issue")?;
    let numbers = issues.trim_start_matches('s').split(',');
    let numbers = numbers.map(|number| number.trim().strip_prefix('#')?.parse().ok());
    Some((lines.parse().ok()?, numbers.collect::<Option<_>>()?))
}

/// Anyone may write an issue, so its words reach the report short, and with no letter that a
/// terminal takes for an order.
fn plain(words: &str) -> String {
    const MOST: usize = 100;
    let mut letters = words.chars().map(|c| if c.is_control() { ' ' } else { c });
    let mut plain: String = letters.by_ref().take(MOST).collect();
    if letters.next().is_some() {
        plain.push('…');
    }
    plain
}
