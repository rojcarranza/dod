//! The release rule: a version that a change raises brings its changelog entry, its notes and a
//! way to roll back. `dod release` judges a tag by the same parts.

use std::collections::BTreeSet;

use dod_core::{
    Given, Part, Release, Status, is_version_file, parts_status, raised, release_status,
};

use crate::files::{At, Project, text};
use crate::issues::Issue;
use crate::notes::{Document, Entry};
use crate::programs;
use crate::report::{Check, Fix, Listed, timed};
use crate::versions::{self, Package, Versions};

pub const RULE: &str = "release";
const NO_NEW: &str = "the change raises no version";
const CHANGELOG: &str = "CHANGELOG.md";

/// Something a release needs that is not there or cannot be read, and what mends it.
struct Need {
    part: Part,
    /// The file that it belongs in, where dod knows it.
    file: Option<String>,
    saw: String,
    write: String,
}

/// The project's files as they are now, and its tags.
struct Files<'a> {
    project: &'a Project,
    tracked: &'a [String],
    has_tags: bool,
    /// The tags on neither the checked-out commit nor a later one.
    earlier: Vec<String>,
    packages: Vec<Package>,
}

/// What was gathered of one or more releases.
#[derive(Default)]
struct Found {
    needs: Vec<Need>,
    listed: Vec<Listed>,
    /// Each line about crash reports, and where it stands.
    stated: Vec<String>,
    files: BTreeSet<String>,
}

impl Found {
    fn reads_versions(&mut self, tracked: &[String]) {
        let files = tracked.iter().filter(|path| is_version_file(path));
        self.files.extend(files.cloned());
    }
}

impl<'a> Files<'a> {
    fn read(project: &'a Project, tracked: &'a [String]) -> Result<Self, String> {
        let packages = versions::packages(tracked, |file| now(project, tracked, file));
        let (has_tags, earlier) = project.tags()?;
        Ok(Self {
            project,
            tracked,
            has_tags,
            earlier,
            packages,
        })
    }

    /// The parts of a release of this version, which are the same for a change and for a tag.
    fn parts(&self, given: &Given, own_tag: Option<&str>, found: &mut Found) -> Vec<Part> {
        let version = &given.version;
        let mut needs = Vec::new();
        let earlier = self.earlier.iter().find(|tag| {
            Some(tag.as_str()) != own_tag && versions::names(tag, given, &self.packages)
        });
        needs.push(earlier.map(|tag| Need {
            part: Part::Missing,
            file: None,
            saw: format!("the earlier tag {tag} names {version} already"),
            write: "give the release a version that no tag names".into(),
        }));
        needs.push(self.changelog(version, found));
        needs.extend(self.notes(version, found));

        let parts = needs
            .iter()
            .map(|need| need.as_ref().map_or(Part::There, |need| need.part));
        let parts = parts.collect();
        for need in needs.into_iter().flatten() {
            // Two files may give one version, whose parts are then looked at twice.
            if found.needs.iter().all(|known| known.saw != need.saw) {
                found.needs.push(need);
            }
        }
        parts
    }

    fn changelog(&self, version: &str, found: &mut Found) -> Option<Need> {
        let write =
            format!("put what changed for users under a heading `## {version}` in {CHANGELOG}");
        let need = |part, saw| {
            Some(Need {
                part,
                file: Some(CHANGELOG.into()),
                saw,
                write,
            })
        };
        let text = match text(&self.project.root, self.tracked, CHANGELOG) {
            Ok(Some(text)) => text,
            Ok(None) => return need(Part::Missing, format!("no {CHANGELOG} is tracked")),
            Err(why) => return need(Part::Unread, format!("{CHANGELOG} cannot be read: {why}")),
        };
        found.files.insert(CHANGELOG.into());
        let packages: Vec<&str> = self.packages.iter().map(|p| p.name.as_str()).collect();
        match Document::read(&text).entry(version, &packages) {
            Entry::There => None,
            Entry::Title => need(
                Part::Missing,
                format!("only the title of {CHANGELOG} names {version}"),
            ),
            Entry::Empty => need(
                Part::Missing,
                format!("nothing stands under the heading for {version} in {CHANGELOG}"),
            ),
            Entry::None => need(
                Part::Missing,
                format!("no heading in {CHANGELOG} names {version}"),
            ),
        }
    }

    /// The notes, and the way to roll back in them.
    fn notes(&self, version: &str, found: &mut Found) -> [Option<Need>; 2] {
        let file = format!("docs/releases/{version}.md");
        let need = |part, saw, write: &str| {
            Some(Need {
                part,
                file: Some(file.clone()),
                saw,
                write: format!("{write} in {file}"),
            })
        };
        let say = "tell users what the release brings them";
        let how = "write how to go back to the version before under `## Roll back`";
        let text = match text(&self.project.root, self.tracked, &file) {
            Ok(Some(text)) => text,
            Ok(None) => {
                let both = format!("{say}, and {how},");
                let gone = need(Part::Missing, format!("no {file} is tracked"), &both);
                let same = need(Part::Missing, format!("no {file} is tracked"), &both);
                return [gone, same];
            }
            Err(why) => {
                let saw = format!("{file} cannot be read: {why}");
                return [need(Part::Unread, saw, say), None];
            }
        };
        let notes = Document::read(&text);
        for (line, words) in notes.crash_reports() {
            let stated = format!("line {line} of {file} says \"{words}\"");
            if !found.stated.contains(&stated) {
                found.stated.push(stated);
            }
        }
        found.files.insert(file.clone());
        let more = (!notes.says_more()).then(|| {
            let saw = format!("{file} says nothing beside its headings and the way to roll back");
            need(Part::Missing, saw, say)
        });
        let back = match notes.roll_back() {
            Some(true) => None,
            Some(false) => {
                let saw = format!("nothing stands under `## Roll back` in {file}");
                need(Part::Missing, saw, how)
            }
            None => need(
                Part::Missing,
                format!("{file} has no heading `## Roll back`"),
                how,
            ),
        };
        [more.flatten(), back]
    }

    /// A copy with no tag at all cannot show that a version was released before.
    fn no_tags(&self) -> Option<Listed> {
        (!self.has_tags).then(|| Listed {
            saw: "this copy has no tag, so nothing shows whether the version was released before"
                .into(),
            write: "fetch the tags by `git fetch --tags`, unless this is the first release".into(),
        })
    }
}

fn now(project: &Project, tracked: &[String], file: &str) -> Result<String, String> {
    text(&project.root, tracked, file)?.ok_or_else(|| "it is not tracked".into())
}

/// Main's files, and the versions they give under the names the files have in the change.
struct Main {
    tracked: Vec<String>,
    versions: Versions,
}

impl Main {
    fn read(project: &Project, tracked: &[String], commit: &str) -> Result<Self, String> {
        let mains = project.names(commit)?;
        let mut versions = versions::versions(&mains, |file| project.text_at(commit, file));
        let moved = |file: &&String| is_version_file(file) && !tracked.contains(file);
        if mains.iter().any(|file| moved(&file)) {
            let renames = project.renames(commit, &At::WorkingCopy)?;
            for given in &mut versions.given {
                let (file, table) = match given.place.split_once(' ') {
                    Some((file, table)) => (file, format!(" {table}")),
                    None => (given.place.as_str(), String::new()),
                };
                if let Some(new) = renames.get(file) {
                    given.place = format!("{new}{table}");
                }
            }
        }
        Ok(Self {
            tracked: mains,
            versions,
        })
    }
}

/// The rule's own check, and a stated one for each line about crash reports.
pub fn check(
    project: &Project,
    tracked: &[String],
    main: &Result<String, String>,
) -> Result<Vec<Check>, String> {
    let (judged, ran) = timed(|| judge(project, tracked, main));
    let (mut check, stated) = judged?;
    check.ran = Some(ran);
    Ok(with_stated(check, stated))
}

fn judge(
    project: &Project,
    tracked: &[String],
    main: &Result<String, String>,
) -> Result<(Check, Vec<String>), String> {
    let mut check = Check::new(RULE, None, "dod");
    let main = match main {
        Ok(commit) => Some(Main::read(project, tracked, commit)?),
        Err(why) => {
            check.fix = Some(Fix {
                saw: format!("main was not found: {why}"),
                cause: "a release is a version higher than main's".into(),
                write: "fetch the branch main with its history, such as by \
                        `git fetch --unshallow` in a shallow clone, then run dod check again"
                    .into(),
            });
            None
        }
    };
    let change = versions::versions(tracked, |file| now(project, tracked, file));
    let mains = main.as_ref().map_or(&[][..], |main| &main.versions.given);
    let mut found = Found::default();
    found.reads_versions(tracked);

    let mut releases: Vec<Release> = change.given.iter().map(bare).collect();
    let new: Vec<Given> = raised(&releases, mains)
        .iter()
        .map(|r| r.given.clone())
        .collect();
    if !new.is_empty() {
        let files = Files::read(project, tracked)?;
        for release in releases
            .iter_mut()
            .filter(|release| new.contains(&release.given))
        {
            release.parts = files.parts(&release.given, None, &mut found);
        }
        found.listed.extend(files.no_tags());
    }
    for (file, why) in main.iter().flat_map(|main| &main.versions.unread) {
        found.listed.push(Listed {
            saw: format!("main's {file} cannot be read, so its version was not compared: {why}"),
            write: "check by hand whether the change raises that version".into(),
        });
    }

    check.status = release_status(
        tracked,
        main.as_ref().map(|main| &main.tracked[..]),
        change.unread.is_empty().then_some(&releases[..]),
        mains,
    );
    let names = |given: &[Given]| -> String {
        let names = given
            .iter()
            .map(|g| format!("{} in {}", g.version, g.place));
        names.collect::<Vec<_>>().join(", ")
    };
    check.detail = match check.status {
        Status::DoesNotApply => {
            "no Cargo.toml, pyproject.toml or VERSION file is tracked, on main or in the change"
                .into()
        }
        Status::Pass if new.is_empty() => NO_NEW.into(),
        Status::Pass => format!(
            "no earlier tag names {}, which has its changelog entry, notes and way to roll back",
            names(&new)
        ),
        _ => {
            let cause = format!(
                "the change raises the version to {}, so it is a release",
                names(&new)
            );
            if check.fix.is_none() {
                let fault = unread(&change).unwrap_or_else(|| mend(&found.needs, cause));
                (check.fix, check.issues) = (Some(fault.0), fault.1);
            }
            check.fix.iter().map(|fix| fix.saw.as_str()).collect()
        }
    };
    check.files = found.files.into_iter().collect();
    check.listed = found.listed;
    Ok((check, found.stated))
}

/// Whether a pass says so of a change with no new version.
pub fn is_none(detail: &str) -> bool {
    detail == NO_NEW
}

fn bare(given: &Given) -> Release {
    Release {
        given: given.clone(),
        parts: Vec::new(),
    }
}

/// `None` when every file that may give a version was read.
fn unread(versions: &Versions) -> Option<(Fix, Vec<Issue>)> {
    let cause = "the file may hold a new version, and dod cannot tell";
    let mend = |files: &str, saw: String| Fix {
        saw,
        cause: cause.into(),
        write: format!("mend {files}, then run dod again"),
    };
    let unread = versions.unread.iter();
    let unread = unread.map(|(file, why)| (file, format!("{file} cannot be read: {why}")));
    let (files, whys): (Vec<&str>, Vec<String>) =
        unread.map(|(file, why)| (file.as_str(), why)).unzip();
    let issues = std::iter::zip(&files, &whys);
    let issues = issues.map(|(file, why)| Issue::of(&mend(file, why.clone())).at(*file));
    let issues = issues.collect();
    let whole = mend(&files.join(" and "), whys.join("; "));
    (!files.is_empty()).then_some((whole, issues))
}

/// What mends all of them, and each by itself.
fn mend(needs: &[Need], cause: String) -> (Fix, Vec<Issue>) {
    let mut writes: Vec<&str> = needs.iter().map(|need| need.write.as_str()).collect();
    writes.dedup();
    let saws: Vec<&str> = needs.iter().map(|need| need.saw.as_str()).collect();
    let issues = needs.iter().map(|need| Issue {
        file: need.file.clone(),
        ..Issue::of(&Fix {
            saw: need.saw.clone(),
            cause: cause.clone(),
            write: need.write.clone(),
        })
    });
    let issues = issues.collect();
    let fix = Fix {
        saw: saws.join("; "),
        cause,
        write: writes.join("; "),
    };
    (fix, issues)
}

fn with_stated(check: Check, stated: Vec<String>) -> Vec<Check> {
    let mut checks = vec![check];
    checks.extend(stated.into_iter().map(|line| Check {
        status: Status::Stated,
        detail: line,
        ..Check::new(RULE, None, "dod")
    }));
    checks
}

/// Judges the checked-out commit as the release that a tag names.
pub fn tag(project: &Project, tracked: &[String], tag: &str) -> Result<Vec<Check>, String> {
    let (judged, ran) = timed(|| judge_tag(project, tracked, tag));
    let (mut check, stated, versions) = judged?;
    check.ran = Some(ran);
    let mut checks = with_stated(check, stated);
    if !versions.is_empty() {
        checks.push(programs::check(project, tracked, &versions)?);
    }
    Ok(checks)
}

/// The check, the lines about crash reports, and the versions of the release.
fn judge_tag(
    project: &Project,
    tracked: &[String],
    tag: &str,
) -> Result<(Check, Vec<String>, Vec<String>), String> {
    let files = Files::read(project, tracked)?;
    let given = versions::versions(tracked, |file| now(project, tracked, file));
    let mut found = Found::default();
    found.reads_versions(tracked);

    let named = |given: &&Given| versions::names(tag, given, &files.packages);
    let (judged, others): (Vec<&Given>, Vec<_>) = given.given.iter().partition(named);
    // Without a version at the root each package has its own, and the tag is one of theirs.
    if given.at_root || judged.is_empty() {
        found.needs.extend(others.iter().map(|other| Need {
            part: Part::Missing,
            file: other.place.split(' ').next().map(String::from),
            saw: format!(
                "the tag {tag} does not name {}, which {} gives",
                other.version, other.place
            ),
            write: "tag the commit whose files give the version that the tag names".into(),
        }));
    }
    if given.given.is_empty() && given.unread.is_empty() {
        found.needs.push(Need {
            part: Part::Missing,
            file: None,
            saw: "no tracked Cargo.toml, pyproject.toml or VERSION file gives a version".into(),
            write: "write the version in one of them".into(),
        });
    }
    match (project.tagged(tag), project.commit()) {
        (Some(tagged), Some(head)) if tagged != head => found.needs.push(Need {
            part: Part::Missing,
            file: None,
            saw: format!("the tag {tag} is on commit {tagged}, and {head} is checked out"),
            write: "check out the tag, then run dod release again".into(),
        }),
        (None, _) => found.listed.push(Listed {
            saw: format!("this copy has no tag {tag}, so dod judged the commit checked out here"),
            write: "put the tag on this commit, or fetch it and check it out".into(),
        }),
        _ => {}
    }
    let mut parts: Vec<Part> = found.needs.iter().map(|need| need.part).collect();
    parts.extend(given.unread.iter().map(|_| Part::Unread));
    for given in &judged {
        parts.extend(files.parts(given, Some(tag), &mut found));
    }
    found.listed.extend(files.no_tags());

    let versions: BTreeSet<String> = judged.iter().map(|given| given.version.clone()).collect();
    let versions: Vec<String> = versions.into_iter().collect();
    let cause = format!("{tag} is the tag of a release, and a release has all its parts");
    let fault =
        unread(&given).or_else(|| (!found.needs.is_empty()).then(|| mend(&found.needs, cause)));
    let (fix, issues) = fault.unzip();
    let detail = match &fix {
        Some(fix) => fix.saw.clone(),
        None => format!(
            "{tag} names {}, which the files give and which has its changelog entry, notes and \
             way to roll back",
            versions.join(" and ")
        ),
    };
    let check = Check {
        status: parts_status(&parts),
        detail,
        fix,
        issues: issues.unwrap_or_default(),
        files: found.files.into_iter().collect(),
        listed: found.listed,
        ..Check::new(RULE, None, "dod")
    };
    Ok((check, found.stated, versions))
}
