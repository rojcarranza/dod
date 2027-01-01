//! The format rule on Java files where the project's build names no formatter. google-java-format reads
//! no settings, so one run judges the change, and another only where main sets Spotless up.

use std::collections::BTreeSet;

use dod_core::Pin;

use crate::check::{Code, Outcome, Rule};
use crate::format::{self, Formatted};
use crate::java::{self, AT_ONCE, Java, Program, output};
use crate::java_build::Build;
use crate::java_format::{self, formatted, on_files};
use crate::java_settings::Tool;
use crate::maven_poms::Poms;
use crate::report::Listed;
use crate::toolchain::text;
use crate::under_main::{Batch, Settles, named};
use crate::{pins, spotless};

pub const RULE: Rule<Java> = java_format::rule(
    "google-java-format",
    &pins::GOOGLE_JAVA_FORMAT,
    |java| java::version(java, Program::GoogleJavaFormat),
    parents,
    judge,
);

/// The project's own formatter may stand in a file that dod does not have, and dod's pick would then
/// overrule it without a word.
fn parents(java: &Code<Java>) -> Vec<Listed> {
    let poms = java.tools.settled().change.poms.iter();
    let outside = poms.flat_map(Poms::outside);
    outside
        .map(|(pom, parent)| Listed {
            saw: format!(
                "{pom} has the parent {parent} outside the project, where dod sees no formatter"
            ),
            write: "set Spotless up in the project's own pom.xml, if that parent names a formatter"
                .into(),
        })
        .collect()
}

fn judge(java: &Code<Java>, pin: Pin) -> Outcome {
    if let Some(stop) = java::no_main(java, pin) {
        return stop;
    }
    // The change may have taken main's Spotless out.
    let build = Build::of(java).ok();
    let build = build.filter(|build| spotless::is_of_main(java, *build));
    if let Some(stop) = build.and_then(|build| spotless::stopped(java, build)) {
        return stop;
    }
    let mains =
        build.and_then(|build| spotless::mains(java, build, &java.all_under_main(Tool::Spotless)));
    let own = lay_out(java, &java.own()).unwrap_or_else(Formatted::unavailable);
    format::judge(java, pin, RULE.tool, own, mains, RULE.tool)
}

fn lay_out(java: &Code<Java>, batch: &Batch) -> Result<Formatted, String> {
    let root = java.sides.scratch(batch.root, "java-laid-out")?;
    let places: Vec<&String> = batch.files.keys().collect();
    let mut unread = String::new();
    for places in places.chunks(AT_ONCE) {
        let mut command = java.tools.command(Program::GoogleJavaFormat, &root)?;
        command.arg("--replace");
        command.args(places.iter().map(|place| named(place)));
        let out = output(command)?;
        if out.status.success() {
            continue;
        }
        let said = text(&out);
        // It says so of a file that does not parse, goes on with the others and ends with 1.
        if !said
            .lines()
            .any(|line| line.contains(".java:") && line.contains(": error: "))
        {
            return Err(said);
        }
        unread.push_str(&said);
    }
    let read: BTreeSet<String> = batch.files.keys().cloned().collect();
    let command = |files: &[String]| on_files("google-java-format --replace", files);
    formatted(batch, &root, &read, command, unread)
}
