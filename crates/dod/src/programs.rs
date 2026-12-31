//! Builds the programs that carry a release's version, and asks each which version it is.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use dod_core::{File, Part, Status, parts_status};

use crate::cargo::{self, Program};
use crate::files::Project;
use crate::github::without_token;
use crate::issues::{Issue, or};
use crate::report::{Check, Fix, Listed, timed};
use crate::sides::{Sides, Tree};
use crate::tested::TESTED;
use crate::toolchain::Toolchain;
use crate::{languages, pins, release, versions};

/// A program that reads no `--version` may be a server, which never ends by itself.
const PATIENCE: Duration = Duration::from_secs(10);

const TOOL: &str = "cargo";

/// What asking the programs gave: a part for each, and what mends those that are not there.
#[derive(Default)]
struct Asked {
    parts: Vec<Part>,
    right: Vec<String>,
    saw: Vec<String>,
    listed: Vec<Listed>,
    log: String,
}

impl Asked {
    /// Nothing could be asked, for this reason.
    fn nothing(saw: String, log: String) -> Self {
        Self {
            parts: vec![Part::Unread],
            saw: vec![saw],
            log,
            ..Self::default()
        }
    }
}

/// `versions` are those the tag names.
pub fn check(project: &Project, tracked: &[String], versions: &[String]) -> Result<Check, String> {
    let mut check = Check::new(release::RULE, Some("Rust"), TOOL);
    let read = languages::read(&project.root, tracked);
    let manifests = tracked.iter().filter(|path| path.ends_with("Cargo.toml"));
    check.files = manifests.cloned().collect();
    if check.files.is_empty() {
        check.status = Status::DoesNotApply;
        check.detail = "no Cargo.toml is tracked, so there is no program to build".into();
        check.listed.extend(scripts(&read, versions));
        return Ok(check);
    }
    let toolchain = Toolchain::of(&project.root);
    let sides = Sides::open(
        project,
        tracked,
        &Err("a tag is judged without main".into()),
    )?;
    let tree = &sides.change.tree;
    let found = toolchain.release(&tree.root, &[TOOL]);
    let pinned = pins::RUST.judge(&tree.root, &read, found, release::RULE, TOOL);
    check.tool_version = pinned.version;
    check.issues.extend(pinned.issues);
    if let Some(fix) = pinned.fix {
        check.status = parts_status(&[Part::Unread]);
        check.detail = fix.saw.clone();
        check.fix = Some(fix);
        check.log = pinned.log;
        return Ok(check);
    }

    let (asked, ran) = timed(|| ask(&toolchain, tree, versions));
    check.ran = Some(ran);
    check.log = sides.plain(&asked.log);
    check.listed = asked.listed;
    if asked.parts.is_empty() {
        check.status = Status::DoesNotApply;
        check.detail = format!(
            "no package of version {} has a program",
            versions.join(" or ")
        );
        check.listed.extend(scripts(&read, versions));
        return Ok(check);
    }
    check.status = parts_status(&asked.parts);
    if asked.saw.is_empty() {
        check.detail = asked.right.join(", ");
        return Ok(check);
    }
    let fix = Fix {
        saw: asked.saw.join("; "),
        cause: "a program that ships has to say which version it is, or nobody can tell which \
                release they run"
            .into(),
        write: match check.status {
            Status::Fail => {
                "have the program print its package's version for `--version`, such as by \
                 `env!(\"CARGO_PKG_VERSION\")`, or give the package of one that does not ship a \
                 version of its own"
            }
            _ => "mend what the log names, then run dod release again",
        }
        .into(),
    };
    let issues = asked.saw.into_iter().map(|saw| Issue {
        code: check.log.clone(),
        ..Issue::of(&Fix { saw, ..fix.clone() })
    });
    check.issues = issues.collect();
    check.detail = fix.saw.clone();
    check.fix = Some(fix);
    Ok(check)
}

fn ask(toolchain: &Toolchain, tree: &Tree, versions: &[String]) -> Asked {
    let programs = match cargo::programs(toolchain, tree) {
        Ok(programs) => programs,
        Err(log) => return Asked::nothing("cargo could not build the programs".into(), log),
    };
    // Away from the copy, so that a program which writes where it stands changes nothing there.
    let folder = tree.root.with_extension("asked");
    if let Err(why) = std::fs::create_dir_all(&folder) {
        return Asked::nothing(
            format!("no folder to run the programs in: {why}"),
            String::new(),
        );
    }
    let mut asked = Asked::default();
    for program in programs {
        let Program {
            name,
            version,
            manifest,
            built,
        } = &program;
        if !versions.contains(version) {
            asked.listed.push(Listed {
                saw: format!("{name} has version {version} from {manifest}, so it was not asked"),
                write: "leave it when it does not ship in this release".into(),
            });
            continue;
        }
        let Some(built) = built else {
            asked.listed.push(Listed {
                saw: format!("{name} needs a feature that is off by default, so it was not built"),
                write: "check by hand that it prints its version, when it ships".into(),
            });
            continue;
        };
        let (part, saw) = match printed(built, &folder) {
            Err(why) => (Part::Unread, format!("{name} --version {why}")),
            Ok(text) => match versions::first(&text) {
                Some(first) if first == version => {
                    asked.right.push(format!("{name} prints {version}"));
                    asked.parts.push(Part::There);
                    continue;
                }
                Some(first) => (
                    Part::Missing,
                    format!("{name} prints {first} and not {version}"),
                ),
                None => (
                    Part::Missing,
                    format!("{name} prints no version, and it has {version}"),
                ),
            },
        };
        asked.parts.push(part);
        asked.saw.push(saw);
    }
    asked
}

/// What a program prints for `--version`. It writes to a file, since a pipe that nobody empties
/// or that a child of the program keeps open would hold dod up.
fn printed(program: &Path, folder: &Path) -> Result<String, String> {
    let failed = |why: std::io::Error| format!("did not start: {why}");
    let said = folder.join("said.txt");
    let out = std::fs::File::create(&said).map_err(failed)?;
    let mut command = Command::new(program);
    let mut child = without_token(&mut command)
        .arg("--version")
        .current_dir(folder)
        .stdin(Stdio::null())
        .stderr(out.try_clone().map_err(failed)?)
        .stdout(out)
        .spawn()
        .map_err(failed)?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            break status;
        }
        if started.elapsed() > PATIENCE {
            child.kill().and_then(|()| child.wait()).map_err(failed)?;
            return Err(format!("did not end in {} seconds", PATIENCE.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let text = std::fs::read(&said).map_err(failed)?;
    let text = String::from_utf8_lossy(&text).into_owned();
    if status.success() {
        Ok(text)
    } else {
        Err(format!("ended with {status}"))
    }
}

/// dod starts no script by itself: one that reads no `--version` would do its work.
fn scripts(tracked: &[File], versions: &[String]) -> Option<Listed> {
    let held = TESTED
        .iter()
        .filter(|one| one.ships_scripts)
        .map(|one| one.language);
    let held = held.filter(|language| tracked.iter().any(|file| language.holds(file)));
    let names: Vec<&str> = held.map(languages::name).collect();
    (!names.is_empty()).then(|| Listed {
        saw: format!(
            "dod runs no script, so nothing shows which version a {} program prints",
            or(&names)
        ),
        write: format!(
            "check by hand that each script which ships prints {} for `--version`",
            versions.join(" or ")
        ),
    })
}
