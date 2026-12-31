//! Reads what in a Shell source skips a test, runs it again or silences shellcheck, and what each
//! test of bats does. It goes through shfmt's syntax tree, so a string or a here-document never
//! counts.

use serde_json::Value;

use crate::languages;
use crate::marks::{Brought, Function, Loaded, Place, Source, Told};
use crate::shell_tree::{line, offset};

/// The setting that has bats run a failed test again.
const RETRIES: &str = "BATS_TEST_RETRIES";

/// Whether a script may hold something that `read` looks for, so that shfmt need not read the ones
/// that do not.
pub fn may_hold(text: &str) -> bool {
    let words = ["shellcheck", "skip", "sleep", RETRIES];
    words.iter().any(|word| text.contains(word)) || may_read(text)
}

/// Whether a script may read another file as Shell.
fn may_read(text: &str) -> bool {
    // As in `'.' ./lib.sh` or `{ :;. ./lib.sh; }`.
    let is_dot = |word: &str| word.trim_matches(|c| "'\"\\`;&|(){}!".contains(c)) == ".";
    text.contains("load") || text.contains("source") || text.split_whitespace().any(is_dot)
}

/// `is_bats` tells a file of tests from another script.
pub fn read(tree: &Value, text: &str, is_bats: bool) -> Source {
    let mut reader = Reader {
        text,
        lines: text.lines().collect(),
        source: Source::default(),
        is_told_a_shell: false,
        is_told_the_analysis: false,
        led: Vec::new(),
        brought: Vec::new(),
        in_setup: Vec::new(),
        callers: Vec::new(),
    };
    if is_bats {
        reader.focus();
    }
    reader.node(tree, &At::default());
    reader.meanings(is_bats);
    reader.source
}

/// What surrounds a command.
#[derive(Clone, Default)]
struct At {
    /// The name of the function or test around it.
    name: String,
    /// Whether something that may differ between two runs decides that it runs.
    is_conditional: bool,
    /// Whether something decides that, be it the same in every run.
    may_not_run: bool,
    is_in_loop: bool,
    /// Whether nothing happens when it fails.
    may_fail: bool,
    /// The function it stands in, by its place in the source's list.
    function: Option<usize>,
}

struct Reader<'t> {
    text: &'t str,
    lines: Vec<&'t str>,
    source: Source,
    /// Whether a `shell=` came before that counts for the whole script.
    is_told_a_shell: bool,
    /// The same for `extended-analysis=`.
    is_told_the_analysis: bool,
    /// The file that `source=` names for each command around this one, and the directive's line.
    led: Vec<(String, usize)>,
    /// What surely gave `skip` another meaning up to here, in this function and in this shell.
    brought: Vec<Brought>,
    /// The same at the end of `setup`.
    in_setup: Vec<Brought>,
    /// The function that each skip stands in, by its place in the source's list.
    callers: Vec<Option<usize>>,
}

impl Reader<'_> {
    /// bats runs a file from its first line to its last before each test, and `setup` after that.
    fn meanings(&mut self, is_bats: bool) {
        let setup = if is_bats { &self.in_setup[..] } else { &[] };
        let functions = &self.source.functions;
        let meanings = &mut self.source.meanings;
        for (caller, before) in self.callers.iter().zip(&mut meanings.of_skips) {
            let Some(caller) = caller else {
                continue;
            };
            before.extend_from_slice(&self.brought);
            if functions[*caller].is_test {
                before.extend_from_slice(setup);
            }
        }
        meanings.after = [&self.brought, setup].concat();
    }

    /// Reads what a shell of its own runs, which hands nothing back.
    fn apart(&mut self, read: impl FnOnce(&mut Self)) {
        let before = self.brought.clone();
        read(self);
        self.brought = before;
    }

    /// bats reads this mark line by line, before it knows of here-documents.
    fn focus(&mut self) {
        for (at, line) in self.lines.iter().enumerate() {
            let words = line.replace(['#', '='], " ");
            let mut words = words.split_whitespace();
            let is_mark = line.trim_start().starts_with('#')
                && words.next() == Some("bats")
                && matches!(words.next(), Some("test_tags" | "file_tags"));
            if is_mark && line.contains("bats:focus") {
                self.source.focus.push(Place {
                    what: line.trim().into(),
                    at: at + 1,
                    on: String::new(),
                    lacks: None,
                });
            }
        }
    }

    fn node(&mut self, node: &Value, at: &At) {
        let fields = match node {
            Value::Object(fields) => fields,
            Value::Array(nodes) => {
                nodes.iter().for_each(|node| self.node(node, at));
                return;
            }
            _ => return,
        };
        if let (Some(hash), Some(Value::String(text))) = (fields.get("Hash"), fields.get("Text")) {
            self.comment(text, line(hash).unwrap_or(1));
            return;
        }
        if gives_retries(node) {
            self.retries(node);
        }
        let around = self.led.len();
        self.led.extend(leads(node));
        // The one above every command stays for the whole script.
        let stays = self.led.get(around);
        let stays = stays.is_some_and(|(_, line)| self.is_above_every_command(*line));
        match fields.get("Type").and_then(Value::as_str) {
            Some("FuncDecl") => {
                let name = fields["Name"]["Value"].as_str().unwrap_or_default();
                if name == "skip" && !at.may_not_run {
                    self.brought.push(Brought::Skip);
                }
                self.function(node, name.into(), false, at);
            }
            Some("Subshell" | "CmdSubst" | "ProcSubst") => {
                self.apart(|reader| fields.values().for_each(|field| reader.node(field, at)));
            }
            Some("TestDecl") => {
                let name = literal(&fields["Description"]);
                let name = name.unwrap_or_else(|| self.raw(&fields["Description"]).into());
                self.function(node, name, true, at);
            }
            Some("IfClause") => self.branches(node, at),
            Some("CaseClause") => {
                self.node(&node["Word"], at);
                let mut within = at.clone();
                within.may_not_run = true;
                within.is_conditional |= !is_constant(&node["Word"]);
                self.node(&node["Items"], &within);
            }
            Some("WhileClause") => {
                let mut within = at.clone();
                within.is_in_loop = true;
                self.node(
                    &node["Cond"],
                    &At {
                        may_fail: true,
                        ..within.clone()
                    },
                );
                within.is_conditional |= !is_constant(&node["Cond"]);
                within.may_not_run = true;
                self.node(&node["Do"], &within);
                self.node(&node["DoLast"], &within);
            }
            Some("ForClause") => {
                self.node(&node["Loop"], at);
                let within = At {
                    is_in_loop: true,
                    may_not_run: true,
                    ..at.clone()
                };
                self.node(&node["Do"], &within);
                self.node(&node["DoLast"], &within);
            }
            Some("BinaryCmd") => self.two(node, at),
            Some("CallExpr") => self.command(node, at),
            // Each of these ends a test when it says no.
            Some("TestClause" | "ArithmCmd") => {
                self.checks(at);
                fields.values().for_each(|field| self.node(field, at));
            }
            _ => fields.values().for_each(|field| self.node(field, at)),
        }
        if !stays {
            self.led.truncate(around);
        }
    }

    /// `# shellcheck disable=SC2086,SC2034 # why`, one exception for each check, and what a
    /// script says of itself as a whole.
    fn comment(&mut self, text: &str, at: usize) {
        let Some(directive) = directive(text) else {
            return;
        };
        let mut below = self.lines.iter().skip(at);
        let on = below.find(|line| is_code(line));
        let on = on.map_or("the end of the file", |line| line.trim());
        for (key, value) in keys(directive) {
            match key {
                "shell" => self.shell(value, at),
                "extended-analysis" => self.analysis(value, at),
                "disable" => {
                    for check in value.split(',') {
                        self.source.silenced.push(Place {
                            what: format!("# shellcheck disable={check}"),
                            at,
                            on: on.into(),
                            lacks: None,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    /// Where shellcheck takes a directive for the whole script.
    fn is_above_every_command(&self, at: usize) -> bool {
        !self.lines.iter().take(at).any(|line| is_code(line))
    }

    /// shellcheck follows what a script does with its values unless the first `extended-analysis=`
    /// above every command says otherwise. `local` does not follow it into a sourced file, which
    /// takes findings away too. A value that shellcheck does not know changes nothing, and is a
    /// finding of its own.
    fn analysis(&mut self, value: &str, at: usize) {
        let is_known = ["false", "full", "local", "none", "true"].contains(&value);
        if self.is_told_the_analysis || !is_known || !self.is_above_every_command(at) {
            return;
        }
        self.is_told_the_analysis = true;
        if !["full", "true"].contains(&value) {
            self.source.silenced.push(Place {
                what: format!("# shellcheck extended-analysis={value}"),
                at,
                on: "the whole script".into(),
                lacks: None,
            });
        }
    }

    /// shellcheck judges the whole script as one for the shell that the first `shell=` above every
    /// command names. Where the `#!` line starts another one, no finding is about what that one
    /// cannot run.
    fn shell(&mut self, shell: &str, at: usize) {
        if self.is_told_a_shell || !self.is_above_every_command(at) {
            return;
        }
        self.is_told_a_shell = true;
        let first = self.lines.first().copied().unwrap_or_default();
        let starts = languages::named_program(first.as_bytes());
        let starts = starts.as_deref().and_then(dialect);
        if starts.is_some() && starts != dialect(shell) {
            self.source.silenced.push(Place {
                what: format!("# shellcheck shell={shell}"),
                at,
                on: first.trim().into(),
                lacks: None,
            });
        }
    }

    fn function(&mut self, node: &Value, name: String, is_test: bool, at: &At) {
        self.source.functions.push(Function {
            path: vec![name.clone()],
            at: line(&node["Pos"]).unwrap_or(1),
            is_test,
            is_for_tests: is_test,
            ..Function::default()
        });
        let is_setup = name == "setup";
        let within = At {
            name,
            function: Some(self.source.functions.len() - 1),
            ..At::default()
        };
        let before = std::mem::take(&mut self.brought);
        self.node(&node["Body"], &within);
        let brought = std::mem::replace(&mut self.brought, before);
        if is_setup {
            self.in_setup = brought;
        }
        self.node(&node["Description"], at);
    }

    /// An `if`, an `elif` or an `else`.
    fn branches(&mut self, node: &Value, at: &At) {
        let mut within = at.clone();
        self.node(
            &node["Cond"],
            &At {
                may_fail: true,
                ..at.clone()
            },
        );
        within.is_conditional |= !is_constant(&node["Cond"]);
        within.may_not_run = true;
        self.node(&node["Then"], &within);
        self.node(&node["ThenLast"], &within);
        if !node["Else"].is_null() {
            self.branches(&node["Else"], &within);
        }
        self.node(&node["Last"], &within);
        self.node(&node["CondLast"], &within);
    }

    /// Two commands with `&&`, `||` or a pipe between them.
    fn two(&mut self, node: &Value, at: &At) {
        let is_or = node["Op"] == "||";
        let mut second = at.clone();
        let is_pipe = !is_or && node["Op"] != "&&";
        if !is_pipe {
            second.is_conditional |= !is_constant(&node["X"]);
            second.may_not_run = true;
        }
        let first = At {
            may_fail: at.may_fail || is_or,
            ..at.clone()
        };
        if is_pipe {
            self.apart(|reader| reader.node(&node["X"], &first));
            self.apart(|reader| reader.node(&node["Y"], &second));
        } else {
            self.node(&node["X"], &first);
            self.node(&node["Y"], &second);
        }
    }

    fn command(&mut self, node: &Value, at: &At) {
        self.node(&node["Assigns"], at);
        self.node(&node["Args"], at);
        let args = node["Args"].as_array().map_or(&[][..], Vec::as_slice);
        let Some(first) = args.first() else {
            return;
        };
        let words: Vec<Option<String>> = args.iter().map(literal).collect();
        let is_retry = |word: &Value| sets_retries(word) || is(word, RETRIES);
        // Such as `env BATS_TEST_RETRIES=2 bats tests` or `read BATS_TEST_RETRIES`.
        if words[0].as_deref() != Some("unset") && args.iter().any(is_retry) {
            self.retries(node);
        }
        let place = line(&node["Pos"]).unwrap_or(1);
        let name = self.name(first);
        if name == "skip" {
            let has_reason = match (args.get(1), words.get(1)) {
                (Some(_), Some(Some(reason))) => reason.contains(char::is_alphanumeric),
                (reason, _) => reason.is_some(),
            };
            let lacks = if !has_reason {
                Some("a reason")
            } else {
                (!at.is_conditional).then_some("a condition")
            };
            self.source.skips.push(Place {
                what: self.raw(node).into(),
                at: place,
                on: at.name.clone(),
                lacks,
            });
            let before = self.brought.clone();
            self.source.meanings.of_skips.push(before);
            self.callers.push(at.function);
        }
        let file = args.get(1..).and_then(file_read);
        if let (true, Some(file)) = ([".", "load", "source"].contains(&&*name), file) {
            let file = loaded(file, name == "load");
            if let (Some(file), false) = (&file, at.may_not_run) {
                self.brought.push(Brought::File(file.clone()));
            }
            if let Some(file) = &file {
                self.told(node, file);
            }
            self.source.meanings.loads.push(file);
        }
        // What `run` starts is the first of its words that is no option.
        let is_option = |word: &&Option<String>| {
            let word = word.as_deref();
            word.is_some_and(|word| word.starts_with(['-', '!']))
        };
        let started = if name == "run" {
            1 + words[1..].iter().take_while(is_option).count()
        } else {
            0
        };
        let started = args.get(started).map(|word| self.name(word));
        let is_program = |name: String| {
            name.contains('/') || ["bash", "dash", "ksh", "sh", "zsh"].contains(&&*name)
        };
        let Some(function) = at.function else {
            return;
        };
        let function = &mut self.source.functions[function];
        if started.is_some_and(is_program) {
            function.starts.push(place);
        }
        if name == "sleep" && !at.is_in_loop {
            function.sleeps.push(place);
        }
        if name == "run" {
            function.checks |= !at.may_fail && expects_code(&words[1..]);
        } else if !at.may_fail && !NEVER_FAIL.contains(&&*name) {
            function.mentions.insert(name);
        }
    }

    /// Notes which file shellcheck reads for one that a command takes in. It never reads what
    /// `load` of bats does.
    fn told(&mut self, node: &Value, loaded: &Loaded) {
        let Some((named, line)) = self.led.last().filter(|_| !loaded.is_by_bats) else {
            return;
        };
        let command = self.raw(node).replace("\\\n", " ");
        let command: Vec<&str> = command.split_whitespace().collect();
        let place = Place {
            what: format!("# shellcheck source={named}"),
            at: *line,
            on: command.join(" "),
            lacks: None,
        };
        self.source.told.push(Told {
            named: named.clone(),
            loaded: loaded.clone(),
            place,
        });
    }

    /// A command's name, or how the script writes it where that is known only as it runs.
    fn name(&self, word: &Value) -> String {
        literal(word).unwrap_or_else(|| self.raw(word).into())
    }

    fn checks(&mut self, at: &At) {
        if let (Some(function), false) = (at.function, at.may_fail) {
            self.source.functions[function].checks = true;
        }
    }

    fn retries(&mut self, node: &Value) {
        self.source.retries.push(Place {
            what: self.raw(node).into(),
            at: line(&node["Pos"]).unwrap_or(1),
            on: String::new(),
            lacks: None,
        });
    }

    /// A node as the script writes it.
    fn raw(&self, node: &Value) -> &str {
        let range = offset(&node["Pos"]).zip(offset(&node["End"]));
        let text = range.and_then(|(start, end)| self.text.get(start..end));
        text.unwrap_or_default()
    }
}

/// What a comment says to shellcheck.
fn directive(comment: &str) -> Option<&str> {
    let directive = comment.trim_start().strip_prefix("shellcheck")?;
    directive
        .starts_with(char::is_whitespace)
        .then_some(directive)
}

/// The first `source=` above a command, and its line. It counts for all that the command holds, but
/// where one inside names another file. shellcheck reads no script with one behind a command.
fn leads(command: &Value) -> Option<(String, usize)> {
    let mut comments = command["Comments"].as_array()?.iter();
    comments.find_map(|comment| {
        let keys = keys(directive(comment["Text"].as_str()?)?);
        let (_, file) = keys.into_iter().find(|(key, _)| *key == "source")?;
        Some((file.into(), line(&comment["Hash"])?))
    })
}

/// The `key=value` pairs of a directive, up to a comment or to what shellcheck cannot read. As
/// shellcheck reads them, a quote counts only where a value starts, and the next key may follow a
/// value with no space between: `source="a"disable=SC2086`.
fn keys(directive: &str) -> Vec<(&str, &str)> {
    let mut keys = Vec::new();
    let mut rest = directive;
    while let Some((key, after)) = rest.trim_start().split_once('=') {
        if !key.chars().all(|c| c.is_ascii_alphabetic() || c == '-') {
            break;
        }
        let quoted = after.strip_prefix(['\'', '"']);
        let split = match quoted {
            Some(inside) => inside.split_once(&after[..1]),
            None => {
                let is_part = |c: char| match key {
                    "disable" => c.is_ascii_alphanumeric() || "-,".contains(c),
                    "extended-analysis" => c.is_ascii_alphabetic(),
                    _ => !c.is_whitespace(),
                };
                let end = after.find(|c| !is_part(c)).unwrap_or(after.len());
                Some(after.split_at(end))
            }
        };
        let Some((value, left)) = split else {
            break;
        };
        keys.push((key, value));
        rest = left;
    }
    keys
}

/// Whether a line is neither blank nor a comment.
fn is_code(line: &str) -> bool {
    let line = line.trim_start();
    !line.is_empty() && !line.starts_with('#')
}

/// What shellcheck judges a script for this shell as. `None` for a program that is no shell by its
/// name, such as `nix-shell` or `with-contenv`, since it may start any.
fn dialect(shell: &str) -> Option<&str> {
    if shell.starts_with("busybox") {
        return Some("busybox");
    }
    match languages::unnumbered(shell) {
        "ash" | "dash" => Some("dash"),
        name if name == "bats" || name.ends_with("bash") => Some("bash"),
        name if name.ends_with("ksh") => Some("ksh"),
        name => name.ends_with("sh").then_some(name),
    }
}

/// Commands that end no test. Every other one does when it fails.
const NEVER_FAIL: [&str; 12] = [
    ".",
    ":",
    "bats_load_library",
    "bats_require_minimum_version",
    "echo",
    "load",
    "printf",
    "skip",
    "sleep",
    "source",
    "true",
    "unset",
];

/// Whether `run` is told which exit code to expect, as in `run -0 dod` or `run ! dod`. Without one
/// it keeps a failure from ending the test.
fn expects_code(words: &[Option<String>]) -> bool {
    let is_code = |word: &str| {
        let number = word.strip_prefix('-').map(str::parse::<u8>);
        word == "!" || number.is_some_and(|number| number.is_ok())
    };
    let options = words.iter().map_while(Option::as_deref);
    let mut options = options.take_while(|word| *word == "!" || word.starts_with('-'));
    options.any(is_code)
}

/// The word that names the file, of those behind `.`, `source` or `load`.
pub fn file_read(given: &[Value]) -> Option<&Value> {
    let options = match given.first().and_then(literal).as_deref() {
        Some("--") => 1,
        // Bash 5.3 looks for the file in the folders that `-p` names.
        Some("-p") => 2,
        _ => 0,
    };
    given.get(options)
}

/// The text of a word that holds no variable and no command.
pub fn literal(word: &Value) -> Option<String> {
    let mut text = String::new();
    for part in word["Parts"].as_array()? {
        match part["Type"].as_str()? {
            "Lit" => text.extend(part["Value"].as_str()?.chars().filter(|c| *c != '\\')),
            "SglQuoted" => text.push_str(part["Value"].as_str().unwrap_or_default()),
            "DblQuoted" if part["Parts"].is_null() => {}
            "DblQuoted" => text.push_str(&literal(part)?),
            _ => return None,
        }
    }
    Some(text)
}

fn is(word: &Value, text: &str) -> bool {
    literal(word).is_some_and(|value| value == text)
}

fn is_zero(word: &Value) -> bool {
    is(word, "0")
}

/// Whether a node gives the setting a value other than 0.
fn gives_retries(node: &Value) -> bool {
    const COMPARES: [&str; 4] = ["!=", "<=", "==", ">="];
    let value = &node["Value"];
    let sets = |operator: &Value| {
        let operator = operator.as_str().unwrap_or_default();
        operator.ends_with('=') && !COMPARES.contains(&operator)
    };
    match node["Type"].as_str() {
        // `${BATS_TEST_RETRIES:=2}`
        Some("ParamExp") => {
            let (to, exp) = (&node["Param"], &node["Exp"]);
            names(to, RETRIES) && sets(&exp["Op"]) && !is_zero(&exp["Word"])
        }
        // `((BATS_TEST_RETRIES = 2))` and `let`
        Some("BinaryArithm") => {
            is(&node["X"], RETRIES) && sets(&node["Op"]) && !is_zero(&node["Y"])
        }
        // `for BATS_TEST_RETRIES in 2`
        Some("WordIter") => names(&node["Name"], RETRIES),
        // `NAME=value`, by itself, before a command, or after `export`
        _ if names(&node["Name"], RETRIES) => value.is_object() && !is_zero(value),
        // `export "NAME=value"`
        _ => node["Naked"] == true && sets_retries(value),
    }
}

/// Whether a word is `BATS_TEST_RETRIES=2`, or has a variable for the number.
fn sets_retries(word: &Value) -> bool {
    let (before, _) = around_variables(word);
    let value = before.strip_prefix(RETRIES);
    value.is_some_and(|value| value.starts_with('=') || value.starts_with("+="))
        && !is(word, &format!("{RETRIES}=0"))
}

/// The text of a word before its first variable or command, and the text after its last one. Both
/// are the whole of a word that has none.
fn around_variables(word: &Value) -> (String, String) {
    fn read(word: &Value, before: &mut String, after: &mut Option<String>) {
        for part in word["Parts"].as_array().into_iter().flatten() {
            let whole = serde_json::json!({ "Parts": [part] });
            match (literal(&whole), after.as_mut()) {
                (Some(text), Some(after)) => after.push_str(&text),
                (Some(text), None) => before.push_str(&text),
                (None, _) if part["Type"] == "DblQuoted" => read(part, before, after),
                (None, _) => *after = Some(String::new()),
            }
        }
    }
    let (mut before, mut after) = (String::new(), None);
    read(word, &mut before, &mut after);
    let after = after.unwrap_or_else(|| before.clone());
    (before, after)
}

/// The file that a word names. `None` where only a run tells its name.
fn loaded(word: &Value, is_by_bats: bool) -> Option<Loaded> {
    let (_, path) = around_variables(word);
    let is_whole = literal(word).is_some();
    let path = if is_whole {
        path
    } else {
        // What a variable ends with may be the start of a name.
        path.split_once('/')?.1.into()
    };
    (!path.contains(['*', '?', '['])).then_some(Loaded {
        path,
        is_whole,
        is_by_bats,
    })
}

fn names(name: &Value, known: &str) -> bool {
    name["Value"].as_str() == Some(known)
}

/// Whether a condition says the same in every run: it reads no variable, runs no command but those
/// that compare what stands there, and looks at no file.
fn is_constant(node: &Value) -> bool {
    const PLAIN: [&str; 5] = [":", "[", "false", "test", "true"];
    match node {
        Value::Array(nodes) => nodes.iter().all(is_constant),
        Value::Object(fields) => {
            let is_plain = match fields.get("Type").and_then(Value::as_str) {
                Some("ParamExp" | "CmdSubst" | "ProcSubst" | "ArithmExp") => false,
                Some("CallExpr") => {
                    let args = node["Args"].as_array().map_or(&[][..], Vec::as_slice);
                    let words: Option<Vec<String>> = args.iter().map(literal).collect();
                    words.is_some_and(|words| {
                        let name = words.first().map_or("", String::as_str);
                        PLAIN.contains(&name) && !words[1..].iter().any(|word| is_of_file(word))
                    })
                }
                Some("UnaryTest" | "BinaryTest") => !is_of_file(node["Op"].as_str().unwrap_or("")),
                // A word in it may be a variable's name.
                Some("ArithmCmd") => is_number(&node["X"]),
                _ => true,
            };
            is_plain && fields.values().all(is_constant)
        }
        _ => true,
    }
}

fn is_number(node: &Value) -> bool {
    match node {
        Value::Array(nodes) => nodes.iter().all(is_number),
        Value::Object(fields) => match fields.get("Type").and_then(Value::as_str) {
            Some("Lit") => {
                let value = node["Value"].as_str().unwrap_or_default();
                value.bytes().all(|byte| byte.is_ascii_digit())
            }
            _ => fields.values().all(is_number),
        },
        _ => true,
    }
}

/// Whether an operator of `test` asks the computer something. The others compare words.
fn is_of_file(operator: &str) -> bool {
    match operator.strip_prefix('-') {
        Some("ef" | "nt" | "ot") => true,
        Some(letter) => {
            letter.len() == 1
                && !["n", "z"].contains(&letter)
                && letter.is_ascii()
                && letter.bytes().all(|byte| byte.is_ascii_alphabetic())
        }
        None => false,
    }
}
