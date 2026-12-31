//! Takes out of a copy's own pytest configuration what would leave a test out, end the run early or
//! run a failed test again. The configuration of the project wins over some of what dod passes.

use std::collections::BTreeSet;

use toml::{Table, Value};

use crate::command_line::plain_words;
use crate::sides::{Tree, put};

const TOML: [(&str, &[&str]); 3] = [
    ("pytest.toml", &["pytest"]),
    (".pytest.toml", &["pytest"]),
    ("pyproject.toml", &["tool", "pytest"]),
];
/// Each with the section that pytest reads.
const INI: [(&str, &str); 4] = [
    ("pytest.ini", "[pytest]"),
    (".pytest.ini", "[pytest]"),
    ("tox.ini", "[pytest]"),
    ("setup.cfg", "[tool:pytest]"),
];

/// The options that dod takes out, each with whether its value may be the next word. pytest also
/// knows a long one by the start of its name.
const OPTIONS: &[(&str, bool)] = &[
    ("--basetemp", true),
    ("--cache-clear", false),
    ("--cache-show", false),
    ("--capture-coverage", false),
    ("--co", false),
    ("--collect-only", false),
    ("--collectonly", false),
    ("--confcutdir", true),
    ("--config-file", true),
    ("--cov", false),
    ("--cov-append", false),
    ("--cov-branch", false),
    ("--cov-config", true),
    ("--cov-context", true),
    ("--cov-fail-under", true),
    ("--cov-precision", true),
    ("--cov-report", true),
    ("--cov-reset", false),
    ("--debug", false),
    ("--deselect", true),
    ("--dist", true),
    ("--exitfirst", false),
    ("--failed-first", false),
    ("--ff", false),
    ("--fixtures", false),
    ("--fixtures-per-test", false),
    ("--funcargs", false),
    ("--help", false),
    ("--hypothesis-profile", true),
    ("--hypothesis-seed", true),
    ("--ignore", true),
    ("--ignore-glob", true),
    ("--junit-prefix", true),
    ("--junit-xml", true),
    ("--junitprefix", true),
    ("--junitxml", true),
    ("--keep-duplicates", false),
    ("--keepduplicates", false),
    ("--last-failed", false),
    ("--last-failed-no-failures", true),
    ("--lf", false),
    ("--lfnf", true),
    ("--loadgroup", false),
    ("--markers", false),
    ("--maxfail", true),
    ("--maxprocesses", true),
    ("--new-first", false),
    ("--nf", false),
    ("--no-cov", false),
    ("--no-cov-on-fail", false),
    ("--no-showlocals", false),
    ("--noconftest", false),
    ("--numprocesses", true),
    ("--override-ini", true),
    ("--pdb", false),
    ("--pdbcls", true),
    ("--pyargs", false),
    ("--rootdir", true),
    ("--setup-only", false),
    ("--setup-plan", false),
    ("--setuponly", false),
    ("--setupplan", false),
    ("--stepwise", false),
    ("--stepwise-reset", false),
    ("--stepwise-skip", false),
    ("--suppress-no-test-exit-code", false),
    ("--sw", false),
    ("--sw-reset", false),
    ("--sw-skip", false),
    ("--trace", false),
    ("--tx", true),
    ("--version", false),
    ("-V", false),
    ("-c", true),
    ("-h", false),
    ("-k", true),
    ("-m", true),
    ("-n", true),
    ("-o", true),
    ("-x", false),
];
/// Those that have a failed test run again. `0` turns the last two off.
const RETRIES: &[(&str, bool)] = &[
    ("--force-flaky", false),
    ("--reruns", true),
    ("--retries", true),
];
/// Those that say how such a run goes, and start none by themselves. pytest does not know them
/// without the plug-ins for retries, which dod keeps from loading.
const OF_RETRIES: &[(&str, bool)] = &[
    ("--cumulative-timing", true),
    ("--max-runs", true),
    ("--min-passes", true),
    ("--only-rerun", true),
    ("--rerun-except", true),
    ("--reruns-delay", true),
    ("--retry-delay", true),
];
/// The settings beside `addopts` of the one kind and of the other.
const RETRY_KEYS: [&str; 2] = ["reruns", "retries"];
const KEYS_OF_RETRIES: [&str; 3] = ["cumulative_timing", "reruns_delay", "retry_delay"];
/// Those that leave tests out by themselves.
const KEYS: [&str; 2] = ["collect_imported_tests", "norecursedirs"];
/// It may name a plug-in for retries, which dod keeps from loading. pytest would then not start.
const REQUIRED: &str = "required_plugins";
/// Those that name tests, each with what pytest takes for one where nothing is set.
const NAMES: [(&str, &[&str]); 3] = [
    ("python_classes", &["Test"]),
    ("python_files", &["test_*.py", "*_test.py"]),
    ("python_functions", &["test"]),
];

/// Returns what was taken out, for the report, and adds each setting that retries to `retries`,
/// with its file.
pub fn seal(tree: &Tree, retries: &mut Vec<(String, String)>) -> Result<Vec<String>, String> {
    let mut dropped = Vec::new();
    let real = |name: &str| -> BTreeSet<String> {
        let folders = tree.folders();
        let files = folders.iter().map(|f| tree.root.join(f).join(name));
        // A link may give one file more than one place.
        files.filter_map(|file| tree.real_name(&file)).collect()
    };
    let mut settle = |name: &str, seal: &dyn Fn(&str, &mut Taken) -> Option<String>| {
        for file in real(name) {
            // A file that pytest cannot read stays as it is, and pytest refuses it.
            let text = std::fs::read_to_string(tree.root.join(&file)).unwrap_or_default();
            let mut taken = Taken::default();
            let Some(sealed) = seal(&text, &mut taken) else {
                continue;
            };
            if sealed != text {
                put(&tree.root, &file, sealed)?;
            }
            taken.out.sort();
            taken.out.dedup();
            let out = taken.out.iter();
            dropped.extend(out.map(|key| format!("{file} sets {key}, which dod does not follow")));
            retries.extend(taken.retries.into_iter().map(|key| (file.clone(), key)));
        }
        Ok::<(), String>(())
    };
    for (name, path) in TOML {
        settle(name, &|text, taken| toml(text, path, taken))?;
    }
    for (name, section) in INI {
        settle(name, &|text, taken| Some(ini(text, section, taken)))?;
    }
    Ok(dropped)
}

#[derive(Default)]
struct Taken {
    out: Vec<String>,
    retries: Vec<String>,
}

impl Taken {
    /// Judges one setting by its words. Returns those that stay, or `None` where all of it goes.
    fn setting(&mut self, key: &str, words: Vec<String>) -> Option<Vec<String>> {
        if key == "addopts" {
            return Some(self.options(words));
        }
        if RETRY_KEYS.contains(&key) {
            if words.iter().any(|word| word != "0") {
                self.retries.push(format!("{key} = {}", words.join(" ")));
            }
            return None;
        }
        if key == REQUIRED {
            return None;
        }
        if KEYS.contains(&key) || KEYS_OF_RETRIES.contains(&key) {
            self.out.push(key.into());
            return None;
        }
        let Some((_, names)) = NAMES.iter().find(|(name, _)| *name == key) else {
            return Some(words);
        };
        let lacks = names
            .iter()
            .filter(|name| !words.iter().any(|w| w == *name));
        let lacks: Vec<String> = lacks.map(|name| (*name).into()).collect();
        if !lacks.is_empty() {
            self.out.push(format!("{key} without {}", lacks.join(" ")));
        }
        Some(words.into_iter().chain(lacks).collect())
    }

    fn options(&mut self, words: Vec<String>) -> Vec<String> {
        let mut kept = Vec::new();
        let mut words = words.into_iter().peekable();
        while let Some(word) = words.next() {
            let (name, value) = match word.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value)),
                _ => (word.as_str(), None),
            };
            // `-p no:hypothesispytest`, in one word or two. Any other plug-in may load.
            let plugin = match name {
                "-p" => words.peek().cloned(),
                _ => name.strip_prefix("-p").map(String::from),
            };
            if let Some(plugin) = plugin.filter(|_| !name.starts_with("--")) {
                let is_apart = name == "-p";
                if is_apart {
                    words.next();
                }
                if plugin.starts_with("no:") {
                    self.out.push(format!("addopts -p {plugin}"));
                } else {
                    kept.extend(["-p".into(), plugin]);
                }
                continue;
            }
            if !name.starts_with('-') {
                // A path, which would add tests to a layer that does not name them.
                self.out.push(format!("addopts {name}"));
                continue;
            }
            if let Some(takes) = found(RETRIES, name) {
                let next = value.map(String::from);
                let next = next.or_else(|| takes.then(|| words.next()).flatten());
                if next.as_deref() == Some("0") {
                    continue;
                }
                let said = [name.to_string()].into_iter().chain(next);
                let said = said.collect::<Vec<_>>().join(" ");
                self.retries.push(format!("addopts {said}"));
            } else if let Some(takes) = found(OPTIONS, name).or_else(|| found(OF_RETRIES, name)) {
                if takes && value.is_none() {
                    words.next();
                }
                self.out.push(format!("addopts {name}"));
            } else if name.starts_with("--") {
                let takes = value.is_none() && TAKES.contains(&name);
                kept.push(word.clone());
                kept.extend(takes.then(|| words.next()).flatten());
            } else {
                self.letters(&word, &mut words, &mut kept);
            }
        }
        kept
    }

    /// Options of one letter may stand in one word, such as `-vx` or `-rAk`.
    fn letters(
        &mut self,
        word: &str,
        words: &mut impl Iterator<Item = String>,
        kept: &mut Vec<String>,
    ) {
        /// Those that take the rest of the word, or the next one.
        const VALUED: [char; 2] = ['r', 'W'];
        let mut stay = String::from("-");
        let mut next = None;
        for (at, letter) in word.char_indices().skip(1) {
            let rest = &word[at + letter.len_utf8()..];
            if let Some(takes) = found(OPTIONS, &format!("-{letter}")) {
                self.out.push(format!("addopts -{letter}"));
                if takes {
                    if rest.is_empty() {
                        words.next();
                    }
                    break;
                }
            } else {
                stay.push(letter);
                if VALUED.contains(&letter) {
                    stay.push_str(rest);
                    next = rest.is_empty().then(|| words.next()).flatten();
                    break;
                }
            }
        }
        if stay.len() > 1 {
            kept.push(stay);
            kept.extend(next);
        }
    }
}

/// The options that stay and whose value may be the next word, which is then no path.
const TAKES: &[&str] = &[
    "--assert",
    "--asyncio-mode",
    "--capture",
    "--code-highlight",
    "--color",
    "--doctest-glob",
    "--doctest-report",
    "--ds",
    "--durations",
    "--durations-min",
    "--import-mode",
    "--log-auto-indent",
    "--log-cli-date-format",
    "--log-cli-format",
    "--log-cli-level",
    "--log-date-format",
    "--log-disable",
    "--log-file",
    "--log-file-date-format",
    "--log-file-format",
    "--log-file-level",
    "--log-file-mode",
    "--log-format",
    "--log-level",
    "--max-warnings",
    "--pastebin",
    "--pythonwarnings",
    "--show-capture",
    "--tb",
    "--timeout",
    "--timeout-method",
    "--verbosity",
    "--xfail-tb",
];

/// Whether an option of the list takes a value, by its name or the start of one.
fn found(options: &[(&str, bool)], name: &str) -> Option<bool> {
    let is_it = |(known, _): &&(&str, bool)| *known == name;
    let whole = options.iter().find(is_it);
    let start = || {
        let mut known = options.iter();
        // `--im` is `--import-mode`, which stays, so one that may be either stays too.
        let is_start = name.len() > 3 && name.starts_with("--");
        let is_free = !TAKES.iter().any(|one| one.starts_with(name));
        known.find(|(known, _)| is_start && is_free && known.starts_with(name))
    };
    whole.or_else(start).map(|(_, takes)| *takes)
}

fn toml(text: &str, path: &[&str], taken: &mut Taken) -> Option<String> {
    let mut root = text.parse::<Table>().ok()?;
    let mut table = &mut root;
    for name in path {
        let Some(Value::Table(inner)) = table.get_mut(*name) else {
            return Some(text.into());
        };
        table = inner;
    }
    let before = table.clone();
    if let Some(Value::Table(older)) = table.get_mut("ini_options") {
        entries(older, taken);
    }
    entries(table, taken);
    // Comments and the order stay where nothing goes.
    let is_same = *table == before;
    Some(if is_same {
        text.into()
    } else {
        root.to_string()
    })
}

fn entries(table: &mut Table, taken: &mut Taken) {
    let keys: Vec<String> = table.keys().cloned().collect();
    for key in keys {
        let value = &table[&key];
        let words = match value {
            Value::String(text) => plain_words(text),
            Value::Array(all) => {
                let words = all.iter().filter_map(Value::as_str);
                words.map(String::from).collect()
            }
            Value::Table(_) => continue,
            other => vec![other.to_string()],
        };
        match taken.setting(&key, words.clone()) {
            None => {
                table.remove(&key);
            }
            Some(kept) if kept != words => {
                let kept = kept.into_iter().map(Value::String).collect();
                table.insert(key, Value::Array(kept));
            }
            Some(_) => {}
        }
    }
}

/// The lines of an ini file as pytest's reader splits them, which is as Python's `splitlines`
/// does.
fn lines(text: &str) -> Vec<&str> {
    const ENDS: [char; 10] = [
        '\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
        '\u{2029}',
    ];
    let mut lines = Vec::new();
    let mut rest = text;
    while let Some((at, end)) = rest.char_indices().find(|(_, c)| ENDS.contains(c)) {
        lines.push(&rest[..at]);
        let is_pair = rest[at..].starts_with("\r\n");
        rest = &rest[at + if is_pair { 2 } else { end.len_utf8() }..];
    }
    lines.extend((!rest.is_empty()).then_some(rest));
    lines
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{1f}'
}

fn is_comment(line: &str) -> bool {
    line.trim_start_matches(is_space).starts_with(['#', ';'])
}

/// The name of the section that a line starts. A line that only opens a bracket is part of the
/// value above it.
fn section_of(line: &str) -> Option<&str> {
    let line = line.strip_prefix('[')?;
    let line = line.split(['#', ';']).next().unwrap_or_default();
    line.trim_end_matches(is_space).strip_suffix(']')
}

/// Whether a line adds nothing to the settings above it but more of the last one's value.
fn goes_on(line: &str) -> bool {
    let is_blank = line.trim_matches(is_space).is_empty();
    let is_bracket = line.starts_with('[') && section_of(line).is_none();
    is_blank || is_comment(line) || line.starts_with(is_space) || is_bracket
}

/// A setting stands on its line and on each one below that goes on with it, as pytest reads it.
fn ini(text: &str, section: &str, taken: &mut Taken) -> String {
    // pytest passes over a byte order mark, as some Windows editors write one.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = lines(text).into_iter().peekable();
    let mut sealed = String::new();
    let mut is_ours = false;
    while let Some(line) = lines.next() {
        if let Some(name) = section_of(line) {
            is_ours = section.trim_matches(['[', ']']) == name;
        }
        let is_setting = is_ours && !goes_on(line) && section_of(line).is_none();
        let pair = line.split_once(['=', ':']).filter(|_| is_setting);
        let Some((key, first)) = pair else {
            sealed.push_str(line);
            sealed.push('\n');
            continue;
        };
        let mut whole = vec![line];
        while let Some(more) = lines.next_if(|more| goes_on(more)) {
            whole.push(more);
        }
        let more = whole[1..].iter().map(|line| line.trim());
        let more = more.filter(|line| !is_comment(line));
        let value: Vec<&str> = [first.trim()].into_iter().chain(more).collect();
        let words = plain_words(&value.join(" "));
        match taken.setting(key.trim(), words.clone()) {
            Some(kept) if kept == words => {
                whole.iter().for_each(|line| {
                    sealed.push_str(line);
                    sealed.push('\n');
                });
            }
            Some(kept) => {
                let quoted = kept.iter().map(|word| quoted(word));
                let quoted = quoted.collect::<Vec<_>>().join(" ");
                sealed.push_str(&format!("{} = {quoted}\n", key.trim()));
            }
            None => {}
        }
    }
    sealed
}

/// A word as pytest splits it off again.
fn quoted(word: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "-_./:=,*@+%".contains(c);
    if !word.is_empty() && word.chars().all(is_plain) {
        return word.into();
    }
    format!("'{}'", word.replace('\'', "'\"'\"'"))
}

/// Row 67 of the build plan: no setting of a project leaves a failing test out.
#[cfg(test)]
mod tests {
    use super::*;

    /// What stays of `addopts` in a `pytest.ini`, what was taken out and what retries.
    fn options(addopts: &str) -> (String, Vec<String>, Vec<String>) {
        let mut taken = Taken::default();
        let text = format!("[pytest]\naddopts = {addopts}\n");
        let sealed = ini(&text, "[pytest]", &mut taken);
        let stays = sealed.strip_prefix("[pytest]\naddopts =").unwrap().trim();
        (stays.into(), taken.out, taken.retries)
    }

    #[test]
    fn an_option_that_leaves_tests_out_goes_with_its_value() {
        for (addopts, stays, out) in [
            (
                "-q -k 'not slow' --strict-markers",
                "-q --strict-markers",
                "addopts -k",
            ),
            ("--maxfail=1 -ra", "-ra", "addopts --maxfail"),
            ("--maxf 1 -ra", "-ra", "addopts --maxf"),
            ("-vx", "-v", "addopts -x"),
            ("-qm 'not slow' -l", "-q -l", "addopts -m"),
            ("-qk'a b'", "-q", "addopts -k"),
            (
                "-p no:hypothesispytest -s",
                "-s",
                "addopts -p no:hypothesispytest",
            ),
            ("-pno:python", "", "addopts -p no:python"),
            ("tests/unit --tb short", "--tb short", "addopts tests/unit"),
        ] {
            let expected = (stays.into(), vec![out.to_string()], Vec::new());
            assert_eq!(options(addopts), expected, "{addopts}");
        }
    }

    #[test]
    fn an_option_that_only_says_how_to_run_stays() {
        for addopts in [
            "-r A -W error::UserWarning",
            "--import-mode importlib --durations=5",
            "-p pytest_asyncio.plugin",
            "--log-format '%(message)s it'\"'\"'s'",
        ] {
            assert_eq!(
                options(addopts),
                (addopts.into(), vec![], vec![]),
                "{addopts}"
            );
        }
    }

    #[test]
    fn a_retry_is_told_apart_from_one_that_is_off() {
        assert_eq!(options("--reruns 2").2, ["addopts --reruns 2"]);
        assert_eq!(options("--retries=3").2, ["addopts --retries 3"]);
        assert_eq!(options("--force-flaky").2, ["addopts --force-flaky"]);
        assert_eq!(options("--reruns 0 -q"), ("-q".into(), vec![], vec![]));
    }

    #[test]
    fn a_name_for_tests_only_adds_to_what_pytest_finds() {
        let mut taken = Taken::default();
        let text = "\
[tool:other]
python_files = none
[tool:pytest]
# a comment
python_files = check_*.py
    test_*.py
norecursedirs = tests
reruns = 2
required_plugins = pytest-rerunfailures
reruns_delay = 5
";
        let sealed = ini(text, "[tool:pytest]", &mut taken);
        let expected = "\
[tool:other]
python_files = none
[tool:pytest]
# a comment
python_files = check_*.py test_*.py *_test.py
";
        assert_eq!(sealed, expected);
        let out = [
            "python_files without *_test.py",
            "norecursedirs",
            "reruns_delay",
        ];
        assert_eq!(taken.out, out);
        assert_eq!(taken.retries, ["reruns = 2"]);
    }

    #[test]
    fn both_tables_of_a_toml_file_are_judged() {
        let mut taken = Taken::default();
        let text = "\
[tool.pytest]
addopts = [\"-q\", \"-x\"]
[tool.pytest.ini_options]
addopts = \"--lf\"
testpaths = [\"tests\"]
retries = 0
";
        let sealed = toml(text, &["tool", "pytest"], &mut taken).unwrap();
        let sealed: Table = sealed.parse().unwrap();
        let expected = "\
[tool.pytest]
addopts = [\"-q\"]
[tool.pytest.ini_options]
addopts = []
testpaths = [\"tests\"]
";
        assert_eq!(sealed, expected.parse().unwrap());
        assert_eq!(taken.out, ["addopts --lf", "addopts -x"]);
        // One that sets nothing of the kind stays as it is written.
        let same = "# kept\n[tool.pytest]\nxfail_strict = true\n";
        assert_eq!(toml(same, &["tool", "pytest"], &mut taken).unwrap(), same);
    }
}
