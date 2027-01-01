//! The types rule on Java files: the compiler of the pinned Java, started by the project's own build on
//! the code and on its tests, whoever brought an error into it.

use std::collections::{BTreeSet, HashMap, HashSet};

use dod_core::{File, Finding, Language, Pin, Status, ToolRun};

use crate::check::{Code, Outcome, Rule, counts};
use crate::java::{self, Java, Program};
use crate::java_build::{Build, Built};
use crate::java_settings::COMPILER_PLUGIN;
use crate::lint::{Found, marked};
use crate::report::{Check, Fix, Listed};
use crate::ruff::Sources;
use crate::under_main::Settles;
use crate::{languages, pins, types};

const TOOL: &str = "javac";

pub const MAVEN: Rule<Java> = rule(
    &pins::MAVEN,
    |java| java::version(java, Program::Maven),
    |java, pin| judge(java, pin, Build::Maven),
);

pub const GRADLE: Rule<Java> = rule(
    &pins::GRADLE,
    |java| java::version(java, Program::Gradle),
    |java, pin| judge(java, pin, Build::Gradle),
);

const fn rule(
    pinned: &'static pins::Pinned,
    version: fn(&Code<Java>) -> Result<String, String>,
    judge: fn(&Code<Java>, Pin) -> Outcome,
) -> Rule<Java> {
    Rule {
        name: types::NAME,
        language: Language::Java,
        tool: TOOL,
        pinned,
        version,
        looser: |_| Vec::new(),
        judge,
    }
}

pub fn check(tracked: &[File], code: Option<&Code<Java>>, stop: Option<&Fix>) -> Check {
    let Some(java) = code.filter(|_| stop.is_none()) else {
        return MAVEN.check(tracked, code, stop);
    };
    match Build::of(java) {
        Ok(Build::Maven) => MAVEN.check(tracked, code, stop),
        Ok(Build::Gradle) => GRADLE.check(tracked, code, stop),
        Err(fix) => Check {
            status: java.status(Pin::Absent, None),
            files: java.files.clone(),
            ..Check::refused(
                types::NAME,
                Some(languages::name(java.language)),
                TOOL,
                &fix,
            )
        },
    }
}

/// What the compiler gave.
struct Ran {
    run: ToolRun,
    errors: Vec<Found>,
    /// The tracked files that it was given.
    read: BTreeSet<String>,
    log: String,
}

impl Ran {
    fn unavailable(log: String) -> Self {
        Self {
            run: ToolRun::Unavailable,
            errors: Vec::new(),
            read: BTreeSet::new(),
            log,
        }
    }
}

fn judge(java: &Code<Java>, pin: Pin, build: Build) -> Outcome {
    if let Some(stop) = java::other_jdk(java, types::NAME) {
        return stop;
    }
    let ran = compile(java, build).unwrap_or_else(Ran::unavailable);
    let status = java.status(pin, Some(ran.run));
    let version = java.tools.jdk_version().ok();
    let outcome = match status {
        Status::Pass => passed(java, status, ran),
        Status::Fail => failed(java, status, ran),
        _ => {
            let fix = Fix {
                saw: "the build did not compile the code with the pinned Java".into(),
                cause:
                    "it stopped before the compiler judged the code, as it does on a package that \
                        it cannot fetch, or it took another compiler"
                        .into(),
                write: "mend what the log names, then run dod check again".into(),
            };
            Outcome::refused(status, fix, ran.log)
        }
    };
    Outcome { version, ..outcome }
}

fn unread(java: &Code<Java>, ran: &Ran) -> Option<Listed> {
    let unread = java.files.iter().filter(|file| !ran.read.contains(*file));
    let unread: Vec<&str> = unread.map(String::as_str).collect();
    (!unread.is_empty()).then(|| Listed {
        saw: format!(
            "no build compiles {}, so no type in it was judged",
            unread.join(", ")
        ),
        write: "have the build compile it, or take it out".into(),
    })
}

fn passed(java: &Code<Java>, status: Status, ran: Ran) -> Outcome {
    let files: Vec<String> = ran.read.iter().cloned().collect();
    Outcome {
        counts: Some((files.len(), 0)),
        listed: unread(java, &ran).into_iter().collect(),
        files: Some(files.clone()),
        ..Outcome::new(status, format!("Java files compiled: {}", files.len()))
    }
}

fn failed(java: &Code<Java>, status: Status, ran: Ran) -> Outcome {
    let cause = "the whole project has to compile, whichever change broke it";
    let places: Vec<String> = ran.errors.iter().map(Found::place).collect();
    let fix = Fix {
        saw: match places.is_empty() {
            true => "the compiler could not compile the project".into(),
            false => places.join(", "),
        },
        cause: cause.into(),
        write: "mend each error that the log names, then run dod check again".into(),
    };
    let faulty = ran.errors.iter().map(|error| error.finding.file.as_str());
    // A build goes on with no module that needs one that failed.
    let is_whole = unread(java, &ran).is_none() && !places.is_empty();
    Outcome {
        counts: is_whole.then(|| counts(&java.files, faulty)),
        fix: Some(fix),
        issues: ran.errors.iter().map(|error| error.issue(cause)).collect(),
        log: ran.log,
        ..Outcome::new(
            status,
            format!("the compiler finds errors: {}", ran.errors.len()),
        )
    }
}

fn compile(java: &Code<Java>, build: Build) -> Result<Ran, String> {
    let settings = &java.tools.settled().change;
    let root = &java.sides.change.tree.root;
    let built = build.run(
        java,
        root,
        settings,
        "java-compiled",
        |command| match build {
            Build::Maven => {
                command.arg("test-compile").args([
                    "-Dmaven.test.skip=false",
                    "-Dmaven.main.skip=false",
                    "-Dmaven.compiler.failOnError=true",
                    // What these find is judged by the other rules, or is none of dod's.
                    "-Dspotless.check.skip=true",
                    "-Dcheckstyle.skip=true",
                    "-Dpmd.skip=true",
                    "-Dcpd.skip=true",
                ]);
            }
            Build::Gradle => {
                command.arg("dodCompile");
            }
        },
    )?;
    let compiled: Vec<String> = match build {
        Build::Maven => {
            own_compiler(&built)?;
            listed_by_maven(&built)
        }
        Build::Gradle => {
            same_compiler(java, &built)?;
            let said = built.said("compiled");
            said.filter_map(|path| built.name(path)).collect()
        }
    };
    let read = compiled
        .into_iter()
        .filter(|file| java.files.contains(file));
    let read: BTreeSet<String> = read.collect();
    let errors = match build {
        Build::Maven => of_maven(&built),
        Build::Gradle => of_gradle(&built),
    };
    // javac may refuse its own options, or a processor of annotations may fail, at no line of a file.
    let failures = [
        "COMPILATION ERROR",
        "Compilation failure",
        "Compilation failed;",
    ];
    let is_refused = !built.is_done && failures.iter().any(|said| built.printed.contains(said));
    let run = match (errors.is_empty() && !is_refused, built.is_done) {
        (false, _) => ToolRun::Findings,
        (true, true) if !read.is_empty() => ToolRun::Clean,
        (true, true) => {
            let printed = &built.printed;
            return Err(format!("the build compiled no Java file\n{printed}"));
        }
        (true, false) => return Err(built.printed),
    };
    let log = match errors.is_empty() {
        true if run == ToolRun::Findings => built.printed.clone(),
        _ => errors.iter().map(|error| error.shown.as_str()).collect(),
    };
    Ok(Ran {
        run,
        errors,
        read,
        log,
    })
}

/// Maven may take another program than the pinned Java's compiler, or have that one read no types or
/// pass over errors. It says what each of its steps is set to, whether a pom, a property, its config or
/// a parent outside the project set that.
fn own_compiler(built: &Built) -> Result<(), String> {
    let stop = |what: &str| {
        Err(format!(
            "{}\nMaven's compiler step {what}, so the compiler of the pinned Java did not judge the \
             code. Take that setting out\n",
            built.printed
        ))
    };
    if built
        .printed
        .contains(&format!("Toolchain in {COMPILER_PLUGIN}:"))
    {
        return stop("takes the Java of a toolchain");
    }
    let mut steps = built.steps.lines();
    let mut is_any = false;
    while let Some(line) = steps.next() {
        if !line.contains("Configuring mojo") || !line.contains(&format!(":{COMPILER_PLUGIN}:")) {
            continue;
        }
        is_any = true;
        let set = steps
            .by_ref()
            .take_while(|line| !line.contains("-- end configuration --"));
        // `[DEBUG]   (f) proc = only`, where `(s)` stands for one that a method sets.
        let set: HashMap<&str, &str> = set
            .filter_map(|line| line.split_once(") ")?.1.split_once(" = "))
            .collect();
        let is = |name: &str, value: &str| set.get(name) == Some(&value);
        let compiler = set.get("compilerId").copied().unwrap_or("javac");
        if compiler != "javac" {
            return stop(&format!("takes the compiler {compiler}"));
        }
        if let (true, Some(program)) = (is("fork", "true"), set.get("executable")) {
            return stop(&format!("starts the program {program}"));
        }
        if is("proc", "only") || set.values().any(|value| value.contains("-proc:only")) {
            return stop("has proc at \"only\", which reads no types");
        }
        let passes = [
            ("failOnError", "false"),
            ("skip", "true"),
            ("skipMain", "true"),
        ];
        if let Some((name, value)) = passes.iter().find(|(name, value)| is(name, value)) {
            return stop(&format!("has {name} at {value}"));
        }
    }
    match is_any || !built.is_done {
        true => Ok(()),
        false => stop("did not run, or Maven does not say how"),
    }
}

/// Gradle may take a compiler of a toolchain that a script asks for.
fn same_compiler(java: &Code<Java>, built: &Built) -> Result<(), String> {
    if let Some(task) = built.said("other").chain(built.said("unread")).next() {
        return Err(format!(
            "{task} sets a compiler of its own or has it read no types, so no compiler of the pinned \
             Java judged the code\n"
        ));
    }
    let pinned = java.tools.jdk_version()?;
    let of = |said: &str| pins::java_version(said.split(['+', '-']).next().unwrap_or(said));
    match built
        .said("compiler")
        .map(of)
        .find(|version| *version != pinned)
    {
        Some(other) => Err(format!(
            "the build takes the compiler of Java {other}, and {pinned} is pinned: have the \
             toolchain of the build name that one\n"
        )),
        None => Ok(()),
    }
}

/// The files that the compiler plugin of Maven noted for each module.
fn listed_by_maven(built: &Built) -> Vec<String> {
    let lists = built.files("inputFiles.lst").into_iter();
    let texts = lists.filter_map(|list| std::fs::read_to_string(list).ok());
    let files = texts.flat_map(|text| {
        let files = text.lines().filter_map(|line| built.name(line));
        files.collect::<Vec<_>>()
    });
    files.collect()
}

/// Lines such as `[ERROR] /copy/src/A.java:[4,13] incompatible types: ...`, and what follows indented.
/// Maven prints each of them again at its end.
fn of_maven(built: &Built) -> Vec<Found> {
    let mut errors = Errors::new(built);
    let mut lines = built.printed.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(said) = line.strip_prefix("[ERROR] ") else {
            continue;
        };
        let Some((file, rest)) = said.split_once(".java:[") else {
            continue;
        };
        let Some((place, words)) = rest.split_once("] ") else {
            continue;
        };
        let Some((line, column)) = place.split_once(',') else {
            continue;
        };
        let mut words = words.trim().to_string();
        while let Some(more) = lines.next_if(|line| is_more(line)) {
            let more = more.strip_prefix("[ERROR]").unwrap_or(more);
            words.push_str(&format!("; {}", more.trim()));
        }
        errors.add(
            &format!("{file}.java"),
            line.parse().unwrap_or_default(),
            column.parse().ok(),
            words,
        );
    }
    errors.found
}

/// Whether a line goes on with the error above it, as `[ERROR]   symbol:   class B` does.
fn is_more(line: &str) -> bool {
    let line = line.strip_prefix("[ERROR]").unwrap_or(line);
    line.starts_with("  ") && !line.trim().is_empty()
}

/// Lines such as `/copy/src/A.java:4: error: incompatible types: ...`. The code follows, a mark under it
/// and then what else the compiler says. Gradle prints all of it again at its end, set in further.
fn of_gradle(built: &Built) -> Vec<Found> {
    let mut errors = Errors::new(built);
    let mut lines = built.printed.lines().peekable();
    while let Some(line) = lines.next() {
        let margin = &line[..line.len() - line.trim_start().len()];
        let Some((place, words)) = line.split_once(": error: ") else {
            continue;
        };
        let Some((file, at)) = place.trim().rsplit_once(':') else {
            continue;
        };
        if !file.ends_with(".java") {
            continue;
        }
        let mut words = words.trim().to_string();
        let mut column = None;
        let more = |line: &str| {
            let more = line.strip_prefix(margin)?;
            more.starts_with(' ').then(|| more.to_string())
        };
        while let Some(more) = lines.peek().and_then(|line| more(line)) {
            lines.next();
            match (more.trim(), column) {
                ("^", None) => column = Some(more.len()),
                (more, Some(_)) => words.push_str(&format!("; {more}")),
                _ => {}
            }
        }
        errors.add(file, at.parse().unwrap_or_default(), column, words);
    }
    errors.found
}

struct Errors<'b> {
    built: &'b Built,
    sources: Sources<'b>,
    seen: HashSet<String>,
    found: Vec<Found>,
}

impl<'b> Errors<'b> {
    fn new(built: &'b Built) -> Self {
        Self {
            built,
            sources: Sources::new(&built.root),
            seen: HashSet::new(),
            found: Vec::new(),
        }
    }

    fn add(&mut self, file: &str, at: usize, column: Option<usize>, words: String) {
        let whole = self.sources.line(file, at);
        let line = whole.trim().to_string();
        // An error may stand in a file that the build itself wrote.
        let file = self.built.name(file).unwrap_or_else(|| file.into());
        let place = match column {
            Some(column) => format!("{file}:{at}:{column}"),
            None => format!("{file}:{at}"),
        };
        let shown = format!("{place}: {words}\n    {line}\n");
        if !self.seen.insert(shown.clone()) {
            return;
        }
        self.found.push(Found {
            shown,
            finding: Finding {
                check: words.clone(),
                file,
                line,
            },
            // The compiler names none of its errors.
            is_named: false,
            at,
            column,
            code: marked(&whole, at, column.unwrap_or(1)),
            words,
        });
    }
}
