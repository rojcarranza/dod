mod acceptance_lines;
mod adapters;
mod after_merge;
mod alone;
mod as_shell;
mod asked_for;
mod bash_trace;
mod bashcov;
mod bats;
mod betterleaks;
mod binaries;
mod black;
mod bolero;
mod build_settings;
mod cargo;
mod cargo_config;
mod changed_lines;
mod check;
mod clippy;
mod code_lines;
mod command_line;
mod comment;
mod contents;
mod contract;
mod coverage;
mod coverage_words;
mod covered_lines;
mod doc_examples;
mod env_files;
mod exceptions;
mod files;
mod fixes;
mod format;
mod function_lines;
mod generators;
mod github;
mod handover;
mod hidden;
mod honest_tests;
mod included;
mod inert;
mod inputs;
mod issues;
mod join;
mod joined;
mod kept_from;
mod languages;
mod layer_faults;
mod layer_rows;
mod layer_table;
mod levels;
mod limits;
mod line_endings;
mod links;
mod lint;
mod llvm_cov;
mod marked;
mod marks;
mod mypy;
mod needs;
mod nextest;
mod nextest_config;
mod notes;
mod opened;
mod own_skips;
mod pins;
mod plain_git;
mod programs;
mod progress;
mod prop;
mod proven_merge;
mod pytest;
mod pytest_settings;
mod python;
mod python_format;
mod python_functions;
mod python_packages;
mod python_settings;
mod python_source;
mod python_tests;
mod python_watch;
mod release;
mod report;
mod results;
mod ruff;
mod rule_file;
mod run_jobs;
mod runners;
mod rust_attributes;
mod rust_functions;
mod rust_lines;
mod rust_macros;
mod rust_marks;
mod rust_tests;
mod rustfmt;
mod saved;
mod scan;
mod scan_folders;
mod scanner_settings;
mod screen;
mod secrets;
mod settings;
mod shell;
mod shell_lines;
mod shell_marks;
mod shell_settings;
mod shell_tests;
mod shell_tree;
mod shellcheck;
mod shfmt;
mod sides;
mod sources;
mod stage_waits;
mod standard;
mod systems;
mod terminal;
mod test_facts;
mod test_files;
mod tested;
mod tests_run;
mod tlc;
mod toml_text;
mod toolchain;
mod types;
mod under_main;
mod unified_diff;
mod versions;
mod view;
mod workflows;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dod_core::{File, Language, Site, commit_day};

use adapters::Adapters;
use asked_for::AskedFor;
use hidden::Hidden;
use opened::Opened;
use progress::Progress;
use proven_merge::Standing;
use report::{Check, Fix, Report, timed};
use saved::State;
use shell::Shell;
use systems::Systems;
use terminal::{Line, Look, Paper};
use tested::TESTED;
use view::View;

const USAGE: &str = "usage: dod check [--static] [--json <file>], dod report [--json <file>], \
                     dod join [--own <system>] [--json <file>] <folder or file>..., dod release <tag>, \
                     dod show [<number, rule, file, noted, rules, handover, comment or all>], dod prop [--bytes] <file or folder>..., dod block, \
                     or dod --version";
/// The run could not judge, which is neither a pass nor a refusal.
const COULD_NOT_JUDGE: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args == ["block"] {
        print!("{}", standard::BLOCK);
        return ExitCode::SUCCESS;
    }
    if args == ["--version"] {
        println!("dod {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if let Some((command, part)) = args.split_first()
        && command == "show"
        && !part
            .iter()
            .any(|word| word.to_string_lossy().starts_with("--"))
    {
        return show(part);
    }
    let code = if let Some(tag) = tag(&args) {
        judge_tag(tag)
    } else if let Some(results) = results_of(&args) {
        judge_systems(&results)
    } else if let Some(paths) = args.strip_prefix(&["prop".into()]) {
        property_tests(paths)
    } else if let Some(asked) = parse(&args) {
        // `report` prints what the gate would find, without refusing.
        judge(&asked).map(|code| if asked.gate { code } else { 0 })
    } else {
        eprintln!("{USAGE}");
        return ExitCode::from(COULD_NOT_JUDGE);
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

/// What `dod join` is asked.
struct Results<'a> {
    /// The files and folders that it is to read.
    paths: Vec<PathBuf>,
    json: Option<&'a Path>,
    /// The system whose result comes from a computer of the project's own.
    own: Option<&'a str>,
}

fn results_of(args: &[OsString]) -> Option<Results<'_>> {
    let (_, rest) = args
        .split_first()
        .filter(|(command, _)| *command == "join")?;
    let (mut paths, mut json, mut own) = (Vec::new(), None, None);
    let mut rest = rest.iter();
    while let Some(word) = rest.next() {
        if word == "--json" && json.is_none() {
            json = Some(Path::new(rest.next()?));
        } else if word == "--own" && own.is_none() {
            own = Some(rest.next()?.to_str()?);
        } else if word.to_string_lossy().starts_with('-') {
            return None;
        } else {
            paths.push(word.into());
        }
    }
    (!paths.is_empty()).then_some(Results { paths, json, own })
}

/// Opens a part of the last report, and judges nothing.
fn show(part: &[OsString]) -> ExitCode {
    // A rule's name may be two words, such as `tests run`.
    let part: Vec<_> = part.iter().map(|word| word.to_string_lossy()).collect();
    let part = part.join(" ");
    let last = files::Project::open().and_then(|project| Ok((saved::last(&project)?, project)));
    let ((report, changed), project) = match last {
        Ok(last) => last,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(COULD_NOT_JUDGE);
        }
    };
    if part == "comment" {
        return show_comment(&report, changed);
    }
    let paper = Paper::of_output();
    let view = View {
        report: &report,
        width: paper.width,
    };
    let mut lines = Vec::new();
    if let Some(changed) = &changed {
        lines.extend([Line::new(changed, Look::Yellow), Line::default()]);
    }
    let has_screen = part.is_empty()
        && paper.has_keys
        && screen::open(&report, changed.as_deref(), &project.root, paper.color).is_ok();
    match view.show(&part) {
        Ok(_) if has_screen => lines.extend(view.short()),
        Ok(shown) => lines.extend(shown),
        Err(unknown) => {
            eprintln!("{}", unknown.0);
            return ExitCode::from(COULD_NOT_JUDGE);
        }
    }
    paper.print(&lines);
    ExitCode::SUCCESS
}

/// Prints the report as a comment on a pull request. That one stands where nobody sees the files,
/// so an old report gives none.
fn show_comment(report: &Report, changed: Option<String>) -> ExitCode {
    let comment = changed.map_or_else(|| comment::of(report), Err);
    match comment {
        Ok(comment) => {
            print!("{comment}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(COULD_NOT_JUDGE)
        }
    }
}

/// Keeps the report for `dod show`, and prints as much of it as the output takes.
fn tell(project: &files::Project, report: Report, state: State) {
    let paper = Paper::of_output();
    let (report, kept) = saved::save(project, report, state);
    let view = View {
        report: &report,
        width: paper.width,
    };
    if let Err(why) = kept {
        paper.print(&view.whole(false));
        eprintln!("dod show cannot open this report, so all of it is above: {why}");
    } else if paper.width.is_none() {
        paper.print(&view.whole(true));
    } else if paper.has_keys && screen::open(&report, None, &project.root, paper.color).is_ok() {
        paper.print(&view.short());
    } else {
        paper.print(&view.numbered());
    }
}

fn property_tests(paths: &[OsString]) -> Result<u8, String> {
    let words: Vec<String> = paths
        .iter()
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let (text, passed) = prop::report(&prop::Selection::parse(&words)?)?;
    print!("{text}");
    Ok(if passed { 0 } else { 1 })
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
    let progress = Progress::start();
    let Opened {
        project,
        state,
        json,
        tracked,
        mut host,
        standing,
        holds,
        main,
    } = Opened::new(asked.json)?;
    let systems = Systems::read(&project, &tracked, &main);
    let files = languages::read(&project.root, &tracked);
    progress::expect(at_most(&files, asked));
    let (rule_file, stop) = match standing.stop() {
        Some(why) => (
            Check::refused(rule_file::RULE, None, "dod", &why),
            Some(why),
        ),
        None => {
            progress::on(rule_file::RULE, "dod");
            let (check, broken) = rule_file::check(&project.root, &tracked, standing.age);
            (check, broken.then(rule_file::stop))
        }
    };
    let stop = stop.as_ref();
    let asked_for = match stop {
        Some(_) => None,
        None => {
            if host.site == Site::GitHub {
                progress::on(asked_for::RULE, "GitHub");
            }
            Some(AskedFor::read(&project, &mut host, &holds, &main)?)
        }
    };
    let refused = asked_for.as_ref().and_then(AskedFor::refused);
    let proven = match stop {
        Some(why) => vec![Check::stopped(proven_merge::RULE, None, "dod", why)],
        None => {
            proven_merge::ask_rule(&mut host, refused);
            let check = proven_merge::check(&host, &standing, &holds);
            std::iter::once(check).chain(systems.check()).collect()
        }
    };
    let github_issues = asked_for.iter().flat_map(AskedFor::entries).collect();
    let whole = Whole {
        rule_file,
        proven,
        asked_for,
    };
    let known = Known {
        project: &project,
        host: &host,
        tracked: &tracked,
        files: &files,
        main: &main,
        systems: &systems,
    };
    let mut judged = judged(&known, whole, stop, asked)?;
    host.answers.append(&mut judged.answers);
    judged.hide_secrets(&mut host);
    let Judged {
        checks,
        first,
        hidden,
        files,
        ..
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
        github_issues,
        site: host.site,
        only_static: asked.only_static,
        code,
    };
    let report = report::Report::new(run, checks, None);
    write(json, &report)?;
    drop(progress);
    tell(&project, report, state);
    Ok(code)
}

fn write(json: Option<PathBuf>, report: &Report) -> Result<(), String> {
    let Some(file) = json else { return Ok(()) };
    std::fs::write(&file, report.json())
        .map_err(|why| format!("{} cannot be written: {why}", file.display()))
}

/// Judges the results of every system, and reads no more of the project than its commit.
fn judge_systems(results: &Results) -> Result<u8, String> {
    let progress = Progress::start();
    let Opened {
        project,
        state,
        json,
        mut host,
        standing,
        holds,
        main,
        ..
    } = Opened::new(results.json)?;
    let commit = project.commit();
    let named = commit.as_deref();
    let named = named.map(|commit| Systems::read_at(&project, commit, &main).named);
    let proven = match standing.stop() {
        Some(why) => Check::refused(proven_merge::RULE, None, "dod", &why),
        None => {
            proven_merge::ask_rule(&mut host, None);
            proven_merge::check(&host, &standing, &holds)
        }
    };
    let beside = join::Beside {
        named: &named.unwrap_or_default(),
        commit: commit.as_deref(),
        main: &main,
        own: results.own,
    };
    let run = report::Run {
        commit: commit.clone(),
        main: main.clone().ok(),
        uncommitted: false,
        lines: std::collections::BTreeMap::new(),
        standing,
        answers: host.answers,
        github_issues: Vec::new(),
        site: host.site,
        only_static: false,
        code: 1,
    };
    let (mut report, code) = join::report(&beside, results::read(&results.paths), run, proven);
    run_jobs::explain(&mut report);
    write(json, &report)?;
    drop(progress);
    tell(&project, report, state);
    Ok(code)
}

fn judge_tag(tag: &str) -> Result<u8, String> {
    let progress = Progress::start();
    let project = files::Project::open()?;
    let state = State::of(&project)?;
    let tracked = project.tracked()?;
    let standing = Standing::of(&github::release(&mut Vec::new()));
    let checks = match standing.stop().or_else(|| standing.unknown()) {
        Some(why) => vec![Check::refused(release::RULE, None, "dod", &why)],
        None => release::tag(&project, &tracked, tag)?,
    };
    let code = report::code(&checks);
    let run = report::Run {
        commit: project.commit(),
        main: None,
        uncommitted: project.uncommitted()?,
        lines: std::collections::BTreeMap::new(),
        standing,
        answers: Vec::new(),
        github_issues: Vec::new(),
        // It reads nothing of the project's host.
        site: Site::GitHub,
        only_static: false,
        code,
    };
    let report = Report::new(run, checks, Some(tag));
    drop(progress);
    tell(&project, report, state);
    Ok(code)
}

/// How many checks this run may start.
fn at_most(files: &[File], asked: &Asked) -> usize {
    let holds = |language: Language| files.iter().any(|file| language.holds(file));
    // Proven merge, the rule file, what was asked for, files, secrets, release and the three rules
    // on tests and exceptions are about no language.
    let first = 9 + adapters::at_most(files);
    // Eight layers of tests, and of each language those it alone has and its coverage.
    let tested = TESTED.into_iter().filter(|one| holds(one.language));
    let layers = match asked.only_static {
        true => 0,
        false => 8 + tested.map(|one| 1 + one.own_layers).sum::<usize>(),
    };
    first + layers
}

/// What the checks that read code are given.
struct Known<'a> {
    project: &'a files::Project,
    host: &'a github::Host,
    tracked: &'a [String],
    files: &'a [File],
    main: &'a Result<String, String>,
    /// The systems that the gate runs on.
    systems: &'a Systems,
}

struct Judged {
    /// Every check, those of one rule beside each other.
    checks: Vec<Check>,
    /// The exit code of the first stage alone.
    first: u8,
    hidden: Hidden,
    /// Every tracked file, with those that a script has a shell run marked as Shell.
    files: Vec<File>,
    /// What the host answered while the code was judged.
    answers: Vec<github::Answer>,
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

/// What is known before any code is read.
struct Whole {
    rule_file: Check,
    proven: Vec<Check>,
    /// `None` when something has to stop the run.
    asked_for: Option<AskedFor>,
}

/// No check that reads code runs when something has to `stop` the run.
fn judged(
    known: &Known,
    mut whole: Whole,
    stop: Option<&Fix>,
    asked: &Asked,
) -> Result<Judged, String> {
    let Known {
        project,
        host,
        tracked,
        files,
        main,
        systems,
    } = *known;
    let is_judged = |file: &File| languages::JUDGED.iter().any(|l| l.holds(file));
    // A project with no such file needs no copy and no tool.
    let mut sides = if stop.is_none() && files.iter().any(is_judged) {
        Some(sides::Sides::open(project, tracked, main)?)
    } else {
        None
    };
    let root = &project.root;
    let shell = match &mut sides {
        Some(sides) if files.iter().any(|file| Language::Shell.holds(file)) => {
            let shell = Shell::new(root, sides)?;
            as_shell::find(&shell, sides);
            Some(shell)
        }
        _ => None,
    };
    let files = files.to_vec();
    let files = match &sides {
        Some(sides) => sides.change.tree.mark(files),
        None => files,
    };
    let files = &files;
    let code = match &sides {
        Some(sides) => Adapters::gather(root, files, sides, shell)?,
        None => Adapters::default(),
    };
    let mut checks = vec![whole.rule_file];
    checks.extend(code.check(files, stop));
    let mut hidden = Hidden::default();
    let (mut later, mut answers) = (Vec::new(), Vec::new());
    if let Some(why) = stop {
        let two = [limits::RULE, secrets::RULE];
        checks.extend(two.map(|(rule, tool)| Check::stopped(rule, None, tool, why)));
        let others = [
            release::RULE,
            honest_tests::RULE,
            fixes::RULE,
            exceptions::RULE,
            tests_run::RULE,
        ];
        checks.extend(others.map(|rule| Check::stopped(rule, None, "dod", why)));
        let tool = TESTED[0].words.tool;
        checks.push(Check::stopped(coverage::RULE, None, tool, why));
        checks.push(Check::stopped(asked_for::RULE, None, "dod", why));
    } else {
        let contents = contents::Contents::read(project, main)?;
        // Only GitHub runs them.
        if let (Site::GitHub, Some(proven)) = (host.site, whole.proven.first_mut()) {
            proven.listed.extend(workflows::listed(project, &contents)?);
        }
        progress::on(limits::RULE.0, limits::RULE.1);
        checks.push(limits::check(project, &contents, sides.as_ref())?);
        progress::on(secrets::RULE.0, secrets::RULE.1);
        let (secrets, seen) = secrets::check(project, &contents, files)?;
        checks.push(secrets);
        hidden = seen;
        progress::on(release::RULE, "dod");
        checks.extend(release::check(project, tracked, main)?);
        let tests = Tests {
            project,
            site: host.site,
            tracked: files,
            contents: &contents,
            sides: sides.as_ref(),
            code: &code,
        };
        checks.extend(tests.check(&checks)?);
        let of_issue = whole.asked_for.as_ref().and_then(AskedFor::refused);
        let of_release = host.release.as_ref().err().filter(|gap| gap.is_refused);
        // On another host no answer brings a pass, and its report is wanted for what the tests find.
        let of_release = of_release.filter(|_| host.site == Site::GitHub);
        let refused = of_issue.or(of_release);
        let coverage = coverage::Coverage::gather(&coverage::Project {
            root: &project.root,
            tracked: files,
            sides: sides.as_ref(),
            code: &code,
            runs_tests: !asked.only_static && refused.is_none(),
            systems,
        })?;
        let of_layers = tests_run::Project {
            files: project,
            host,
            root: &project.root,
            names: tracked,
            tracked: files,
            sides: sides.as_ref(),
            code: &code,
            only_static: asked.only_static,
            refused,
            notes: coverage.notes(),
        };
        let (judged, layers) = tests_run::check(&of_layers, &checks);
        let before = coverage.read(&judged);
        let left = |last: &_| coverage.left(&judged, &before, last);
        let last = layers.last(judged.waits.clone(), &before.of_tests, left);
        let covered = coverage.check(&judged, before, &last);
        let honest_tests = checks.iter_mut().find(|c| c.rule == honest_tests::RULE);
        if let Some(check) = honest_tests {
            check.listed.extend(judged.alone);
        }
        checks.extend(judged.first);
        later = judged.later;
        later.extend(last.checks);
        later.extend(covered);
        let asked_for = whole.asked_for.as_ref();
        later.extend(asked_for.map(|a| a.check(&last.tests, last.waits.as_ref())));
        answers = last.answers;
    }
    let first = report::code(&checks);
    // Proven merge asks GitHub, so it is no part of the first stage: the tests run with no
    // network too. It comes before the code all the same, since the list is the order to fix in,
    // and what a branch behind main takes in can bring more to fix.
    checks.splice(1..1, whole.proven);
    checks.extend(later);
    Ok(Judged {
        checks,
        first,
        hidden,
        files: files.clone(),
        answers,
    })
}

/// What the rules on skips, on silenced checks and on tests share.
struct Tests<'a> {
    project: &'a files::Project,
    site: Site,
    tracked: &'a [File],
    contents: &'a contents::Contents,
    sides: Option<&'a sides::Sides>,
    code: &'a Adapters<'a>,
}

impl Tests<'_> {
    /// `before` holds the checks whose settings and claims Exceptions counts.
    fn check(&self, before: &[Check]) -> Result<[Check; 3], String> {
        let root = &self.project.root;
        progress::on(honest_tests::RULE, "dod");
        let (sources, took) = timed(|| sources::Sources::gather(self.sides, self.code));
        // Not today, so that one commit gets one verdict on any day.
        let main_day = match &self.contents.main {
            Ok(main) => Ok(commit_day(self.project.made(&main.commit)?)),
            Err(why) => Err(why.clone()),
        };
        let honest_tests = honest_tests::check(&honest_tests::Project {
            code: &languages::code(root, self.tracked),
            sides: self.sides,
            sources: &sources,
            took,
            main_day: &main_day,
            site: self.site,
            unit: &tests_run::unit_paths(root, self.tracked),
        });
        progress::on(fixes::RULE, "dod");
        let fixes = fixes::check(self.project, self.contents, &sources)?;
        progress::on(exceptions::RULE, "dod");
        let exceptions = exceptions::check(&exceptions::Gathered {
            project: self.project,
            contents: self.contents,
            sources: &sources,
            main_day: &main_day,
            site: self.site,
            sides: self.sides,
            checks: before,
        })?;
        Ok([honest_tests, fixes, exceptions])
    }
}
