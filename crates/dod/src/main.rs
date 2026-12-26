mod betterleaks;
mod binaries;
mod cargo;
mod cargo_config;
mod changed_lines;
mod check;
mod clippy;
mod command_line;
mod contents;
mod coverage;
mod env_files;
mod files;
mod format;
mod function_lines;
mod github;
mod hidden;
mod included;
mod languages;
mod layer_table;
mod levels;
mod limits;
mod lint;
mod llvm_cov;
mod nextest;
mod nextest_config;
mod notes;
mod pins;
mod programs;
mod proptest;
mod proven_merge;
mod release;
mod report;
mod rule_file;
mod rust_lines;
mod rustfmt;
mod scan;
mod scan_folders;
mod scanner_settings;
mod secrets;
mod settings;
mod shell;
mod shell_settings;
mod shellcheck;
mod shfmt;
mod sides;
mod standard;
mod tests_run;
mod toml_text;
mod toolchain;
mod types;
mod versions;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dod_core::{File, Language};

use check::Code;
use hidden::Hidden;
use proven_merge::Standing;
use report::{Check, Fix};
use shell::Shell;
use toolchain::Toolchain;

const USAGE: &str = "usage: dod check [--static] [--json <file>], dod report [--json <file>], \
                     dod release <tag>, or dod block";
/// The run could not judge, which is neither a pass nor a refusal.
const COULD_NOT_JUDGE: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args == ["block"] {
        print!("{}", standard::BLOCK);
        return ExitCode::SUCCESS;
    }
    let code = match (tag(&args), parse(&args)) {
        (Some(tag), _) => judge_tag(tag),
        // `report` prints what the gate would find, without refusing.
        (None, Some(asked)) => judge(&asked).map(|code| if asked.gate { code } else { 0 }),
        (None, None) => {
            eprintln!("{USAGE}");
            return ExitCode::from(COULD_NOT_JUDGE);
        }
    };
    match code {
        Ok(code) => ExitCode::from(code),
        Err(why) => {
            eprintln!("dod could not judge: {why}");
            ExitCode::from(COULD_NOT_JUDGE)
        }
    }
}

/// The tag that `dod release` is to judge. Git allows none that starts as an option does.
fn tag(args: &[OsString]) -> Option<&str> {
    match args {
        [command, tag] if command == "release" => tag.to_str().filter(|tag| !tag.starts_with('-')),
        _ => None,
    }
}

struct Asked<'a> {
    /// Whether the command may refuse.
    gate: bool,
    /// Whether it judges the first stage alone.
    only_static: bool,
    /// Where the JSON goes.
    json: Option<&'a Path>,
}

fn parse(args: &[OsString]) -> Option<Asked<'_>> {
    let (command, rest) = args.split_first()?;
    let gate = match command.to_str()? {
        "check" => true,
        "report" => false,
        _ => return None,
    };
    let mut asked = Asked {
        gate,
        only_static: false,
        json: None,
    };
    let mut rest = rest.iter();
    while let Some(option) = rest.next() {
        match option.to_str()? {
            "--static" if gate && !asked.only_static => asked.only_static = true,
            "--json" if asked.json.is_none() => asked.json = Some(Path::new(rest.next()?)),
            _ => return None,
        }
    }
    Some(asked)
}

fn judge(asked: &Asked) -> Result<u8, String> {
    let project = files::Project::open()?;
    let json = asked
        .json
        .map(|file| outside(&project.root, file))
        .transpose()?;
    let tracked = project.tracked()?;
    let mut host = github::ask(&project);
    let standing = Standing::of(&host.releases);
    let holds = proven_merge::holds(&project, &host);
    // This computer may know an older main than GitHub does, and its settings would then judge.
    let main = match (&host.main, &holds) {
        (Ok(main), Ok(true)) => Ok(main.newest().to_string()),
        _ => project.main(host.branch.as_deref()),
    };
    let files = languages::read(&project.root, &tracked);
    let (rule_file, stop) = match standing.stop() {
        Some(why) => (
            Check::stopped(rule_file::RULE, None, "dod", &why),
            Some(why),
        ),
        None => {
            let (check, broken) = rule_file::check(&project.root, &tracked, standing.age);
            (check, broken.then(rule_file::stop))
        }
    };
    let stop = stop.as_ref();
    let proven = match stop {
        Some(why) => Check::stopped(proven_merge::RULE, None, "dod", why),
        None => proven_merge::check(&host, &standing, &holds),
    };
    let whole = (rule_file, proven);
    let mut judged = judged(&project, &tracked, &files, &main, whole, stop, asked)?;
    judged.hide_secrets(&mut host);
    let Judged {
        checks,
        first,
        hidden,
    } = judged;
    let code = if asked.only_static {
        first
    } else {
        report::code(&checks)
    };
    let run = report::Run {
        commit: project.commit(),
        main: main.ok(),
        uncommitted: project.uncommitted()?,
        lines: hidden.keep_from_languages(languages::lines(&project.root, &files)),
        standing,
        answers: host.answers,
        only_static: asked.only_static,
        code,
    };
    let report = report::Report::new(run, checks);
    if let Some(file) = json {
        std::fs::write(&file, report.json())
            .map_err(|why| format!("{} cannot be written: {why}", file.display()))?;
    }
    print!("{}", report.text());
    Ok(code)
}

fn judge_tag(tag: &str) -> Result<u8, String> {
    let project = files::Project::open()?;
    let tracked = project.tracked()?;
    let standing = Standing::of(&github::releases(&mut Vec::new()));
    let checks = match standing.stop().or_else(|| standing.unknown()) {
        Some(why) => vec![Check::stopped(release::RULE, None, "dod", &why)],
        None => release::tag(&project, &tracked, tag)?,
    };
    let code = report::code(&checks);
    let uncommitted = project.uncommitted()?;
    print!(
        "{}",
        report::release_text(checks, project.commit().as_deref(), uncommitted)
    );
    Ok(code)
}

struct Judged {
    /// Every check, those of one rule beside each other.
    checks: Vec<Check>,
    /// The exit code of the first stage alone.
    first: u8,
    hidden: Hidden,
}

impl Judged {
    /// Takes every secret out of what the report is to say.
    fn hide_secrets(&mut self, host: &mut github::Host) {
        let names = proven_merge::names(host);
        self.hidden.spare(names.iter().map(String::as_str));
        for check in &mut self.checks {
            // Its own lines name each file with a secret, and quote none.
            if check.rule != secrets::RULE.0 {
                self.hidden.take_quotes(check);
            }
            self.hidden.keep_from(check);
        }
        self.hidden.keep_from_answers(&mut host.answers);
    }
}

/// `whole` holds the two checks that read no code. The others do not run when something has to
/// `stop` the run.
fn judged(
    project: &files::Project,
    tracked: &[String],
    files: &[File],
    main: &Result<String, String>,
    whole: (Check, Check),
    stop: Option<&Fix>,
    asked: &Asked,
) -> Result<Judged, String> {
    let is_judged = |file: &File| languages::JUDGED.iter().any(|l| l.holds(file));
    // A project with no such file needs no copy and no tool.
    let sides = if stop.is_none() && files.iter().any(is_judged) {
        Some(sides::Sides::open(project, tracked, main)?)
    } else {
        None
    };
    let (mut rust, mut shell) = (None, None);
    if let Some(sides) = &sides {
        let root = &project.root;
        rust = Code::gather(Language::Rust, files, sides, |_| Ok(Toolchain::of(root)))?;
        shell = Code::gather(Language::Shell, files, sides, |scripts| {
            Shell::gather(root, sides, scripts)
        })?;
    }
    let (rust, shell) = (rust.as_ref(), shell.as_ref());
    let (rule_file, proven) = whole;
    let mut checks = vec![
        rule_file,
        rustfmt::RULE.check(files, rust, stop),
        shfmt::RULE.check(files, shell, stop),
        clippy::RULE.check(files, rust, stop),
        shellcheck::RULE.check(files, shell, stop),
        function_lines::RULE.check(files, shell, stop),
        types::RULE.check(files, rust, stop),
    ];
    let mut hidden = Hidden::default();
    let mut later = Vec::new();
    let before_proven = checks.len() + 2;
    if let Some(why) = stop {
        let two = [limits::RULE, secrets::RULE];
        checks.extend(two.map(|(rule, tool)| Check::stopped(rule, None, tool, why)));
        checks.push(Check::stopped(release::RULE, None, "dod", why));
        checks.push(Check::stopped(
            tests_run::RULE,
            None,
            tests_run::NEXTEST,
            why,
        ));
        checks.push(Check::stopped(
            coverage::RULE,
            None,
            coverage::LLVM_COV,
            why,
        ));
    } else {
        let contents = contents::Contents::read(project, main)?;
        checks.push(limits::check(project, &contents)?);
        let (secrets, seen) = secrets::check(project, &contents, files)?;
        checks.push(secrets);
        hidden = seen;
        checks.extend(release::check(project, tracked, main)?);
        let coverage = coverage::Coverage::gather(&coverage::Project {
            root: &project.root,
            tracked: files,
            sides: sides.as_ref(),
            toolchain: rust.map(|rust| &rust.tools),
            only_static: asked.only_static,
        })?;
        let layers = tests_run::check(
            &tests_run::Project {
                root: &project.root,
                names: tracked,
                tracked: files,
                rust: rust.map(|rust| (rust.sides, &rust.tools)),
                only_static: asked.only_static,
                notes: coverage.notes(),
            },
            &checks,
        );
        let covered = coverage.check(&layers);
        checks.extend(layers.first);
        later = layers.later;
        later.extend(covered);
    }
    let first = report::code(&checks);
    // Proven merge asks GitHub, so it is no part of the first stage: the tests run with no
    // network too.
    checks.insert(before_proven, proven);
    checks.extend(later);
    Ok(Judged {
        checks,
        first,
        hidden,
    })
}

/// dod writes none of the project's files, so the JSON has to go elsewhere.
fn outside(root: &Path, file: &Path) -> Result<PathBuf, String> {
    let refused = |why: &str| format!("{} {why}", file.display());
    let folder = match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let name = file.file_name().ok_or_else(|| refused("names no file"))?;
    let mut to = folder
        .canonicalize()
        .map_err(|why| refused(&format!("cannot be written: {why}")))?
        .join(name);
    // A link outside the project may lead into it.
    if to.is_symlink() {
        to = to
            .canonicalize()
            .map_err(|why| refused(&format!("cannot be written: {why}")))?;
    }
    let root = root.canonicalize().map_err(|why| why.to_string())?;
    if to.starts_with(root) {
        return Err(refused("is inside the project, where dod writes nothing"));
    }
    Ok(to)
}
