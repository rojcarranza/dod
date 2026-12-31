//! Answers the proof cases with the shipped functions. It is no command of dod.
//! The case formats are described in the `.lean` file beside each rule's cases in `proofs/cases/`,
//! those about test layers in `proofs/Rules/LayerCase.lean`, those about coverage in
//! `proofs/Rules/CoverageCase.lean`, those about what was asked for in
//! `proofs/Rules/AcceptanceCase.lean`, those about skips, silenced checks and their marks in
//! `proofs/Rules/ExceptionCase.lean`, and those about several systems in `proofs/Rules/JoinCase.lean`.

use std::io::BufRead;

use dod_core::{
    Age, Block, Changed, Chosen, Command, Covered, Exception, ExceptionState, File, FileState,
    Finding, Given, Held, Hits, Language, Layer, LayerFacts, Layout, Lines, Newest, Package, Part,
    Pin, RanTest, Reach, Release, Runs, Share, Site, Source, Status, SystemRun, Terms, Test,
    ToolRun, Tracked, Verdict, Version, age, all_pins, asked_status, block_state, commit_day,
    count_once, counted, coverage_status, date, done, exception_states, exceptions_status,
    exit_code, file_state, files_status, fixes_status, format_run, honest_tests_status, is_enough,
    is_lower, is_named, is_relaid, joined_lines, joined_status, layer_status, lint_status,
    model_test, named_systems, new_findings, pin_state, prop_test, proven_merge_status, reach,
    release_status, rule_file_status, rule_status, score, secret_status, share, source,
    stage_tests, stricter, system_code, systems_status, terms, tool_status,
};

fn site(word: &str) -> Site {
    match word {
        "github" => Site::GitHub,
        "elsewhere" => Site::Elsewhere,
        _ => panic!("no host is named {word}"),
    }
}

fn status(word: &str) -> Status {
    match word {
        "pass" => Status::Pass,
        "fail" => Status::Fail,
        "does-not-apply" => Status::DoesNotApply,
        "not-run" => Status::NotRun,
        "stated" => Status::Stated,
        _ => panic!("no status is named {word}"),
    }
}

fn name(status: Status) -> &'static str {
    match status {
        Status::Pass => "pass",
        Status::Fail => "fail",
        Status::DoesNotApply => "does-not-apply",
        Status::NotRun => "not-run",
        Status::Stated => "stated",
    }
}

fn run(word: &str) -> Option<ToolRun> {
    match word {
        "not-started" => None,
        "clean" => Some(ToolRun::Clean),
        "findings" => Some(ToolRun::Findings),
        "unavailable" => Some(ToolRun::Unavailable),
        _ => panic!("no run is named {word}"),
    }
}

fn pin(word: &str) -> Pin {
    match word {
        "matches" => Pin::Matches,
        "differs" => Pin::Differs,
        "absent" => Pin::Absent,
        _ => panic!("no pin state is named {word}"),
    }
}

fn pin_name(pin: Pin) -> &'static str {
    match pin {
        Pin::Matches => "matches",
        Pin::Differs => "differs",
        Pin::Absent => "absent",
    }
}

/// The checks of one rule, split by `,`. `-` is a rule with none.
fn checks(word: &str) -> Vec<Status> {
    match word {
        "-" => Vec::new(),
        _ => word.split(',').map(status).collect(),
    }
}

fn language(word: &str) -> Language {
    match word {
        "rust" => Language::Rust,
        "shell" => Language::Shell,
        "python" => Language::Python,
        _ => panic!("no language is named {word}"),
    }
}

/// `<path>`, or `<path>@<program>` for one whose first line names a program.
fn file(word: &str) -> File {
    let (path, program) = match word.split_once('@') {
        Some((path, program)) => (path, Some(program.to_string())),
        None => (word, None),
    };
    File {
        path: path.into(),
        program,
    }
}

/// `-` is no pin file. Files are split by `,` and the versions of one file by `|`.
fn sources(word: &str) -> Vec<Vec<&str>> {
    if word == "-" {
        return Vec::new();
    }
    word.split(',')
        .map(|file| file.split('|').collect())
        .collect()
}

/// The first word is dod's own version. `?` is releases that could not be read, and `-` is none yet.
fn standing(own: &str, tags: &str) -> &'static str {
    let released = match tags {
        "?" => None,
        "-" => Some(Vec::new()),
        _ => Some(tags.split(',').collect::<Vec<_>>()),
    };
    match age(own, released.as_deref()) {
        Age::Newest => "newest",
        Age::Older => "older",
        Age::Unknown => "unknown",
    }
}

/// `?` is a branch that could not be held against main.
fn merge(at: &str, state: &str, holds: &str) -> &'static str {
    let state = match state {
        "newest" => Age::Newest,
        "older" => Age::Older,
        "unknown" => Age::Unknown,
        _ => panic!("no release state is named {state}"),
    };
    let holds = match holds {
        "yes" => Some(true),
        "no" => Some(false),
        "?" => None,
        _ => panic!("no branch reads {holds}"),
    };
    name(proven_merge_status(site(at), state, holds))
}

/// `?` is a side whose findings are not known, and `-` one with none.
fn findings(word: &str) -> Option<Vec<Finding>> {
    let finding = |word: &str| {
        let [check, file, line] = word.split(':').collect::<Vec<_>>()[..] else {
            panic!("no finding reads {word}")
        };
        Finding {
            check: check.into(),
            file: file.into(),
            line: line.into(),
        }
    };
    match word {
        "?" => None,
        "-" => Some(Vec::new()),
        _ => Some(word.split(',').map(finding).collect()),
    }
}

fn lint<'a>(mut words: impl Iterator<Item = &'a str>) -> &'static str {
    let language = language(words.next().expect("a lint case names its language"));
    let state = pin(words.next().expect("a lint case names its pin state"));
    let mut side = || findings(words.next().expect("a lint case names three sides"));
    let (own, mains, main) = (side(), side(), side());
    let tracked: Vec<File> = words.map(file).collect();
    name(lint_status(
        language,
        &tracked,
        state,
        own.as_deref(),
        mains.as_deref(),
        main.as_deref(),
    ))
}

/// `?` is a run that did not finish. Versions are split by `;`, each `<found>/<main>`.
fn versions(word: &str) -> Option<Vec<Version<Finding>>> {
    let version = |word: &str| {
        let (found, main) = word.split_once('/').expect("a version has two sides");
        Version {
            found: findings(found).expect("a version names its findings"),
            main: findings(main).expect("a version names main's findings"),
        }
    };
    (word != "?").then(|| word.split(';').map(version).collect())
}

fn secrets<'a>(mut words: impl Iterator<Item = &'a str>) -> &'static str {
    let state = pin(words.next().expect("a secrets case names its pin state"));
    let mut side = || versions(words.next().expect("a secrets case names two sides"));
    let (own, mains) = (side(), side());
    name(secret_status(state, own.as_deref(), mains.as_deref()))
}

/// The code lines of a file, or `-` for one that is no code, and `b` after them for a built one.
fn held(word: &str) -> Held {
    let lines = word.strip_suffix('b').unwrap_or(word);
    Held {
        code_lines: (lines != "-").then(|| lines.parse().expect("a number of lines")),
        is_built: word.ends_with('b'),
    }
}

/// The result of Files, and how each file stands.
fn files<'a>(words: impl Iterator<Item = &'a str>) -> String {
    let file = |word: &str| {
        let (change, main) = word.split_once('/').expect("a file has two sides");
        (held(change), (main != "none").then(|| held(main)))
    };
    let words: Vec<&str> = words.collect();
    if words == ["?"] {
        return name(files_status(None)).into();
    }
    let files: Vec<_> = words.into_iter().map(file).collect();
    let state = |&(change, main): &(Held, Option<Held>)| match file_state(change, main) {
        FileState::Fine => "fine",
        FileState::Listed => "listed",
        FileState::Older => "older",
        FileState::Refused => "refused",
    };
    std::iter::once(name(files_status(Some(&files))))
        .chain(files.iter().map(state))
        .collect::<Vec<_>>()
        .join(" ")
}

fn new<'a>(mut words: impl Iterator<Item = &'a str>) -> String {
    let mut side = || findings(words.next()?);
    let change = side().expect("a case names the change's findings");
    let main = side().expect("a case names main's findings");
    let new: Vec<String> = new_findings(&change, &main)
        .iter()
        .map(|f| format!("{}:{}:{}", f.check, f.file, f.line))
        .collect();
    if new.is_empty() {
        "-".into()
    } else {
        new.join(",")
    }
}

fn tool<'a>(mut words: impl Iterator<Item = &'a str>) -> &'static str {
    let language = language(words.next().expect("a tool case names its language"));
    let state = pin(words.next().expect("a tool case names its pin state"));
    let started = run(words.next().expect("a tool case names its run"));
    let tracked: Vec<File> = words.map(file).collect();
    name(tool_status(language, &tracked, state, started))
}

/// The tool's run under the change's own settings, and then under main's.
fn both<'a>(mut words: impl Iterator<Item = &'a str>) -> &'static str {
    let language = language(words.next().expect("a tool case names its language"));
    let state = pin(words.next().expect("a tool case names its pin state"));
    let own = run(words.next().expect("a tool case names its own run"));
    let mains = run(words.next().expect("a tool case names main's run"));
    let tracked: Vec<File> = words.map(file).collect();
    name(tool_status(language, &tracked, state, stricter(own, mains)))
}

/// Format, with main's run for each file. `relaid:<run>` is one that the change only laid out anew.
fn format<'a>(mut words: impl Iterator<Item = &'a str>) -> &'static str {
    let language = language(words.next().expect("a format case names its language"));
    let state = pin(words.next().expect("a format case names its pin state"));
    let own = run(words.next().expect("a format case names its own run"));
    let layouts = words.next().expect("a format case names its layouts");
    let layouts = layouts.split(',').filter(|word| *word != "-");
    let layouts: Vec<Layout> = layouts
        .map(|word| {
            let relaid = word.strip_prefix("relaid:");
            Layout {
                is_relaid: relaid.is_some(),
                mains: run(relaid.unwrap_or(word)),
            }
        })
        .collect();
    let tracked: Vec<File> = words.map(file).collect();
    name(tool_status(
        language,
        &tracked,
        state,
        format_run(own, &layouts),
    ))
}

/// `-` is a text with nothing in it, and `?` one that is not there.
fn relaid<'a>(mut words: impl Iterator<Item = &'a str>) -> &'static str {
    let mut text = || match words.next().expect("a relaid case has two texts") {
        "?" => None,
        "-" => Some(""),
        word => Some(word),
    };
    let change = text().expect("a file of the change has a text");
    if is_relaid(change.as_bytes(), text().map(str::as_bytes)) {
        "relaid"
    } else {
        "edited"
    }
}

fn verdict(results: &[Status]) -> String {
    let verdict = if done(results) { "done" } else { "not-done" };
    let score = score(results);
    format!("{verdict} {} {}", score.met, score.of)
}

/// Its fields are split by ` ; `: a status, and then the rule file's lines or `unread`.
fn rule_file(case: &str) -> String {
    let mut fields = case.split(" ; ");
    let beside = status(fields.next().expect("a rule file case names a status"));
    let lines: Vec<&str> = fields.collect();
    let block = (lines != ["unread"]).then(|| block_state(&lines));
    let own = rule_file_status(block);
    let state = match block {
        Some(Block::Marked) => "marked",
        Some(Block::Absent) => "absent",
        Some(Block::Broken) => "broken",
        None => "unread",
    };
    format!("{state} {} {}", name(own), exit_code(&[own, beside]))
}

/// `?` is a list that is not known, and `-` one with nothing in it.
fn list(word: &str) -> Option<Vec<&str>> {
    match word {
        "?" => None,
        "-" => Some(Vec::new()),
        _ => Some(word.split(',').collect()),
    }
}

fn part(letter: char) -> Part {
    match letter {
        't' => Part::There,
        'm' => Part::Missing,
        'u' => Part::Unread,
        _ => panic!("no part is named {letter}"),
    }
}

/// A version reads `<place>=<version>`, and a release has its parts after a second `=`.
fn version(word: &str) -> (Given, &str) {
    let mut words = word.splitn(3, '=');
    let mut next = || words.next().expect("a version names its place and itself");
    let given = Given {
        place: next().into(),
        version: next().into(),
    };
    (given, words.next().unwrap_or_default())
}

fn release<'a>(words: impl Iterator<Item = &'a str>) -> &'static str {
    let mut lists = words.map(list);
    let mut next = || lists.next().expect("a release case has four lists");
    let (tracked, mains, change, main) = (next(), next(), next(), next());
    let releases = |words: Vec<&str>| -> Vec<Release> {
        let read = words.into_iter().map(version);
        read.map(|(given, parts)| Release {
            given,
            parts: parts.chars().map(part).collect(),
        })
        .collect()
    };
    let main = main.unwrap_or_default().into_iter();
    name(release_status(
        &tracked.unwrap_or_default(),
        mains.as_deref(),
        change.map(releases).as_deref(),
        &main.map(|word| version(word).0).collect::<Vec<_>>(),
    ))
}

fn layer(word: &str) -> Layer {
    match word {
        "static" => Layer::Static,
        "unit" => Layer::Unit,
        "integration" => Layer::Integration,
        "property" => Layer::Property,
        "end-to-end" => Layer::EndToEnd,
        "model" => Layer::Model,
        "fuzz" => Layer::Fuzz,
        "smoke" => Layer::Smoke,
        "library-contract" => Layer::LibraryContract,
        "program-contract" => Layer::ProgramContract,
        _ => panic!("no layer is named {word}"),
    }
}

fn test(word: &str) -> Test {
    let (result, cases) = word.split_at(1);
    Test {
        passed: match result {
            "p" => true,
            "f" => false,
            _ => panic!("no test reads {word}"),
        },
        cases: cases
            .trim_end_matches('!')
            .parse()
            .expect("the inputs a test tried"),
        must_fail: cases.ends_with('!'),
    }
}

fn tests(word: &str) -> Option<Vec<Test>> {
    list(word).map(|tests| tests.into_iter().map(test).collect())
}

/// Whether a test that a command finds has to break a promise.
fn must_fail(word: &str) -> bool {
    match word {
        "t" => false,
        "t!" => true,
        _ => panic!("no test found reads {word}"),
    }
}

fn chosen(word: &str) -> Chosen<&str> {
    let (in_layer, test) = word.split_once(':').expect("an entry names its layer");
    Chosen {
        layer: layer(in_layer.trim_end_matches('+')),
        waits: in_layer.ends_with('+'),
        test,
    }
}

fn package(word: &str) -> Package {
    Package {
        has_program: word.contains('p'),
        has_library: word.contains('l'),
        is_published: word.contains('r'),
        is_published_on_main: word.contains('m'),
    }
}

fn runs(word: &str) -> Runs {
    match word {
        "gate" => Runs::Gate,
        _ => Runs::AfterMerge(word.into()),
    }
}

/// The result of one test layer, the exit code of a gate that holds it alone, and for a layer that
/// may wait, where its result comes from.
fn layer_case<'a>(mut words: impl Iterator<Item = &'a str>, is_late: bool) -> String {
    let mut next = || words.next().expect("a layer case names each of its facts");
    let in_layer = layer(next());
    let tracked = next();
    let (files, packages) = tracked.split_once('/').unwrap_or((tracked, "-"));
    let files: Vec<char> = files.trim_matches('-').chars().collect();
    let code: Vec<bool> = files.iter().map(|file| *file != 'n').collect();
    let scripts: Vec<bool> = files.iter().map(|file| *file == 's').collect();
    let packages: Option<Vec<Package>> =
        list(packages).map(|all| all.into_iter().map(package).collect());
    let pin = pin(next());
    let (own, mains_runs, last) = if is_late {
        (next(), next(), next())
    } else {
        ("gate", "gate", "?")
    };
    let (own, mains_runs) = (runs(own), (mains_runs != "?").then(|| runs(mains_runs)));
    let (state, of_main) = last.split_once(':').unwrap_or((last, "-"));
    let of_main = tests(of_main).unwrap_or_default();
    let newest = match state {
        "?" => Newest::Unknown,
        "none" => Newest::Missing,
        "passed" | "failed" => Newest::Finished {
            passed: state == "passed",
            tests: &of_main,
        },
        _ => panic!("no run reads {last}"),
    };
    let ran = tests(next());
    let found: Option<Vec<bool>> = is_late
        .then(|| list(next()))
        .flatten()
        .map(|found| found.into_iter().map(must_fail).collect());
    let (mains, change) = (list(next()), list(next()));
    let change: Vec<Chosen<&str>> = change.unwrap_or_default().into_iter().map(chosen).collect();
    let facts = LayerFacts {
        layer: in_layer,
        command: &words.collect::<Vec<_>>(),
        pin,
        runs: &own,
        mains_runs: mains_runs.as_ref(),
        newest,
        tests: ran.as_deref(),
        found: found.as_deref(),
        mains: mains.as_deref(),
        change: &change,
    };
    let project = Tracked {
        code: &code,
        scripts: &scripts,
        packages: packages.as_deref(),
    };
    let result = layer_status(project, &facts);
    let place = match source(facts.waits(), newest) {
        _ if !is_late => "",
        Source::Gate => " gate",
        Source::Main => " main",
        Source::Unknown => " unknown",
    };
    format!("{} {}{place}", name(result), exit_code(&[result]))
}

fn model_verdict(word: &str) -> Option<Verdict> {
    match word {
        "?" => None,
        "holds" => Some(Verdict::Holds),
        _ => Some(Verdict::Breaks(word.into())),
    }
}

/// The test that a config of a model makes.
fn model<'a>(mut words: impl Iterator<Item = &'a str>) -> String {
    let mut next = || words.next().expect("a model case has three words");
    let (declared, gave) = (model_verdict(next()), model_verdict(next()));
    let states = next().parse().expect("the states it looked at");
    test_word(&model_test(declared.as_ref(), gave.as_ref(), states))
}

fn stage<'a>(words: impl Iterator<Item = &'a str>) -> String {
    let results: Vec<Status> = words.map(status).collect();
    match stage_tests(&results) {
        None => "?".into(),
        Some(tests) if tests.is_empty() => "-".into(),
        Some(tests) => tests.iter().map(test_word).collect::<Vec<_>>().join(","),
    }
}

fn test_word(test: &Test) -> String {
    let result = if test.passed { "p" } else { "f" };
    let must_fail = if test.must_fail { "!" } else { "" };
    format!("{result}{}{must_fail}", test.cases)
}

/// The test that `dod prop` makes of the inputs it ran a script on.
fn prop(held: &str) -> String {
    let held: Vec<bool> = held.trim_matches('-').chars().map(|c| c == 'h').collect();
    test_word(&prop_test(&held))
}

/// One changed line, as <number>:<statement>:<macro>.
fn changed(word: &str) -> Changed {
    let mut parts = word.split(':');
    let mut next = || parts.next().expect("a changed line has three parts");
    let (line, around, in_macro) = (next(), next(), next());
    let number = |word: &str| word.parse().expect("the number of a line");
    let around = around.split_once('-').filter(|_| around != "-");
    Changed {
        line: number(line),
        statement: around.map(|(first, last)| (number(first), number(last))),
        in_macro_test: in_macro == "m",
    }
}

/// What the tests did with a line.
fn reached(line: &str, hits: &Hits) -> String {
    let word = match reach(&changed(line), hits) {
        Reach::Ran => "ran",
        Reach::Untested => "untested",
        Reach::Uncounted => "uncounted",
    };
    word.to_string()
}

/// A command over several lines, as <first>-<last>:<shared>.
fn command(word: &str) -> Command {
    let (span, shared) = word.split_once(':').expect("a command has two parts");
    let (first, last) = span.split_once('-').expect("a command has two lines");
    let number = |word: &str| word.parse().expect("the number of a line");
    Command {
        span: (number(first), number(last)),
        shares_first: shared.contains('f'),
        shares_last: shared.contains('l'),
    }
}

fn hits(word: &str) -> Hits {
    let hit = |hit: &str| {
        let (line, times) = hit.split_once(':').expect("a hit is <line>:<times>");
        let line = line.parse().expect("the number of a line");
        (line, times.parse().expect("how often it ran"))
    };
    let hits = list(word).unwrap_or_default().into_iter();
    hits.map(hit).collect()
}

fn covered(word: &str) -> Covered {
    let (lines, held) = word.split_once('/').expect("a file is <lines>/<hits>");
    let lines = list(lines).unwrap_or_default().into_iter();
    Covered {
        changed: lines.map(changed).collect(),
        hits: hits(held),
    }
}

/// One file as the runs of several systems left it.
fn joined_file(word: &str) -> Covered {
    joined_lines(&word.split('+').map(covered).collect::<Vec<_>>())
}

/// What the systems' runs did with each line of a file, and the hits that they have together.
fn joined_reach(word: &str) -> String {
    let file = joined_file(word);
    let lines = file.changed.iter().map(|line| {
        let around = line.statement;
        let around = around.map_or("-".into(), |(first, last)| format!("{first}-{last}"));
        let mark = if line.in_macro_test { "m" } else { "-" };
        let line = line.line;
        let reached = reached(&format!("{line}:{around}:{mark}"), &file.hits);
        format!("{line}:{reached}")
    });
    let lines = lines.collect::<Vec<_>>().join(",");
    let lines = if lines.is_empty() { "-" } else { &lines };
    format!("{lines} {}", hits_word(&file.hits))
}

fn hits_word(hits: &Hits) -> String {
    let hits = hits.iter().map(|(line, times)| format!("{line}:{times}"));
    let hits = hits.collect::<Vec<_>>().join(",");
    if hits.is_empty() { "-".into() } else { hits }
}

/// The result of Coverage, the exit code of a gate that holds it alone, and the share.
fn coverage<'a>(mut words: impl Iterator<Item = &'a str>, file: fn(&str) -> Covered) -> String {
    let mut next = || words.next().expect("a coverage case has a pin and a word");
    let (pin, is_measured) = (pin(next()), next() == "file");
    let files: Vec<&str> = words.collect();
    let files: Option<Vec<Covered>> =
        (files != ["?"]).then(|| files.into_iter().map(file).collect());
    let result = coverage_status(pin, files.as_deref(), is_measured);
    let Share { ran, of } = share(files.as_deref().unwrap_or_default());
    format!("{} {} {ran}/{of}", name(result), exit_code(&[result]))
}

/// One rule over every system, as <runs>=<own>.
fn joined_rule(word: &str) -> Status {
    let (runs, own) = word.split_once('=').expect("a rule is <runs>=<own>");
    let check = |word: &str| (word != "left").then(|| status(word));
    let run = |word: &str| -> Vec<Option<Status>> {
        let checks = list(word).unwrap_or_default().into_iter();
        checks.map(check).collect()
    };
    let runs: Vec<Vec<Option<Status>>> = match runs {
        "none" => Vec::new(),
        runs => runs.split('/').map(run).collect(),
    };
    joined_status(&runs, &checks(own))
}

/// `?` is a commit that is not known.
fn commit(word: &str) -> Option<&str> {
    (word != "?").then_some(word)
}

/// A run is <system>:<commit>:<main>:<whole>.
fn system_run(word: &str) -> SystemRun<'_> {
    let [system, judged, main, whole] = word.split(':').collect::<Vec<_>>()[..] else {
        panic!("no run reads {word}")
    };
    SystemRun {
        system,
        commit: commit(judged),
        main: commit(main),
        is_whole: whole == "w",
    }
}

/// The cases about several systems but for `joined`, which R1 and R6 answer each in their own way.
fn systems(case: &str) -> String {
    let words: Vec<&str> = case.split_whitespace().collect();
    let count = |word: &str| {
        word.parse::<usize>()
            .expect("a system case has two numbers")
    };
    match &words[..] {
        ["systems", judged, main, named, runs @ ..] => {
            let runs: Vec<SystemRun> = runs.iter().map(|run| system_run(run)).collect();
            let named = list(named).unwrap_or_default();
            name(systems_status(&named, commit(judged), commit(main), &runs)).into()
        }
        ["system", left, named, results @ ..] => {
            let results: Vec<Status> = results.iter().map(|word| status(word)).collect();
            system_code(&results, count(left), count(named)).to_string()
        }
        ["named", mains, change] => {
            let side = |word| list(word).unwrap_or_default();
            match &*named_systems(&side(mains), &side(change)).join(",") {
                "" => "-".into(),
                named => named.into(),
            }
        }
        _ => panic!("no case about systems reads {case}"),
    }
}

/// `<layer>=<name>=<test>`, where a name has `+` for each space.
fn ran_test(word: &str) -> RanTest {
    let [in_layer, name, ran] = word.split('=').collect::<Vec<_>>()[..] else {
        panic!("no test reads {word}")
    };
    RanTest {
        layer: layer(in_layer),
        name: name.replace('+', " "),
        test: test(ran),
    }
}

/// `?` is an issue that could not be read, and `!` a line of one that names no test.
fn lines(word: &str) -> Option<Lines> {
    let name = |line: &str| (line != "!").then(|| line.replace('+', " "));
    list(word).map(|lines| lines.into_iter().map(name).collect())
}

/// The result of What was asked for, and the exit code of a gate that holds it alone.
fn asked<'a>(mut words: impl Iterator<Item = &'a str>) -> String {
    let mut next = || words.next().expect("a case names the layers and the tests");
    let (at, is_whole, ran) = (site(next()), next() == "all", next());
    let ran = list(ran).unwrap_or_default().into_iter();
    let issues: Vec<&str> = words.collect();
    let issues: Option<Vec<Option<Lines>>> =
        (issues != ["unknown"]).then(|| issues.into_iter().map(lines).collect());
    let ran: Vec<RanTest> = ran.map(ran_test).collect();
    let result = asked_status(at, issues.as_deref(), &ran, is_whole);
    format!("{} {}", name(result), exit_code(&[result]))
}

fn exception(word: &str) -> Exception {
    let bare = word.strip_suffix('!');
    let parts: Vec<&str> = bare.unwrap_or(word).split(':').collect();
    let [check, file, line, issue, ends] = parts[..] else {
        panic!("no exception reads {word}")
    };
    Exception {
        finding: Finding {
            check: check.into(),
            file: file.into(),
            line: line.into(),
        },
        terms: Terms {
            issue: (issue != "-").then(|| issue.into()),
            ends: (ends != "-").then(|| ends.parse().expect("an end date is the number of a day")),
        },
        is_bare: bare.is_some(),
    }
}

/// How the change's exceptions stand, by the last three words of a case.
fn states<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<Vec<ExceptionState>> {
    let mut next = || words.next().expect("a case has a day and both sides");
    let day = next().parse().expect("a day has a number");
    let mut side = || {
        let exceptions = list(next())?;
        Some(exceptions.into_iter().map(exception).collect::<Vec<_>>())
    };
    let change = side().expect("the change is known");
    Some(exception_states(&change, &side()?, day))
}

/// `?` is a list that nobody knows, and otherwise a letter stands for each file.
fn is_code(word: &str) -> Option<Vec<bool>> {
    let letters = word.chars().filter(|letter| *letter != '-');
    (word != "?").then(|| letters.map(|letter| letter != 'n').collect())
}

/// The cases that `proofs/Rules/ExceptionCase.lean` describes.
fn exceptions(case: &str) -> String {
    let words: Vec<&str> = case.split_whitespace().collect();
    match words[..] {
        ["date", word] => date(word).map_or("none".into(), |day| day.to_string()),
        ["commit", seconds] => {
            commit_day(seconds.parse().expect("a commit has its seconds")).to_string()
        }
        ["mark", at, code, ..] => {
            let found = terms(site(at), language(code), &words[3..]);
            let ends = found.ends.map_or("-".into(), |day| day.to_string());
            format!("{}:{ends}", found.issue.as_deref().unwrap_or("-"))
        }
        ["exceptions", ..] => {
            let states = states(words[1..].iter().copied());
            let names: Vec<&str> = states.iter().flatten().map(state_name).collect();
            let names = if names.is_empty() {
                "-".into()
            } else {
                names.join(",")
            };
            format!("{names} {}", name(exceptions_status(states.as_deref())))
        }
        ["honest", code, markers, ..] => {
            let code = is_code(code).expect("the tracked files are known");
            let states = states(words[3..].iter().copied());
            let markers = (markers != "?").then(|| markers.parse().expect("a count of markers"));
            name(honest_tests_status(&code, markers, states.as_deref())).into()
        }
        ["fixes", touched] => name(fixes_status(is_code(touched).as_deref())).into(),
        _ => panic!("no case reads {case}"),
    }
}

fn state_name(state: &ExceptionState) -> &'static str {
    match state {
        ExceptionState::Holds => "holds",
        ExceptionState::Older => "older",
        ExceptionState::Ended => "ended",
        ExceptionState::Bare => "bare",
        ExceptionState::Unnamed => "unnamed",
        ExceptionState::TooFar => "too-far",
    }
}

fn answer(rule: &str, case: &str) -> String {
    let mut words = case.split_whitespace();
    let first = words.next().expect("a case has at least one word");
    let rules = |words: std::str::SplitWhitespace| -> Vec<Status> {
        words.map(|word| rule_status(&checks(word))).collect()
    };
    match (rule, first) {
        ("R1" | "R2" | "R9" | "R13", "layer") => layer_case(words, false),
        ("R1" | "R2" | "R9" | "R13", "late") => layer_case(words, true),
        ("R1", "pins") => pin_name(all_pins(&words.map(pin).collect::<Vec<_>>())).into(),
        ("R13", "model") => model(words),
        ("R1" | "R13", "stage") => stage(words),
        ("R13", "prop") => prop(words.next().expect("a prop case names its inputs")),
        ("R1", "joined") => {
            let results: Vec<Status> = words.map(joined_rule).collect();
            let names = results.iter().map(|result| name(*result).into());
            let words: Vec<String> = [exit_code(&results).to_string()]
                .into_iter()
                .chain(names)
                .collect();
            words.join(" ")
        }
        ("R1", "systems" | "system") | ("R2", "systems" | "named") => systems(case),
        ("R6", "joined") => verdict(&words.map(joined_rule).collect::<Vec<_>>()),
        ("R1", "gate") => exit_code(&words.map(status).collect::<Vec<_>>()).to_string(),
        ("R1", "rules") => exit_code(&rules(words)).to_string(),
        ("R1" | "R9", "tool") => tool(words).to_string(),
        ("R1", "pin") => {
            let found = words.next().expect("a pin case names the version found");
            let pins = sources(words.next().expect("a pin case names its pin files"));
            let found = (found != "-").then_some(found);
            pin_name(pin_state(&pins, found)).to_string()
        }
        ("R1", "release" | "merge") => {
            let mut word = || {
                words
                    .next()
                    .expect("a case about the host has all its words")
            };
            match first {
                "release" => standing(word(), word()),
                _ => merge(word(), word(), word()),
            }
            .to_string()
        }
        ("R2", "tool") => both(words).to_string(),
        ("R2", "format") => format(words).to_string(),
        ("R2", "relaid") => relaid(words).to_string(),
        ("R5", "new") => new(words),
        ("R1" | "R2" | "R5" | "R9", "lint") => lint(words).to_string(),
        ("R1" | "R2" | "R5" | "R9", "secrets") => secrets(words).to_string(),
        ("R1" | "R9", "files") => files(words),
        ("R6", "verdict") => verdict(&words.map(status).collect::<Vec<_>>()),
        ("R6", "rules") => verdict(&rules(words)),
        ("R6", "lower") => {
            let mut next = || words.next().expect("an order case names two versions");
            let lower = is_lower(next(), next());
            if lower { "lower" } else { "not-lower" }.to_string()
        }
        ("R6" | "R9", "release") => release(words).to_string(),
        ("R3", "reach") => {
            let mut next = || words.next().expect("a reach case has a line and hits");
            reached(next(), &hits(next()))
        }
        ("R3", "counted") => {
            let mut next = || {
                words
                    .next()
                    .expect("a counted case has a line and two hits")
            };
            let (is_test, line) = (next() == "test", next());
            reached(line, &counted(is_test, &hits(next()), &hits(next())))
        }
        ("R3", "once") => {
            let mut next = || {
                words
                    .next()
                    .expect("a once case has a command, lines and hits")
            };
            let command = command(next());
            let lines = list(next()).unwrap_or_default().into_iter();
            let lines: Vec<Changed> = lines.map(changed).collect();
            let once = count_once(&command, &lines, &hits(next()));
            hits_word(&once)
        }
        ("R3" | "R4" | "R9", "coverage") => coverage(words, covered),
        ("R3", "joined") => joined_reach(words.next().expect("a joined case has a file")),
        ("R4", "join") => coverage(words, joined_file),
        ("R4", "enough") => {
            let mut next = || words.next().and_then(|word| word.parse().ok());
            let (ran, of) = (next(), next());
            let share = Share {
                ran: ran.expect("the lines that ran"),
                of: of.expect("the lines that count"),
            };
            let enough = is_enough(share);
            if enough { "enough" } else { "too-few" }.to_string()
        }
        ("R9" | "R14", "asked") => asked(words),
        ("R14", "named") => {
            let mut next = || words.next().map(|word| word.replace('+', " "));
            let (test, name) = (next(), next());
            let test = test.expect("a naming case has a test");
            let is_name = is_named(&test, &name.expect("a naming case has a name"));
            if is_name { "yes" } else { "no" }.to_string()
        }
        ("R8", _) => rule_file(case),
        ("R7" | "R15", _) | ("R2" | "R9", "exceptions" | "honest" | "fixes") => exceptions(case),
        ("R9", "rule") => {
            let checks = checks(words.next().expect("a rule case names its checks"));
            name(rule_status(&checks)).to_string()
        }
        _ => panic!("no case of rule {rule} starts with {first}"),
    }
}

fn main() {
    let rule = std::env::args().nth(1).expect("name the rule");
    for case in std::io::stdin().lock().lines() {
        println!("{}", answer(&rule, &case.expect("a readable case")));
    }
}
