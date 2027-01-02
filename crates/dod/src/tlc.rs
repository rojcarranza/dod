//! Runs TLC, the model checker of TLA+, on a copy of the change. Each config is one test, which
//! passes when TLC gives the verdict that the config declares.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Instant;

use dod_core::{File, Test, Verdict, all_pins, model_test};

use crate::command_line::{all_tests_at, found};
use crate::github::without_token;
use crate::model_pins;
use crate::pins::{self, State};
use crate::report::{Fix, Listed, checksum};
use crate::runners::Ran;
use crate::sides::Tree;
use crate::toolchain::{find, find_file, text};

const JAR: &str = "tla2tools.jar";
/// What Java takes from a shell beside its arguments. One commit has to get one verdict.
pub const VARIABLES: [&str; 4] = [
    "CLASSPATH",
    "JAVA_TOOL_OPTIONS",
    "JDK_JAVA_OPTIONS",
    "_JAVA_OPTIONS",
];
/// The name under which a config declares that TLC finds a state with no step out of it.
const DEADLOCK: &str = "deadlock";

/// The configs that a command names, and folders of them.
#[derive(Clone, PartialEq, Eq)]
pub struct Selection {
    paths: Vec<String>,
}

impl Selection {
    /// `words` are those after `tlc`.
    pub fn parse(words: &[String]) -> Result<Self, String> {
        let paths = all_tests_at("tlc", words)?;
        Ok(Self { paths })
    }
}

/// The configs that a command chooses: in a folder, each file that ends in `.cfg`.
pub fn list(root: &Path, selection: &Selection) -> Vec<String> {
    found(root, &selection.paths, |path| {
        path.is_file() && path.extension().is_some_and(|end| end == "cfg")
    })
}

/// Whether a file is a config that TLC checks, as one test. Other tools keep settings in a `.cfg`
/// too, and declare no verdict there.
pub fn is_config(name: &str, content: &[u8]) -> bool {
    let declares = |line: &str| {
        let note = line.trim().strip_prefix("\\*");
        note.is_some_and(|note| note.trim().starts_with("Verdict:"))
    };
    name.ends_with(".cfg") && String::from_utf8_lossy(content).lines().any(declares)
}

/// Each config that a command chooses, by whether it declares that a promise breaks. `Err` says
/// what is wrong with each that dod cannot read.
pub fn must_break(root: &Path, selection: &Selection) -> Result<Vec<bool>, String> {
    let mut breaks = Vec::new();
    let mut unread = String::new();
    for name in list(root, selection) {
        match config(root, &name) {
            Ok(config) => breaks.push(matches!(config.declared, Verdict::Breaks(_))),
            Err(why) => unread.push_str(&format!("{name}: {why}\n")),
        }
    }
    if unread.is_empty() {
        Ok(breaks)
    } else {
        Err(unread)
    }
}

/// A config as dod reads it, or why it cannot.
fn config(root: &Path, name: &str) -> Result<Config, String> {
    let path = root.join(name);
    let text = std::fs::read_to_string(&path).map_err(|why| format!("not readable: {why}"))?;
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    Config::read(&file, &text)
}

/// What dod reads of a config before TLC does.
struct Config {
    declared: Verdict,
    /// The file of its module, in the config's own folder.
    spec: String,
    invariants: Vec<String>,
    /// Its properties over time, which TLC does not always name when one breaks.
    properties: Vec<String>,
}

impl Config {
    fn read(name: &str, text: &str) -> Result<Self, String> {
        let notes = |key: &str| -> Vec<&str> {
            let lines = text.lines();
            lines
                .filter_map(|line| line.trim().strip_prefix("\\*")?.trim().strip_prefix(key))
                .map(str::trim)
                .collect()
        };
        const HOW: &str = "`\\* Verdict: holds`, or `\\* Verdict: breaks <name>` with the name of \
                           the invariant or property that breaks";
        let declared = match notes("Verdict:")[..] {
            [] => return Err(format!("it declares no verdict. Write the line {HOW}")),
            ["holds"] => Verdict::Holds,
            [verdict] => match verdict.split_whitespace().collect::<Vec<_>>()[..] {
                ["breaks", name] => Verdict::Breaks(name.into()),
                _ => return Err(format!("`{verdict}` is no verdict. Write {HOW}")),
            },
            _ => return Err("it declares more than one verdict".into()),
        };
        let spec = match notes("Spec:")[..] {
            [] => format!("{}.tla", name.strip_suffix(".cfg").unwrap_or(name)),
            [spec] if !spec.contains(['/', '\\']) && spec.ends_with(".tla") => spec.into(),
            [spec] => return Err(format!("`{spec}` is no `.tla` file beside it")),
            _ => return Err("it names more than one spec".into()),
        };
        let invariants = named(text, ["INVARIANT", "INVARIANTS"]);
        let properties = named(text, ["PROPERTY", "PROPERTIES"]);
        if declared == Verdict::Holds && invariants.is_empty() && properties.is_empty() {
            return Err("it names no INVARIANT and no PROPERTY that could break".into());
        }
        Ok(Self {
            declared,
            spec,
            invariants,
            properties,
        })
    }

    /// What it has TLC check.
    fn promises(&self) -> impl Iterator<Item = &String> {
        self.invariants.iter().chain(&self.properties)
    }
}

/// The names that stand under one of these keywords of a config.
fn named(text: &str, keys: [&str; 2]) -> Vec<String> {
    const KEYWORDS: [&str; 18] = [
        "ACTION_CONSTRAINT",
        "ACTION_CONSTRAINTS",
        "ALIAS",
        "CHECK_DEADLOCK",
        "CONSTANT",
        "CONSTANTS",
        "CONSTRAINT",
        "CONSTRAINTS",
        "INIT",
        "INVARIANT",
        "INVARIANTS",
        "NEXT",
        "POSTCONDITION",
        "PROPERTIES",
        "PROPERTY",
        "SPECIFICATION",
        "SYMMETRY",
        "VIEW",
    ];
    let mut names = Vec::new();
    let mut inside = false;
    let plain = without_comments(text);
    for word in plain.split(|c: char| c.is_whitespace() || c == ',') {
        if KEYWORDS.contains(&word) {
            inside = keys.contains(&word);
        } else if inside && !word.is_empty() {
            names.push(word.into());
        }
    }
    names
}

/// A comment runs from `\*` to the end of its line, or stands between `(*` and `*)`, which nest.
fn without_comments(text: &str) -> String {
    let mut plain = String::new();
    let mut depth = 0;
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        let mark = ["(*", "*)", "\\*"]
            .into_iter()
            .find(|m| rest.starts_with(m));
        match mark {
            Some("(*") => depth += 1,
            Some("*)") if depth > 0 => depth -= 1,
            Some("\\*") if depth == 0 => {
                rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
                continue;
            }
            _ => {
                if depth == 0 {
                    plain.push(letter);
                }
                rest = &rest[letter.len_utf8()..];
                continue;
            }
        }
        rest = &rest[2..];
    }
    plain
}

pub struct Tlc<'a> {
    java: Result<PathBuf, String>,
    /// dod's own copy of the file, which takes in no other file from beside it, and its SHA-256.
    jar: Result<(PathBuf, String), String>,
    tree: &'a Tree,
}

impl<'a> Tlc<'a> {
    pub fn new(project: &Path, tree: &'a Tree) -> Self {
        let copy = || {
            let found = find_file(project, JAR)?;
            let failed = |why| format!("{JAR} cannot be read: {why}");
            let content = std::fs::read(found).map_err(failed)?;
            let folder = tree.target().join("tlc");
            let jar = folder.join(JAR);
            std::fs::create_dir_all(&folder)
                .and_then(|()| std::fs::write(&jar, &content))
                .map_err(failed)?;
            Ok((jar, checksum(&content)))
        };
        Self {
            java: find(project, "java"),
            jar: copy(),
            tree,
        }
    }

    fn command(&self, at: &Path) -> Result<Command, String> {
        let mut command = Command::new(self.java.as_ref()?);
        for name in VARIABLES {
            command.env_remove(name);
        }
        without_token(&mut command)
            .current_dir(at)
            .stdin(Stdio::null());
        Ok(command)
    }

    /// The version in the line `openjdk version "21.0.12.1" 2026-10-20 LTS`.
    fn java_version(&self) -> Result<String, String> {
        let out = started(self.command(&self.tree.root)?.arg("-version"))?;
        let printed = text(&out);
        let version = printed.split('"').nth(1).filter(|_| out.status.success());
        let version = version.ok_or_else(|| printed.trim().to_string())?;
        Ok(pins::java_version(version))
    }

    /// Whether the Java and the file with TLC are the pinned ones. Both have to be.
    pub fn state(&self, tracked: &[File], rule: &str) -> State {
        let root = &self.tree.root;
        let java = pins::JAVA.judge(root, tracked, self.java_version(), rule, "TLC");
        let sha256 = self.jar.as_ref().map(|(_, sha256)| sha256.clone());
        let tools = model_pins::tla2tools(root, tracked, sha256.map_err(String::clone), rule);
        let fixes: Vec<&Fix> = [&tools.fix, &java.fix].into_iter().flatten().collect();
        let all = |part: fn(&Fix) -> &str| {
            let parts: Vec<&str> = fixes.iter().map(|fix| part(fix)).collect();
            parts.join("; and ")
        };
        State {
            pin: all_pins(&[java.pin, tools.pin]),
            version: tools.version,
            fix: (!fixes.is_empty()).then(|| Fix {
                saw: all(|fix| &fix.saw),
                cause: format!(
                    "the {rule} check counts only from the tla2tools file and the Java that the \
                     project pins"
                ),
                write: all(|fix| &fix.write),
            }),
            issues: tools.issues.into_iter().chain(java.issues).collect(),
            log: java.log,
        }
    }

    /// Checks each config. The log says of each one that failed what it declares and what TLC said.
    pub fn run(&self, selection: &Selection) -> (Ran, String) {
        let timer = Instant::now();
        let root = &self.tree.root;
        let mut tests = Vec::new();
        let mut log = String::new();
        let gone = selection.paths.iter().filter(|at| !root.join(at).exists());
        let gone = gone.map(|path| (path.clone(), Err("no such file or folder".into())));
        let judged = list(root, selection).into_iter().map(|config| {
            let judged = self.judge(&config);
            (config, judged)
        });
        let mut said = BTreeMap::new();
        for (name, judged) in gone.chain(judged) {
            let (test, told) = judged.unwrap_or_else(|why| (model_test(None, None, 0), why));
            if !test.passed {
                log.push_str(&format!("{name}: {told}\n"));
                said.insert(name.clone(), told);
            }
            tests.push((name, test));
        }
        let ran = Ran {
            tests,
            said,
            milliseconds: timer.elapsed().as_millis() as u64,
            ..Ran::none()
        };
        (ran, log)
    }

    /// One config as a test, with what it declares and what TLC said.
    fn judge(&self, name: &str) -> Result<(Test, String), String> {
        let path = self.tree.root.join(name);
        let (Some(folder), Some(file)) = (path.parent(), path.file_name()) else {
            return Err("it is no file".into());
        };
        let file = file.to_string_lossy();
        let config = config(&self.tree.root, name)?;
        if !folder.join(&config.spec).is_file() {
            return Err(format!(
                "{} is not there. Write the line `\\* Spec: <name>.tla` with the file beside it",
                config.spec
            ));
        }
        let store = self.tree.target().join("tlc").join("run");
        // Two configs may have one name in two folders.
        std::fs::remove_dir_all(&store).ok();
        std::fs::create_dir_all(&store).map_err(|why| format!("no temporary folder: {why}"))?;
        let (jar, _) = self.jar.as_ref().map_err(String::clone)?;
        let mut command = self.command(folder)?;
        let mut temporary = std::ffi::OsString::from("-Djava.io.tmpdir=");
        temporary.push(&store);
        command
            .arg("-XX:+UseParallelGC")
            .arg(temporary)
            .arg("-cp")
            .arg(jar)
            .args(["tlc2.TLC", "-tool", "-seed", "1", "-fp", "0"])
            // With several workers, which of two broken promises TLC meets first is chance.
            .args(["-workers", workers(&config.declared)])
            .arg("-metadir")
            .arg(store.join("states"))
            .args(["-config", &file, &config.spec]);
        let out = started(&mut command)?;
        let said = Said::read(&String::from_utf8_lossy(&out.stdout));
        let gave = said.verdict(out.status.code(), &config);
        let test = model_test(Some(&config.declared), gave.as_ref(), said.states());
        let told = match &gave {
            Some(verdict) => shown(verdict),
            None if said.broke_a_property() => {
                "a property breaks, and TLC does not say which. Name one PROPERTY in the config"
                    .into()
            }
            None if said.message(FINISHED).is_some() => {
                "TLC stopped with states left that it did not look at".into()
            }
            None => "TLC gave no verdict".into(),
        };
        let errors = String::from_utf8_lossy(&out.stderr);
        let log = format!(
            "declares: {}; gave: {told}, after {} states\n{}{errors}",
            shown(&config.declared),
            test.cases,
            said.text()
        );
        Ok((test, log))
    }
}

fn workers(declared: &Verdict) -> &'static str {
    match declared {
        Verdict::Holds => "auto",
        Verdict::Breaks(_) => "1",
    }
}

fn shown(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Holds => "holds".into(),
        Verdict::Breaks(name) => format!("breaks {name}"),
    }
}

/// The configs that main has too, and that declare another verdict there or check a promise that
/// they no longer do. A promise that no longer holds could be passed either way.
pub fn redeclared(main: &Path, change: &Path, configs: &[String]) -> Vec<Listed> {
    let mut saw = Vec::new();
    for name in configs {
        let (Ok(old), Ok(new)) = (config(main, name), config(change, name)) else {
            continue;
        };
        if old.declared != new.declared {
            let [old, new] = [&old, &new].map(|config| shown(&config.declared));
            saw.push(format!(
                "{name} declares `{old}` on main and `{new}` in the change"
            ));
        }
        let gone = |promise: &&String| new.promises().all(|kept| kept != *promise);
        let gone: Vec<&str> = old.promises().filter(gone).map(String::as_str).collect();
        if !gone.is_empty() {
            let gone = gone.join(", ");
            saw.push(format!(
                "{name} checks {gone} on main and not in the change"
            ));
        }
    }
    let listed = saw.into_iter().map(|saw| Listed {
        saw,
        write: "see for yourself that the design is meant to change so".into(),
    });
    listed.collect()
}

fn started(command: &mut Command) -> Result<Output, String> {
    command
        .output()
        .map_err(|why| format!("java did not start: {why}"))
}

/// The numbers of TLC's messages, from its class `tlc2.output.EC`.
const FINISHED: u32 = 2193;
const STATES: u32 = 2199;
const INVARIANT: u32 = 2110;
const INVARIANT_AT_START: u32 = 2107;
const PROPERTY_AT_START: u32 = 2108;
const ACTION: u32 = 2112;
const TEMPORAL: u32 = 2116;
const STUCK: u32 = 2114;

/// What TLC printed with `-tool`, which puts each message between two lines with its number.
struct Said(Vec<(u32, String)>);

impl Said {
    fn read(printed: &str) -> Self {
        const START: &str = "@!@!@STARTMSG ";
        const END: &str = "@!@!@ENDMSG ";
        let mut messages: Vec<(u32, String)> = Vec::new();
        for line in printed.lines() {
            if let Some(mark) = line.strip_prefix(START) {
                let number = mark.split(':').next().and_then(|n| n.parse().ok());
                messages.push((number.unwrap_or_default(), String::new()));
            } else if !line.starts_with(END) {
                if messages.is_empty() {
                    messages.push((0, String::new()));
                }
                if let Some((_, text)) = messages.last_mut() {
                    text.push_str(line);
                    text.push('\n');
                }
            }
        }
        Self(messages)
    }

    fn message(&self, number: u32) -> Option<&str> {
        let found = self.0.iter().find(|(of, _)| *of == number);
        found.map(|(_, text)| text.as_str())
    }

    fn text(&self) -> String {
        self.0.iter().map(|(_, text)| text.as_str()).collect()
    }

    /// A number in `24 states generated, 10 distinct states found, 0 states left on queue.`, by the
    /// words behind it.
    fn counted(&self, of: &str) -> Option<usize> {
        let before = self.message(STATES)?.split(of).next()?;
        let number = before.trim_end().rsplit(' ').next()?;
        number.replace(',', "").parse().ok()
    }

    /// The states it found, each counted once. TLC prints no count when the first one it finds
    /// breaks a promise.
    fn states(&self) -> usize {
        let at_start = [INVARIANT_AT_START, PROPERTY_AT_START];
        let is_first = at_start
            .iter()
            .any(|number| self.message(*number).is_some());
        let counted = self.counted("distinct states found");
        counted.unwrap_or(usize::from(is_first))
    }

    fn broke_a_property(&self) -> bool {
        let numbers = [ACTION, PROPERTY_AT_START, TEMPORAL];
        numbers.iter().any(|number| self.message(*number).is_some())
    }

    /// The exit code and the message have to agree. TLC ends with a code of its own when it could
    /// not check at all. It ends with 0 when it looked at everything, and also when the spec itself
    /// stopped it before, with `TLCSet("exit", TRUE)`.
    fn verdict(&self, code: Option<i32>, config: &Config) -> Option<Verdict> {
        let named = |number: u32, kind: &str| {
            let said = self.message(number)?.strip_prefix(kind)?;
            said.split(" is violated").next().map(str::trim)
        };
        let breaks = |name: &str| Verdict::Breaks(name.into());
        // Of a property with several parts, TLC says only where the broken one stands. It checks a
        // part that has to hold in every state as an invariant.
        let only = match &config.properties[..] {
            [one] => Some(one.as_str()),
            _ => None,
        };
        match code? {
            0 if self.counted("states left on queue") == Some(0) => {
                self.message(FINISHED).map(|_| Verdict::Holds)
            }
            11 => self.message(STUCK).map(|_| breaks(DEADLOCK)),
            12 => {
                let named = named(INVARIANT, "Invariant ")
                    .or_else(|| named(INVARIANT_AT_START, "Invariant "))?;
                let whole = config.invariants.iter().any(|name| name == named);
                let only = only.filter(|_| !whole);
                Some(breaks(only.unwrap_or(named)))
            }
            13 if self.broke_a_property() => {
                let named = named(ACTION, "Action property ")
                    .or_else(|| named(PROPERTY_AT_START, "Property "));
                let whole =
                    named.filter(|named| config.properties.iter().any(|name| name == named));
                whole.or(only).map(breaks)
            }
            _ => None,
        }
    }
}
