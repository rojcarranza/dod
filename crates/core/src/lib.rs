//! Judges gathered facts. Nothing here reads a file, the clock, the environment or the network,
//! and `proofs/Rules/Judge.lean` holds a copy of every function: change both together.

mod acceptance;
mod after_merge;
mod coverage;
mod exceptions;
mod join;
mod kinds;
mod model;

pub use acceptance::*;
pub use after_merge::*;
pub use coverage::*;
pub use exceptions::*;
pub use join::*;
pub use kinds::*;
pub use model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    DoesNotApply,
    NotRun,
    /// Only a line someone wrote says so.
    Stated,
}

/// What running a tool on the files gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolRun {
    Clean,
    Findings,
    /// The tool was missing, or did not finish its work.
    Unavailable,
}

/// How the version of a tool stands against the project's pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    Matches,
    Differs,
    /// No pin file names an exact version, so there is nothing to match.
    Absent,
}

/// `sources` holds, for each pin file that names exact versions of the tool, those versions.
/// Every file must allow the version found, so no file overrules another.
pub fn pin_state<V: AsRef<str>>(sources: &[Vec<V>], found: Option<&str>) -> Pin {
    if sources.is_empty() {
        return Pin::Absent;
    }
    let allows = |source: &Vec<V>| found.is_some_and(|f| source.iter().any(|v| v.as_ref() == f));
    if sources.iter().all(allows) {
        Pin::Matches
    } else {
        Pin::Differs
    }
}

/// The state of a tool that comes with more than one pin, such as a file by its version and its
/// checksum. Each has to be there and to match.
pub fn all_pins(pins: &[Pin]) -> Pin {
    if pins.is_empty() || pins.contains(&Pin::Absent) {
        Pin::Absent
    } else if pins.contains(&Pin::Differs) {
        Pin::Differs
    } else {
        Pin::Matches
    }
}

/// A language whose code dod judges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Language {
    Rust,
    Shell,
    Python,
}

/// What says which language a tracked file is code of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    /// The program that a `#!` first line names, such as `bash`, with no version number.
    pub program: Option<String>,
}

impl Language {
    /// The program counts beside the ending, so that no other ending hides a script.
    pub fn holds(self, file: &File) -> bool {
        match self {
            Self::Rust => is_rust(&file.path),
            Self::Shell => {
                let ending = |end: &&str| file.path.ends_with(end);
                let program = file.program.as_deref();
                [".sh", ".bash", ".bats", ".ksh"].iter().any(ending)
                    || ["sh", "ash", "bash", "bats", "dash", "ksh"]
                        .iter()
                        .any(|shell| program == Some(shell))
            }
            Self::Python => {
                // Python itself takes a script under any ending, and so do its tools.
                let path = file.path.to_ascii_lowercase();
                [".py", ".pyi"].iter().any(|end| path.ends_with(end))
                    || file.program.as_deref() == Some("python")
            }
        }
    }
}

pub fn is_rust(path: &str) -> bool {
    path.ends_with(".rs")
}

/// Judges one tool on the code in one language. `tracked` holds every tracked file, so that no
/// caller decides by itself that the check is set aside. `run` is `None` when the tool was not
/// started.
pub fn tool_status(language: Language, tracked: &[File], pin: Pin, run: Option<ToolRun>) -> Status {
    if !tracked.iter().any(|file| language.holds(file)) {
        return Status::DoesNotApply;
    }
    ran_status(pin, run)
}

/// What a tool's run says for a rule that applies.
fn ran_status(pin: Pin, run: Option<ToolRun>) -> Status {
    if pin != Pin::Matches {
        return Status::NotRun;
    }
    match run {
        Some(ToolRun::Clean) => Status::Pass,
        Some(ToolRun::Findings) => Status::Fail,
        Some(ToolRun::Unavailable) | None => Status::NotRun,
    }
}

/// One tool's run on the change under the change's own settings and under main's. The findings of
/// both count, and a run that did not finish never counts as clean.
pub fn stricter(own: Option<ToolRun>, mains: Option<ToolRun>) -> Option<ToolRun> {
    match (own, mains) {
        (Some(ToolRun::Findings), _) | (_, Some(ToolRun::Findings)) => Some(ToolRun::Findings),
        (Some(ToolRun::Clean), run) => run,
        (run, _) => run,
    }
}

/// What makes two findings the same one: the check's name, the file under the name it has in the
/// change, and the text of the flagged line. A line number is left out, since a line may move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub check: String,
    pub file: String,
    pub line: String,
}

impl AsRef<Finding> for Finding {
    fn as_ref(&self) -> &Finding {
        self
    }
}

/// The change's findings that main lacks. Each finding of main pairs with one of the change at
/// most, so a second copy of an old fault is new.
pub fn new_findings<'a, F: AsRef<Finding>>(change: &'a [F], main: &[F]) -> Vec<&'a F> {
    let mut unpaired: Vec<&Finding> = main.iter().map(AsRef::as_ref).collect();
    change
        .iter()
        .filter(
            |finding| match unpaired.iter().position(|old| *old == (*finding).as_ref()) {
                Some(old) => {
                    unpaired.remove(old);
                    false
                }
                None => true,
            },
        )
        .collect()
}

/// Lint judges the change against main. A side is `None` when its findings are not known.
pub fn lint_run<F: AsRef<Finding>>(change: Option<&[F]>, main: Option<&[F]>) -> Option<ToolRun> {
    let (change, main) = (change?, main?);
    Some(if new_findings(change, main).is_empty() {
        ToolRun::Clean
    } else {
        ToolRun::Findings
    })
}

/// Whether a file of the change holds only main's code laid out anew. `made` is what the pinned
/// formatter makes of main's copy under the change's settings, and `None` where there is no copy.
pub fn is_relaid(change: &[u8], made: Option<&[u8]>) -> bool {
    made == Some(change)
}

/// A formatter's run under main's settings. It may follow one file into another, and so read one
/// that the change only laid out anew. `named` holds whether each file that it would change is such
/// a file, and `is_complete` whether it read every file and each that it would change is in there.
pub fn mains_format(run: ToolRun, is_complete: bool, named: &[bool]) -> ToolRun {
    let is_only_relaid = is_complete && !named.is_empty() && named.iter().all(|relaid| *relaid);
    match run {
        ToolRun::Findings if is_only_relaid => ToolRun::Clean,
        run => run,
    }
}

/// `own` and `mains` are the change's findings under its own settings and under main's.
pub fn lint_status<F: AsRef<Finding>>(
    language: Language,
    tracked: &[File],
    pin: Pin,
    own: Option<&[F]>,
    mains: Option<&[F]>,
    main: Option<&[F]>,
) -> Status {
    let run = stricter(lint_run(own, main), lint_run(mains, main));
    tool_status(language, tracked, pin, run)
}

/// The result of a rule that several checks judge, such as one for each language and tool. The
/// worst one counts, so a check that is set aside sets the rule aside only when no other judged it.
/// A stated line changes nothing that a program's check gave, and is never enough alone.
pub fn rule_status(checks: &[Status]) -> Status {
    let worst_first = [
        Status::Fail,
        Status::NotRun,
        Status::Pass,
        Status::DoesNotApply,
        Status::Stated,
    ];
    let worst = worst_first.into_iter().find(|s| checks.contains(s));
    // Nothing shows that a rule with no check is met, or that it does not apply.
    worst.unwrap_or(Status::NotRun)
}

/// The two lines the standard's block stands between in a rule file.
pub const BLOCK_START: &str = "<!-- dod:standard start -->";
pub const BLOCK_END: &str = "<!-- dod:standard end -->";

/// A line of the rule file that has to do with the block's markers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Start,
    End,
    /// It names the markers and is neither of them, such as a marker with a slip in it.
    Broken,
}

/// Nothing is trimmed: a line that is almost a marker reads as a broken one, so that a slip in
/// both markers never reads as a rule file with no block.
pub fn mark(line: &str) -> Option<Mark> {
    if line == BLOCK_START {
        Some(Mark::Start)
    } else if line == BLOCK_END {
        Some(Mark::End)
    } else if line.to_ascii_lowercase().contains("dod:standard") {
        Some(Mark::Broken)
    } else {
        None
    }
}

/// How the standard's block stands in the rule file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// One start marker and then one end marker, whatever the text between them says.
    Marked,
    Absent,
    /// The standard's text cannot be told from the project's.
    Broken,
}

pub fn block_state<L: AsRef<str>>(lines: &[L]) -> Block {
    let marks: Vec<Mark> = lines.iter().filter_map(|l| mark(l.as_ref())).collect();
    match marks[..] {
        [] => Block::Absent,
        [Mark::Start, Mark::End] => Block::Marked,
        _ => Block::Broken,
    }
}

/// `None` is a rule file that could not be read, which may hold a broken marker.
pub fn rule_file_status(block: Option<Block>) -> Status {
    match block {
        Some(Block::Marked | Block::Absent) => Status::Pass,
        Some(Block::Broken) | None => Status::NotRun,
    }
}

/// What the scanner found in one version of the change's files, and what it finds in the same files
/// on main, under the names they have in that version.
pub struct Version<F> {
    pub found: Vec<F>,
    pub main: Vec<F>,
}

/// Each version is judged beside main by itself: a secret that main has too stands in every version
/// of its file, and one that a later commit takes out stays in the commit before.
pub fn secret_run<F: AsRef<Finding>>(versions: Option<&[Version<F>]>) -> Option<ToolRun> {
    let is_old = |version: &Version<F>| new_findings(&version.found, &version.main).is_empty();
    Some(if versions?.iter().all(is_old) {
        ToolRun::Clean
    } else {
        ToolRun::Findings
    })
}

/// Secrets always applies. `own` and `mains` are what the scanner found under the change's own
/// settings and under main's, and `None` where it did not finish.
pub fn secret_status<F: AsRef<Finding>>(
    pin: Pin,
    own: Option<&[Version<F>]>,
    mains: Option<&[Version<F>]>,
) -> Status {
    ran_status(pin, stricter(secret_run(own), secret_run(mains)))
}

/// A code file from this many lines is listed.
pub const LISTED_LINES: usize = 500;
/// A change takes no code file over this many lines.
pub const MOST_LINES: usize = 1000;

/// What the Files rule reads of one tracked file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    /// `None` for a file that is no code.
    pub code_lines: Option<usize>,
    /// Whether a compiler, linker or packager wrote it.
    pub is_built: bool,
}

impl Held {
    fn is_long(self) -> bool {
        self.code_lines.is_some_and(|lines| lines > MOST_LINES)
    }
}

/// How a file of the change stands beside the same file on main.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileState {
    Fine,
    Listed,
    /// Over the limit or built, as it is on main too.
    Older,
    Refused,
}

/// `main` is the file under the name it has there, or `None` when main lacks it.
pub fn file_state(change: Held, main: Option<Held>) -> FileState {
    let was_long = main.is_some_and(Held::is_long);
    let was_built = main.is_some_and(|file| file.is_built);
    if change.is_long() && !was_long || change.is_built && !was_built {
        FileState::Refused
    } else if change.is_long() || change.is_built {
        FileState::Older
    } else if change.code_lines.is_some_and(|lines| lines >= LISTED_LINES) {
        FileState::Listed
    } else {
        FileState::Fine
    }
}

/// Files always applies. `None` is a change whose main is not known, so that nothing says what the
/// change itself brings.
pub fn files_status(files: Option<&[(Held, Option<Held>)]>) -> Status {
    let is_refused =
        |&(change, main): &(Held, Option<Held>)| file_state(change, main) == FileState::Refused;
    match files {
        None => Status::NotRun,
        Some(files) if files.iter().any(is_refused) => Status::Fail,
        Some(_) => Status::Pass,
    }
}

/// Whether a file may give the project's version.
pub fn is_version_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    ["Cargo.toml", "VERSION", "pyproject.toml"].contains(&name)
}

/// Whether a version is a development release of Python, such as `1.2.0.dev1`. A project has one
/// between two releases, so it is none. No version of Cargo is written so.
pub fn is_development(version: &str) -> bool {
    let version = version.split('+').next().unwrap_or(version);
    let last = version.split('.').next_back().unwrap_or(version);
    let number = last.strip_prefix("dev");
    let is_number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    !version.contains('-') && number.is_some_and(is_number)
}

/// `None` is a word that is no number, or one too long to hold.
fn number(word: &str) -> Option<u64> {
    let digits = word.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| word.parse().ok()).flatten()
}

/// The numbers of a version, and whether it is a pre-release such as `1.2.0-rc.1`. `None` is text
/// that has no place in the order.
fn parse(version: &str) -> Option<(Vec<u64>, bool)> {
    let version = version.split('+').next().unwrap_or(version);
    let mut parts = version.split('-');
    let numbers = parts.next()?.split('.').map(number);
    Some((numbers.collect::<Option<_>>()?, parts.next().is_some()))
}

/// Whether a version is plainly lower than another. Two pre-releases of one version have no order
/// here, and neither has text that is no version: the caller takes both for a raise, so a slip in
/// a version never hides a release.
pub fn is_lower(version: &str, than: &str) -> bool {
    let (Some((mut low, early)), Some((mut high, high_early))) = (parse(version), parse(than))
    else {
        return false;
    };
    let width = low.len().max(high.len());
    low.resize(width, 0);
    high.resize(width, 0);
    low < high || low == high && early && !high_early
}

/// A version, and the place that gives it under the name that place has in the change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    pub place: String,
    pub version: String,
}

/// One thing a release needs, such as its notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    There,
    Missing,
    /// It could not be read, so nothing says which of the two it is.
    Unread,
}

/// A version of the change, and what it has of a release of that version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub given: Given,
    pub parts: Vec<Part>,
}

/// The versions that the change raises. Each is held against main's version of the same place, or
/// where main has no such place, against all of main's. A main with no version raises nothing, and
/// neither does a development release.
pub fn raised<'a>(change: &'a [Release], main: &[Given]) -> Vec<&'a Release> {
    let is_raised = |release: &&Release| {
        let given = &release.given;
        let mut beside: Vec<&Given> = main.iter().filter(|m| m.place == given.place).collect();
        if beside.is_empty() {
            beside = main.iter().collect();
        }
        let above =
            |old: &&Given| old.version != given.version && !is_lower(&given.version, &old.version);
        !is_development(&given.version) && !beside.is_empty() && beside.iter().all(above)
    };
    change.iter().filter(is_raised).collect()
}

/// Whether a release has every part. One with no part looked at shows nothing.
pub fn parts_status(parts: &[Part]) -> Status {
    if parts.contains(&Part::Missing) {
        Status::Fail
    } else if parts.contains(&Part::Unread) || parts.is_empty() {
        Status::NotRun
    } else {
        Status::Pass
    }
}

/// `mains` holds main's tracked files, or `None` when main is not known. `change` is `None` when a
/// file that gives the change's version could not be read.
pub fn release_status<P: AsRef<str>>(
    tracked: &[P],
    mains: Option<&[P]>,
    change: Option<&[Release]>,
    main: &[Given],
) -> Status {
    let Some(mains) = mains else {
        return Status::NotRun;
    };
    let mut names = tracked.iter().chain(mains);
    if !names.any(|path| is_version_file(path.as_ref())) {
        return Status::DoesNotApply;
    }
    let Some(change) = change else {
        return Status::NotRun;
    };
    let raised = raised(change, main);
    let releases: Vec<Status> = raised.iter().map(|r| parts_status(&r.parts)).collect();
    if releases.is_empty() {
        return Status::Pass;
    }
    rule_status(&releases)
}

/// How the dod that runs stands against its releases on GitHub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    /// None is newer, which holds too while there is no release yet.
    Newest,
    Older,
    /// The releases could not be read, so a newer one may be out.
    Unknown,
}

/// The three numbers of a version such as `1.2.3`, or of its tag, `v1.2.3`.
pub fn tag_version(tag: &str) -> Option<[u64; 3]> {
    let parts: Vec<&str> = tag.strip_prefix('v').unwrap_or(tag).split('.').collect();
    match parts[..] {
        [major, minor, patch] => Some([number(major)?, number(minor)?, number(patch)?]),
        _ => None,
    }
}

/// `released` holds the tag of each release, or is `None` when they could not be read. A tag that
/// names no version may stand for a newer release, so it leaves the answer unknown.
pub fn age<T: AsRef<str>>(own: &str, released: Option<&[T]>) -> Age {
    let (Some(own), Some(released)) = (tag_version(own), released) else {
        return Age::Unknown;
    };
    let versions: Vec<_> = released
        .iter()
        .map(|tag| tag_version(tag.as_ref()))
        .collect();
    if versions.iter().flatten().any(|version| *version > own) {
        Age::Older
    } else if versions.contains(&None) {
        Age::Unknown
    } else {
        Age::Newest
    }
}

/// Where the project's remote is, which says how much dod can learn there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    GitHub,
    /// Any other host, such as Bitbucket. Plain Git names main there, and dod reads no issue and no
    /// merge rule.
    Elsewhere,
}

/// `holds` says whether the branch holds main's newest commit on the host, or is `None` when
/// that could not be learned.
pub fn proven_merge_status(site: Site, age: Age, holds: Option<bool>) -> Status {
    match (site, age, holds) {
        // An older dod answers to an old standard, so it judges nothing.
        (_, Age::Older, _) => Status::NotRun,
        (_, _, Some(false)) => Status::Fail,
        // Nothing that dod can read elsewhere stops a merge, so a branch proves nothing there.
        (Site::GitHub, Age::Newest, Some(true)) => Status::Pass,
        _ => Status::NotRun,
    }
}

/// The kinds of test that the rule file names a command for, one each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Static,
    Unit,
    Integration,
    Property,
    EndToEnd,
    Model,
    Fuzz,
    Smoke,
    /// What a published library offers, compared with main's.
    LibraryContract,
    /// What a program or a script promises, in tests of the project's own.
    ProgramContract,
}

/// The programs that say themselves how many tests ran. An exit code alone never does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    /// dod's own first stage.
    Static,
    Nextest,
    Bats,
    Pytest,
    Tlc,
    Prop,
    SemverChecks,
}

/// The runner that a command starts, or `None` when no report would say what it ran.
pub fn runner<W: AsRef<str>>(layer: Layer, command: &[W]) -> Option<Runner> {
    let words: Vec<&str> = command.iter().map(AsRef::as_ref).collect();
    match (layer, &words[..]) {
        (Layer::Static, ["dod", "check", "--static"]) => Some(Runner::Static),
        // Any other program there would let a project pass with no model.
        (Layer::Model, ["tlc", ..]) => Some(Runner::Tlc),
        (Layer::LibraryContract, ["cargo", "semver-checks"]) => Some(Runner::SemverChecks),
        (Layer::Fuzz, ["dod", "prop", "--bytes", ..]) => Some(Runner::Prop),
        (Layer::Fuzz, ["cargo", "nextest", "run", ..]) => Some(Runner::Nextest),
        (Layer::Fuzz, ["pytest", ..]) => Some(Runner::Pytest),
        (Layer::Static | Layer::Model | Layer::LibraryContract | Layer::Fuzz, _) => None,
        (_, ["dod", "prop", "--bytes", ..]) => None,
        (_, ["cargo", "nextest", "run", ..]) => Some(Runner::Nextest),
        (_, ["bats", ..]) => Some(Runner::Bats),
        (_, ["pytest", ..]) => Some(Runner::Pytest),
        (_, ["dod", "prop", ..]) => Some(Runner::Prop),
        _ => None,
    }
}

/// One test, as its runner reported it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Test {
    pub passed: bool,
    /// The generated inputs it held for, or the states that a model checker looked at.
    pub cases: usize,
    /// Whether it is a config of a model that has to break a promise.
    pub must_fail: bool,
}

impl Test {
    pub const fn new(passed: bool, cases: usize) -> Self {
        Self {
            passed,
            cases,
            must_fail: false,
        }
    }
}

/// One test of `dod prop`, by whether it held for each generated input that it ran on.
pub fn prop_test(held: &[bool]) -> Test {
    Test::new(
        !held.is_empty() && held.iter().all(|held| *held),
        held.iter().filter(|held| **held).count(),
    )
}

/// Whether the layer's tests count by the generated inputs that they ran on.
pub fn is_generated(layer: Layer) -> bool {
    matches!(layer, Layer::Property | Layer::Fuzz)
}

/// The fewest generated inputs that a property test counts by, which is proptest's own default.
pub const PROPERTY_INPUTS: usize = 256;

/// The fewest generated inputs that a test of the layer counts by. A fuzz test that goes through
/// every value of a small type has no more to try, so one is enough there.
pub fn fewest_inputs(layer: Layer) -> usize {
    match layer {
        Layer::Property => PROPERTY_INPUTS,
        Layer::Fuzz => 1,
        _ => 0,
    }
}

fn is_sound(layer: Layer, test: Test) -> bool {
    test.passed && test.cases >= fewest_inputs(layer)
}

/// What a layer's tests say together. A layer with none that passed is at fault, and so is a model
/// with no config that breaks a promise: nothing shows that such a model can fail.
pub fn tests_run(layer: Layer, tests: Option<&[Test]>) -> Option<ToolRun> {
    let tests = tests?;
    let are_sound = tests.iter().all(|test| is_sound(layer, *test));
    let can_fail = can_fail(layer, tests.iter().map(|test| test.must_fail));
    Some(if !tests.is_empty() && are_sound && can_fail {
        ToolRun::Clean
    } else {
        ToolRun::Findings
    })
}

/// A model shows that it can fail only by a config that has to break a promise.
fn can_fail(layer: Layer, mut must_fail: impl Iterator<Item = bool>) -> bool {
    layer != Layer::Model || must_fail.any(|must| must)
}

/// The static layer's tests are the checks of the first stage. `None` when one did not run and
/// none failed.
pub fn stage_tests(results: &[Status]) -> Option<Vec<Test>> {
    let test = |status: &Status| match status {
        Status::Pass => Some(Test::new(true, 0)),
        Status::Fail => Some(Test::new(false, 0)),
        Status::DoesNotApply | Status::NotRun | Status::Stated => None,
    };
    (done(results) || results.contains(&Status::Fail))
        .then(|| results.iter().filter_map(test).collect())
}

/// A test that one of the change's commands runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen<T> {
    pub layer: Layer,
    /// Whether that layer waits for the merge.
    pub waits: bool,
    pub test: T,
}

/// The tests that main's command for a layer finds on the change and that the change leaves out.
/// Another layer may run them, but a property or fuzz test stays where its inputs are counted, and
/// a test that the gate runs on main never comes to wait for the merge.
pub fn left_out<'a, T: PartialEq>(
    layer: Layer,
    waits: bool,
    mains: &'a [T],
    change: &[Chosen<T>],
) -> Vec<&'a T> {
    let runs = |test: &T| {
        change.iter().any(|chosen| {
            chosen.test == *test
                && (!is_generated(layer) || chosen.layer == layer)
                && (waits || !chosen.waits)
        })
    };
    mains.iter().filter(|test| !runs(test)).collect()
}

/// What was gathered about one layer.
pub struct LayerFacts<'a, W, T> {
    pub layer: Layer,
    /// The words of its command. There are none where the table names no command dod can run.
    pub command: &'a [W],
    pub pin: Pin,
    /// The change's Runs column.
    pub runs: &'a Runs,
    /// Main's, or `None` where main's table names none.
    pub mains_runs: Option<&'a Runs>,
    pub newest: Newest<'a>,
    /// What the gate's own run gave. `None` when the runner did not start, or left no report that
    /// agrees with how it ended.
    pub tests: Option<&'a [Test]>,
    /// The tests that `command` finds on the change, each by whether it has to break a promise, for
    /// a layer that main's run stands for. `None` when that is not known.
    pub found: Option<&'a [bool]>,
    /// What main's command for this layer finds on the change, or `None` when that is not known.
    pub mains: Option<&'a [T]>,
    /// What the change's commands run.
    pub change: &'a [Chosen<T>],
}

impl<W, T> LayerFacts<'_, W, T> {
    pub fn waits(&self) -> bool {
        waits(self.layer, self.runs, self.mains_runs)
    }
}

/// Judges one layer of Tests run. `project` says what is tracked, so that no caller decides by
/// itself that a layer is set aside.
pub fn layer_status<W: AsRef<str>, T: PartialEq>(
    project: Tracked,
    facts: &LayerFacts<W, T>,
) -> Status {
    match applies(facts.layer, project) {
        Some(true) => {}
        Some(false) => return Status::DoesNotApply,
        None => return Status::NotRun,
    }
    if runner(facts.layer, facts.command).is_none() {
        return Status::Fail;
    }
    let own = match source(facts.waits(), facts.newest) {
        Source::Gate => tests_run(facts.layer, facts.tests),
        Source::Main => tests_found(facts.layer, facts.found),
        Source::Unknown => None,
    };
    let kept = facts.mains.map(|mains| {
        if left_out(facts.layer, facts.waits(), mains, facts.change).is_empty() {
            ToolRun::Clean
        } else {
            ToolRun::Findings
        }
    });
    ran_status(facts.pin, stricter(own, kept))
}

/// The unit layer is listed when its tests took longer than this.
pub const UNIT_MILLISECONDS: u64 = 60_000;

/// Whether every rule that applies was met by a check that ran.
pub fn done(results: &[Status]) -> bool {
    results
        .iter()
        .all(|status| matches!(status, Status::Pass | Status::DoesNotApply))
}

/// The rules met, out of the rules that apply. The caller leaves out the rules it did not check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Score {
    pub met: usize,
    pub of: usize,
}

pub fn score(results: &[Status]) -> Score {
    let count = |counts: fn(&Status) -> bool| results.iter().filter(|s| counts(s)).count();
    Score {
        met: count(|status| *status == Status::Pass),
        of: count(|status| *status != Status::DoesNotApply),
    }
}

/// The gate and the verdict read one answer, so they never differ.
pub fn exit_code(results: &[Status]) -> u8 {
    if done(results) { 0 } else { 1 }
}
