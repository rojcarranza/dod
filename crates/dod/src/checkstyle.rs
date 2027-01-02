//! The lint rule's limit on the length of a Java method, which Checkstyle counts under a config of
//! dod's own. No setting of the project moves the limit.

use dod_core::{Language, Pin};
use roxmltree::{Document, Node, ParsingOptions};

use crate::check::{Code, Outcome, Rule};
use crate::function_lines::{Function, too_long};
use crate::java::{self, AT_ONCE, Java, Program, output};
use crate::lint::{self, Beside, Linted, Words};
use crate::pins;
use crate::report::Listed;
use crate::settings::FUNCTION_LINES;
use crate::sides::put;
use crate::toolchain::text;
use crate::under_main::{Batch, named};

pub const RULE: Rule<Java> = Rule {
    name: lint::RULE,
    language: Language::Java,
    tool: "checkstyle",
    pinned: &pins::CHECKSTYLE,
    version: |java| java::version(java, Program::Checkstyle),
    looser: |_| Vec::new(),
    judge,
};

const CONFIG: &str = "checkstyle.xml";

/// Without `localeLanguage` Checkstyle says the length in the language of the computer.
///
/// Without `haltOnException` a file that does not parse gives an error of its own, and the others are
/// measured all the same.
fn config() -> String {
    let max = FUNCTION_LINES;
    format!(
        "<?xml version=\"1.0\"?>\n\
         <!DOCTYPE module PUBLIC \"-//Checkstyle//DTD Checkstyle Configuration 1.3//EN\" \
         \"https://checkstyle.org/dtds/configuration_1_3.dtd\">\n\
         <module name=\"Checker\"><property name=\"haltOnException\" value=\"false\"/>\
         <property name=\"localeLanguage\" value=\"en\"/>\
         <module name=\"TreeWalker\"><module name=\"MethodLength\">\
         <property name=\"max\" value=\"{max}\"/><property name=\"countEmpty\" value=\"false\"/>\
         </module></module></module>\n"
    )
}

fn judge(java: &Code<Java>, pin: Pin) -> Outcome {
    if let Some(stop) = java::other_jdk(java, lint::RULE) {
        return stop;
    }
    let main = match &java.sides.main {
        Ok(main) => main,
        Err(why) => return java.no_main(pin, why),
    };
    let mut on_main = measure(java, &java.on_main(main));
    lint::rename(&mut on_main.found, &main.renames);
    let words = Words {
        tool: "Checkstyle",
        passed: format!("Java files measured by Checkstyle: {}", java.files.len()),
        unread: "a file is missing or does not parse, so its methods have no known length",
        main_unread: Listed {
            saw: "Checkstyle cannot read every Java file of main, so a long method main has there \
                  reads as new"
                .into(),
            write: "mend that file on main in a change of its own, if such a method refuses this \
                    one"
            .into(),
        },
    };
    let beside = Beside {
        files: java.files.clone(),
        own: measure(java, &java.own()),
        mains: None,
        main: on_main,
    };
    lint::judge(java, pin, beside, words)
}

fn measure(java: &Code<Java>, batch: &Batch) -> Linted {
    let mut linted = Linted {
        found: Vec::new(),
        is_complete: true,
        log: String::new(),
    };
    let places: Vec<&String> = batch.files.keys().collect();
    for places in places.chunks(AT_ONCE) {
        if let Err(why) = read(java, batch, places, &mut linted) {
            linted.is_complete = false;
            linted.log.push_str(&why);
        }
    }
    linted
}

fn read(
    java: &Code<Java>,
    batch: &Batch,
    places: &[&String],
    linted: &mut Linted,
) -> Result<(), String> {
    let above = java.sides.above();
    put(above, CONFIG, config())?;
    let mut command = java.tools.command(Program::Checkstyle, batch.root)?;
    command
        .arg("-c")
        .arg(above.join(CONFIG))
        .args(["-f", "xml"]);
    command.args(places.iter().map(|place| named(place)));
    let out = output(command)?;
    let printed = String::from_utf8_lossy(&out.stdout);
    // A line for the reader follows the report.
    let end = "</checkstyle>";
    let report = printed.find(end).map(|at| &printed[..at + end.len()]);
    let report = report.ok_or_else(|| text(&out))?;
    let options = ParsingOptions::default();
    let report = Document::parse_with_options(report, options).map_err(|why| why.to_string())?;
    let files = report
        .descendants()
        .filter(|node| node.has_tag_name("file"));
    let mut judged = 0;
    for file in files {
        judged += 1;
        let place = batch.place(file.attribute("name").unwrap_or_default());
        let source = std::fs::read(batch.root.join(&place)).unwrap_or_default();
        let mut long = Vec::new();
        for error in file.children().filter(|node| node.has_tag_name("error")) {
            match function(&error, &source) {
                Some(function) => long.push(function),
                None => {
                    linted.is_complete = false;
                    let said = error.attribute("message").unwrap_or_default();
                    linted.log.push_str(&format!("{place}: {}\n", said.trim()));
                }
            }
        }
        let name = batch.in_change(&place);
        linted.found.extend(too_long(&name, &source, &long));
    }
    match judged == places.len() {
        true => Ok(()),
        false => Err(text(&out)),
    }
}

/// The method of a finding, such as `Method work length is 101 lines (max allowed is 100).`, or `None`
/// for an error that is none.
fn function(error: &Node, source: &[u8]) -> Option<Function> {
    let said = error.attribute("message")?.strip_prefix("Method ")?;
    let (name, rest) = said.split_once(" length is ")?;
    let lines = rest.split(' ').next()?;
    let lines = lines
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>();
    let from: usize = error.attribute("line")?.parse().ok()?;
    // It names the first line, where an annotation may stand that many methods have.
    let named = |line: &[u8]| {
        let line = String::from_utf8_lossy(line);
        let mut places = line.match_indices(name).map(|(at, _)| at + name.len());
        places.any(|at| line[at..].trim_start().starts_with('('))
    };
    let own = source.split(|byte| *byte == b'\n').skip(from - 1);
    let after = own.take(ANNOTATIONS).position(named).unwrap_or_default();
    Some(Function {
        at: from + after,
        lines: lines.parse().ok()?,
    })
}

/// How far below its first line the name of a method is looked for.
const ANNOTATIONS: usize = 20;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sides::Folder;
    use std::process::Command;

    // Checkstyle translates its message, and on macOS no variable of dod's keeps Java from the
    // language of the system.
    #[test]
    fn the_length_of_a_method_is_read_where_java_speaks_another_language() {
        let folder = Folder::new().unwrap();
        let path = |name: &str| folder.0.join(name);
        let steps = "    one();\n".repeat(100);
        let code = format!("class Long {{\n  void one() {{\n{steps}  }}\n}}\n");
        std::fs::write(path(CONFIG), config()).unwrap();
        std::fs::write(path("Long.java"), &code).unwrap();
        for language in ["de", "ja"] {
            let out = Command::new("java")
                .arg(format!("-Duser.language={language}"))
                .arg("-jar")
                .arg(java::checkstyle(&folder.0).unwrap())
                .arg("-c")
                .args([path(CONFIG), path("Long.java")])
                .args(["-f", "xml"])
                .output()
                .unwrap();
            let printed = String::from_utf8(out.stdout).unwrap();
            let end = printed.find("</checkstyle>").unwrap() + "</checkstyle>".len();
            let report = Document::parse(&printed[..end]).unwrap();
            let error = report.descendants().find(|node| node.has_tag_name("error"));
            let long = function(&error.unwrap(), code.as_bytes()).unwrap();
            assert_eq!((long.at, long.lines), (2, 102), "{printed}");
        }
    }
}
