//! The table under `## Test layers` in the rule file, which names the commands of each layer.

use dod_core::{Language, Layer, Runs, runner};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::command_line;
use crate::files::unmarked;
use crate::report::Fix;
use crate::rule_file::FILE;
use crate::runners::Selection;

pub const HEADING: &str = "Test layers";
const COLUMNS: [&str; 3] = ["layer", "command", "runs"];

/// Every layer by its name in the table, with a command to show what one looks like.
const LAYERS: [(Layer, &str, Example); 10] = [
    (Layer::Static, "static", Example::same("dod check --static")),
    (
        Layer::Unit,
        "unit",
        Example {
            rust: "cargo nextest run --lib --bins",
            shell: "bats tests/unit",
        },
    ),
    (
        Layer::Integration,
        "integration",
        Example {
            rust: "cargo nextest run --test 'int_*'",
            shell: "bats tests/integration",
        },
    ),
    (
        Layer::Property,
        "property",
        Example {
            rust: "cargo nextest run --test 'prop_*'",
            shell: "dod prop tests/property",
        },
    ),
    (
        Layer::EndToEnd,
        "end-to-end",
        Example {
            rust: "cargo nextest run --test 'e2e_*'",
            shell: "bats tests/e2e",
        },
    ),
    (Layer::Model, "model", Example::same("tlc models")),
    (
        Layer::Fuzz,
        "fuzz",
        Example {
            rust: "cargo nextest run --test 'fuzz_*'",
            shell: "dod prop --bytes tests/fuzz",
        },
    ),
    (
        Layer::Smoke,
        "smoke",
        Example {
            rust: "cargo nextest run --test 'smoke_*'",
            shell: "bats tests/smoke",
        },
    ),
    // One layer to who reads the table. A library's row and a program's are told apart by what they
    // start.
    (
        Layer::LibraryContract,
        "contract",
        Example::same("cargo semver-checks"),
    ),
    (
        Layer::ProgramContract,
        "contract",
        Example {
            rust: "cargo nextest run --test 'contract_*'",
            shell: "bats tests/contract",
        },
    ),
];

/// A command as a project in one language names it.
struct Example {
    rust: &'static str,
    shell: &'static str,
}

impl Example {
    const fn same(command: &'static str) -> Self {
        Self {
            rust: command,
            shell: command,
        }
    }

    fn of(&self, language: Language) -> &'static str {
        match language {
            Language::Rust => self.rust,
            Language::Shell | Language::Python => self.shell,
        }
    }
}

pub fn name(layer: Layer) -> &'static str {
    let named = LAYERS.iter().find(|(known, ..)| *known == layer);
    named.map_or("", |(_, name, _)| name)
}

/// The rows that a rule file with no table may start from, for the layers that the project needs.
pub fn example(language: Language, needs: impl Fn(Layer) -> bool) -> String {
    let needed = LAYERS.iter().filter(|(layer, ..)| needs(*layer));
    let rows = needed
        .map(|(_, name, example)| format!("| {name} | `{}` | gate |\n", example.of(language)));
    format!(
        "## {HEADING}\n\n| Layer | Command | Runs |\n|---|---|---|\n{}",
        rows.collect::<String>()
    )
}

/// A command that dod can start.
#[derive(Clone, PartialEq, Eq)]
pub struct Command {
    /// As the table writes it.
    pub text: String,
    pub words: Vec<String>,
    /// The tests it chooses. The static layer's command starts no runner.
    pub selection: Option<Selection>,
    pub runs: Runs,
}

pub struct Row {
    pub layer: Layer,
    /// Or why dod runs none, and what mends that.
    pub command: Result<Command, Fix>,
}

/// Every layer, or why there is no table to read them from. A layer has a row for each command that
/// it names, and one with a fault where it names none or its rows go wrong together. `language` is
/// that of the examples.
pub fn read(text: Option<&str>, language: Language) -> Result<Vec<Row>, String> {
    let text = text.ok_or_else(|| format!("no {FILE} is tracked"))?;
    let table = table(unmarked(text))?;
    let of_layer = |(layer, name, example): &(Layer, &str, Example)| {
        let example = example.of(language);
        let is_own = |cells: &&[Cell; 3]| match layer {
            Layer::LibraryContract => cells[1].is_of_libraries(),
            Layer::ProgramContract => !cells[1].is_of_libraries(),
            _ => true,
        };
        let rows = table.iter().filter(|cells| cells[0].says(name));
        let commands = rows
            .filter(is_own)
            .map(|cells| command(*layer, example, cells));
        let mut commands: Vec<_> = commands.collect();
        if commands.is_empty() {
            commands.push(Err(Fix {
                saw: format!("the table has no row for the {}", called(*layer)),
                cause: "a project names a command for each layer that it needs".into(),
                write: format!("add the row | {name} | `{example}` | gate |"),
            }));
        } else if let Some(fix) = together(*layer, &commands) {
            commands = vec![Err(fix)];
        }
        let row = |command| Row {
            layer: *layer,
            command,
        };
        commands.into_iter().map(row).collect::<Vec<_>>()
    };
    Ok(LAYERS.iter().flat_map(of_layer).collect())
}

/// What is wrong with the rows of one layer beside each other, though each may be sound by itself.
fn together(layer: Layer, commands: &[Result<Command, Fix>]) -> Option<Fix> {
    let called = called(layer);
    if commands.len() > 1 && matches!(layer, Layer::Static | Layer::LibraryContract) {
        return Some(Fix {
            saw: format!("the table has more than one row for the {called}"),
            cause: "its one command judges the whole project".into(),
            write: "keep one row".into(),
        });
    }
    let known: Vec<&Command> = commands.iter().flatten().collect();
    let mut twice = known.iter().enumerate();
    if let Some((_, command)) = twice.find(|(at, command)| {
        let mut before = known[..*at].iter();
        before.any(|before| before.selection == command.selection)
    }) {
        return Some(Fix {
            saw: format!("the table names `{}` twice for the {called}", command.text),
            cause: "each row of a layer adds tests of its own".into(),
            write: "keep one of the two rows".into(),
        });
    }
    let is_apart = known.windows(2).any(|two| two[0].runs != two[1].runs);
    is_apart.then(|| Fix {
        saw: format!("the rows of the {called} do not run in one place"),
        cause: "main's run of a workflow stands for a whole layer or for none of it".into(),
        write: "write the same in the Runs column of each of them".into(),
    })
}

/// A cell's plain text and its code spans.
#[derive(Clone, Default)]
struct Cell {
    text: String,
    code: Vec<String>,
}

impl Cell {
    /// Whether the plain text is this word, in small letters or not.
    fn says(&self, word: &str) -> bool {
        self.text.trim().eq_ignore_ascii_case(word)
    }

    /// Whether the command compares libraries, as no other contract test does.
    fn is_of_libraries(&self) -> bool {
        let mut words = self.code.iter().flat_map(|code| code.split_whitespace());
        words.next() == Some("cargo") && words.next() == Some("semver-checks")
    }
}

/// The layer in a sentence, where the two contract layers have to be told apart.
fn called(layer: Layer) -> String {
    let of = match layer {
        Layer::LibraryContract => " of libraries",
        Layer::ProgramContract => " of programs and scripts",
        _ => "",
    };
    format!("{} layer{of}", name(layer))
}

/// The rows of the first table under the heading, each with its three cells in the order above.
fn table(text: &str) -> Result<Vec<[Cell; 3]>, String> {
    let mut heading = None;
    let mut inside = false;
    let mut cells: Vec<Cell> = Vec::new();
    let mut columns: Option<[usize; 3]> = None;
    let mut rows = Vec::new();
    for event in Parser::new_ext(text, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::Heading { .. }) if inside => break,
            Event::Start(Tag::Heading { .. }) => heading = Some(String::new()),
            Event::End(TagEnd::Heading(_)) => {
                inside = heading.take().is_some_and(|name| name.trim() == HEADING);
            }
            Event::Start(Tag::TableHead | Tag::TableRow) => cells.clear(),
            Event::Start(Tag::TableCell) => cells.push(Cell::default()),
            Event::Text(words) => {
                if let Some(heading) = &mut heading {
                    heading.push_str(&words);
                } else if let Some(cell) = cells.last_mut() {
                    cell.text.push_str(&words);
                }
            }
            Event::Code(code) => {
                if let Some(cell) = cells.last_mut() {
                    cell.code.push(code.into_string());
                }
            }
            Event::End(TagEnd::TableHead) if inside => {
                let at = |column| cells.iter().position(|cell| cell.says(column));
                let [Some(layer), Some(command), Some(runs)] = COLUMNS.map(at) else {
                    return Err(format!(
                        "the table under `## {HEADING}` in {FILE} lacks one of the columns Layer, \
                         Command and Runs"
                    ));
                };
                columns = Some([layer, command, runs]);
            }
            Event::End(TagEnd::TableRow) if inside => {
                let cell = |at: usize| {
                    let mut cell = cells.get(at).cloned().unwrap_or_default();
                    cell.text = cell.text.trim().into();
                    cell
                };
                rows.extend(columns.map(|columns| columns.map(cell)));
            }
            Event::End(TagEnd::Table) if inside => return Ok(rows),
            _ => {}
        }
    }
    Err(if inside {
        format!("no table stands under `## {HEADING}` in {FILE}")
    } else {
        format!("{FILE} has no heading `## {HEADING}`")
    })
}

fn command(layer: Layer, example: &str, [_, command, runs]: &[Cell; 3]) -> Result<Command, Fix> {
    let called = called(layer);
    let [text] = &command.code[..] else {
        let saw = match command.code.len() {
            0 => format!("the {called} names no command in backquotes"),
            _ => format!("the {called} names more than one command"),
        };
        return Err(Fix {
            saw,
            cause: "a row is one command, which dod starts itself".into(),
            write: format!(
                "name one command there, such as `{example}`, and give each further one a row of its \
                 own"
            ),
        });
    };
    let refused = |why: String| Fix {
        saw: format!("dod cannot start `{text}` of the {called}: {why}"),
        cause: "dod starts the runner itself, with no shell, and reads the runner's own report"
            .into(),
        write: format!("name a command such as `{example}`"),
    };
    let words = command_line::words(text).map_err(refused)?;
    let runner = runner(layer, &words).ok_or_else(|| Fix {
        saw: match layer {
            Layer::Static => format!("the {called}'s command is `{text}`"),
            _ => format!("`{text}` of the {called} {}", fault(layer, &words)),
        },
        cause: "a layer counts by the tests its runner reports, and never by an exit code alone"
            .into(),
        write: match layer {
            Layer::Static => format!("name `{example}`, dod's own first stage"),
            Layer::Model => format!("name a command that starts with `tlc`, such as `{example}`"),
            Layer::LibraryContract => format!(
                "write `{example}` with no word behind it. dod compares every library that a \
                 registry may take with main's"
            ),
            Layer::Fuzz => format!(
                "name a command that starts with `cargo nextest run` or `dod prop --bytes`, such \
                 as `{example}`"
            ),
            _ => format!(
                "name a command that starts with `cargo nextest run`, `bats` or `dod prop`, such \
                 as `{example}`"
            ),
        },
    })?;
    let selection = Selection::parse(runner, &words).map_err(refused)?;
    Ok(Command {
        text: text.clone(),
        words,
        selection,
        runs: place(layer, runs)?,
    })
}

/// Why a layer's command starts no runner that counts there.
fn fault(layer: Layer, words: &[String]) -> &'static str {
    let gives_bytes = words.starts_with(&["dod".into(), "prop".into(), "--bytes".into()]);
    match layer {
        Layer::LibraryContract => "has an option, and dod passes none on",
        Layer::Fuzz => "starts no runner that gives its tests raw bytes",
        _ if gives_bytes => "gives its tests raw bytes, which is for the fuzz layer",
        _ => "starts no runner dod knows",
    }
}

/// Only end-to-end tests and models may run after the merge, in a workflow that dod can ask GitHub
/// for.
fn place(layer: Layer, runs: &Cell) -> Result<Runs, Fix> {
    const AFTER: &str = "after merge:";
    // The workflow may stand in backquotes, by itself or with the words before it.
    let text = [&runs.text, &runs.code.concat()].map(|part| part.trim().to_string());
    let text = text.join(" ").trim().to_string();
    let may_wait = matches!(layer, Layer::EndToEnd | Layer::Model);
    if text.eq_ignore_ascii_case("gate") {
        return Ok(Runs::Gate);
    }
    let after = text.split_at_checked(AFTER.len());
    let after = after.filter(|(words, _)| words.eq_ignore_ascii_case(AFTER));
    if let Some((_, workflow)) = after.filter(|_| may_wait)
        && is_workflow(workflow.trim())
    {
        return Ok(Runs::AfterMerge(workflow.trim().into()));
    }
    let says = match text.as_str() {
        "" => "nothing".into(),
        text => format!("`{text}`"),
    };
    Err(Fix {
        saw: format!("the Runs column says {says} for the {}", called(layer)),
        cause: if may_wait {
            "the layer runs in the gate, or after the merge in a workflow that dod asks GitHub \
             for by its file"
                .into()
        } else {
            "the gate runs this layer on every change".into()
        },
        write: if may_wait {
            "write `gate`, or `after merge: <workflow>` with the name of its file in \
             .github/workflows, such as `after merge: e2e.yml`"
                .into()
        } else {
            "write `gate`".into()
        },
    })
}

/// Whether the name is that of a workflow's file. It becomes one part of an address, so it holds no
/// letter that would lead to another one.
fn is_workflow(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    let stem = name
        .strip_suffix(".yml")
        .or_else(|| name.strip_suffix(".yaml"));
    stem.is_some_and(|stem| !stem.is_empty()) && name.bytes().all(plain)
}
