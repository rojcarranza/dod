//! The format rule on Java files where the project's build sets Spotless up: the build lays out a copy
//! of the change, under the change's setup and under main's, and what differs then is not laid out as
//! the team has it.

use std::collections::BTreeSet;
use std::path::Path;

use dod_core::{Pin, Status};

use crate::check::{Code, Outcome, Rule, counts};
use crate::format::{self, Formatted, Mains};
use crate::gradle_scripts::is_exact;
use crate::java::{self, Java, Program};
use crate::java_build::{Build, Built};
use crate::java_format::{self, SPOTLESS, formatted};
use crate::java_settings::{JavaSettings, Tool};
use crate::pins;
use crate::report::Listed;
use crate::spotless_setup::{self, Formatter, Setup};
use crate::under_main::{Batch, Settles, ran};

pub const MAVEN: Rule<Java> = java_format::rule(
    SPOTLESS,
    &pins::MAVEN,
    |java| java::version(java, Program::Maven),
    |java| spotless_setup::looser(&java.tools.settled().change),
    |java, pin| judge(java, pin, Build::Maven),
);

pub const GRADLE: Rule<Java> = java_format::rule(
    SPOTLESS,
    &pins::GRADLE,
    |java| java::version(java, Program::Gradle),
    |java| spotless_setup::looser(&java.tools.settled().change),
    |java, pin| judge(java, pin, Build::Gradle),
);

/// What may keep Spotless from its work.
const BUILD: &str = "the build";

/// What Spotless made of one side's copies, with the files it read, by their names in the change.
struct Ran {
    formatted: Formatted,
    read: BTreeSet<String>,
    version: Option<String>,
}

fn judge(java: &Code<Java>, pin: Pin, build: Build) -> Outcome {
    if let Some(stop) = java::no_main(java, pin).or_else(|| java::other_jdk(java, format::RULE)) {
        return stop;
    }
    let of_main = build_of_main(java);
    if let Some(stop) = of_main.and_then(|build| stopped(java, build)) {
        return stop;
    }
    let settled = java.tools.settled();
    let own = run(java, build, &settled.change, &[java.own()], true);
    let read = own.read;
    let mains = of_main.and_then(|build| mains(java, build, java.under_main(Tool::Spotless)));
    let outcome = format::judge(java, pin, SPOTLESS, own.formatted, mains, BUILD);
    told(java, outcome, &read, own.version)
}

/// The build by which main names a Spotless that dod can run. A change may go from Maven to Gradle or
/// back, so it is looked up in main's own.
pub fn build_of_main(java: &Code<Java>) -> Option<Build> {
    let tree = &java.sides.main.as_ref().ok()?.side.tree;
    let build = Build::at(&tree.root, &tree.files()).ok()?;
    let main = java.tools.settled().of_main()?;
    let formatter = spotless_setup::formatter(main, build);
    matches!(formatter, Formatter::Spotless(_)).then_some(build)
}

/// Why main's Spotless cannot judge a change that no longer names it or has another build: main's
/// build and its Java have to be the pinned ones there too.
pub fn stopped(java: &Code<Java>, build: Build) -> Option<Outcome> {
    let (pinned, name) = match build {
        Build::Maven => (&pins::MAVEN, "mvn"),
        Build::Gradle => (&pins::GRADLE, "gradle"),
    };
    let version = java::version(java, build.program());
    if let Some(stop) = java.unpinned(pinned, version, format::RULE, name) {
        // The plain cause asks for the pin back alone, and with the files of both builds at the root
        // two pins are refused, so it would lead in a circle.
        return Some(match Build::of(java).ok() == Some(build) {
            true => stop,
            false => stop.because(
                "main's Spotless judges this change too, by main's build, so take that build's \
                 files out now and its pin in the next change",
            ),
        });
    }
    java::other_jdk(java, format::RULE)
}

/// What main's setup makes of the change, run by main's build.
pub fn mains(
    java: &Code<Java>,
    build: Build,
    batches: Result<Vec<Batch>, String>,
) -> Option<Mains> {
    let main = java.tools.settled().of_main()?;
    let run = |batches: &[Batch]| run(java, build, main, batches, false).formatted;
    ran(batches, run, Formatted::unavailable).map(|formatted| Mains {
        tool: SPOTLESS,
        stops: BUILD,
        formatted,
    })
}

/// Says which files Spotless was given by the build. One that it was not is listed, since no run of it
/// judges that file.
fn told(
    java: &Code<Java>,
    mut outcome: Outcome,
    read: &BTreeSet<String>,
    version: Option<String>,
) -> Outcome {
    let (judged, left): (Vec<String>, Vec<String>) = java
        .files
        .iter()
        .cloned()
        .partition(|file| read.contains(file));
    if !matches!(outcome.status, Status::Pass | Status::Fail) {
        return Outcome { version, ..outcome };
    }
    if !left.is_empty() {
        outcome.listed.push(Listed {
            saw: format!(
                "the build gives Spotless no {}, so no layout in it was judged",
                left.join(", ")
            ),
            write: "have the setup of Spotless for Java take that file in, or take the file out"
                .into(),
        });
    }
    if outcome.status == Status::Pass {
        outcome.detail = format!("Java files read by {SPOTLESS}: {}", judged.len());
        outcome.counts = Some(counts(&judged, std::iter::empty()));
    }
    Outcome {
        files: Some(judged),
        version,
        ..outcome
    }
}

fn run(
    java: &Code<Java>,
    build: Build,
    settings: &JavaSettings,
    batches: &[Batch],
    is_own: bool,
) -> Ran {
    let copy = if is_own {
        "java-spotless"
    } else {
        "java-spotless-main"
    };
    let mut all: Option<Ran> = None;
    for (at, batch) in batches.iter().enumerate() {
        let ran = lay_out(
            java,
            build,
            settings,
            batch,
            &format!("{copy}-{at}"),
            is_own,
        );
        let ran = ran.unwrap_or_else(|why| Ran {
            formatted: Formatted::unavailable(why),
            read: BTreeSet::new(),
            version: None,
        });
        all = Some(match all {
            Some(before) => before.and(ran),
            None => ran,
        });
    }
    all.unwrap_or_else(|| Ran {
        formatted: Formatted::unavailable("no file was given".into()),
        read: BTreeSet::new(),
        version: None,
    })
}

impl Ran {
    fn and(mut self, other: Self) -> Self {
        self.formatted = self.formatted.and(other.formatted);
        self.read.extend(other.read);
        self
    }
}

fn lay_out(
    java: &Code<Java>,
    build: Build,
    settings: &JavaSettings,
    batch: &Batch,
    copy: &str,
    is_own: bool,
) -> Result<Ran, String> {
    let Formatter::Spotless(setup) = spotless_setup::formatter(settings, build) else {
        return Err("the build sets up no Spotless for Java".into());
    };
    let built = build.run(java, batch.root, settings, copy, |command| match build {
        Build::Maven => {
            let version = setup.versions.first().map_or("", String::as_str);
            let execution = setup.execution.iter().map(|id| format!("@{id}"));
            command.args(["-Dspotless.skip=false", "-Dspotless.apply.skip=false"]);
            // Its steps for other files are no part of the rule on Java.
            command.arg("-DspotlessFiles=.*\\.java").arg(format!(
                "com.diffplug.spotless:{}:{version}:apply{}",
                spotless_setup::PLUGIN,
                execution.collect::<String>()
            ));
        }
        Build::Gradle => {
            command.arg("dodLayOut");
        }
    })?;
    let (version, read) = match build {
        Build::Maven => (setup.versions.first().cloned(), indexed(&built)),
        Build::Gradle => (Some(plugin(&built, &setup)?), named(&built)),
    };
    let could_not_read = ["lint error(s)", "Unable to format file"];
    let is_unread = could_not_read
        .iter()
        .any(|said| built.printed.contains(said));
    if !built.is_done && !is_unread {
        return Err(built.printed);
    }
    let read: BTreeSet<String> = read
        .into_iter()
        .filter(|at| batch.files.contains_key(at))
        .collect();
    // Main's may name only folders that the change has moved, and no change could mend that.
    if is_own && read.is_empty() && !is_unread {
        return Err(format!(
            "the build gave Spotless no Java file\n{}",
            built.printed
        ));
    }
    let command = match (build, &setup.execution) {
        (Build::Maven, None) => "`mvn spotless:apply`".to_string(),
        (Build::Maven, Some(id)) => format!("`mvn spotless:apply@{id}`"),
        (Build::Gradle, _) => "`gradle spotlessApply`".into(),
    };
    let log = if is_unread {
        built.printed.clone()
    } else {
        String::new()
    };
    let formatted = formatted(batch, &built.root, &read, |_| command.clone(), log)?;
    Ok(Ran {
        formatted,
        read: read.iter().map(|place| batch.in_change(place)).collect(),
        version,
    })
}

/// The files that Spotless noted in the index of each module of Maven. A line holds a path from the
/// module and the time of the file, and the first holds neither.
fn indexed(built: &Built) -> Vec<String> {
    let mut files = Vec::new();
    for index in built.files("spotless-index") {
        let text = std::fs::read_to_string(&index).unwrap_or_default();
        for line in text.lines().skip(1) {
            let Some((path, _)) = line.rsplit_once(' ') else {
                continue;
            };
            // A project may have its builds write to another folder than `target`.
            let mut modules = index
                .ancestors()
                .skip(1)
                .take_while(|at| at.starts_with(&built.root));
            let file = modules.find_map(|module| {
                let file = module.join(path);
                file.is_file().then_some(file)
            });
            files.extend(file.and_then(|file| built.name(&file.to_string_lossy())));
        }
    }
    files
}

fn named(built: &Built) -> Vec<String> {
    let said = built.said("laid-out");
    said.filter_map(|path| built.name(path)).collect()
}

/// The Spotless that Gradle took, which has to be one that a file pins: a script may compute another.
fn plugin(built: &Built, setup: &Setup) -> Result<String, String> {
    let ran: BTreeSet<String> = built
        .said("spotless")
        .filter_map(|jar| {
            let name = Path::new(jar.trim()).file_stem()?.to_str()?;
            let version = name.strip_prefix("spotless-plugin-gradle-")?;
            is_exact(version).then(|| version.to_string())
        })
        .collect();
    let mut all = ran.iter();
    match (all.next(), all.next()) {
        (Some(version), None) if setup.versions == [version.as_str()] => Ok(version.clone()),
        (None, _) => Err(built.printed.clone()),
        _ => Err(format!(
            "the build files pin Spotless {}, and the build took {}",
            setup.versions.join(" and "),
            ran.into_iter().collect::<Vec<_>>().join(" and ")
        )),
    }
}
