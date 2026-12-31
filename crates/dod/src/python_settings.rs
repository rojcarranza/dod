//! What a project's own files say to ruff, Black and mypy.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use toml::{Table, Value};

use crate::report::Listed;
use crate::settings::listed;
use crate::sides::Tree;
use crate::toml_text::table;
use crate::under_main::{File, Settings};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Ruff,
    Black,
    Mypy,
}

/// Each settings file by the path from the root that the tools open.
pub struct PythonSettings {
    files: BTreeMap<String, File>,
    /// The files that ruff reads because another one names them under `extend`.
    extended: Vec<String>,
    /// Those that name one which Git does not track, with its path.
    outside: Vec<(String, String)>,
}

const PYPROJECT: &str = "pyproject.toml";
const RUFF: [&str; 2] = [".ruff.toml", "ruff.toml"];
/// mypy reads the first of these at the root that speaks to it, and `setup.cfg` after
/// `pyproject.toml`.
const MYPY: [&str; 2] = ["mypy.ini", ".mypy.ini"];
const SETUP: &str = "setup.cfg";

/// The line length that ruff and Black take by themselves.
const LINE_LENGTH: i64 = 88;

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// What stands under `tool` for one tool.
fn of_tool<'t>(table: &'t Table, name: &str) -> Option<&'t Table> {
    table.get("tool")?.get(name)?.as_table()
}

/// The oldest Python that the project names, from which ruff and Black tell the syntax they may use.
fn oldest(table: &Table) -> Option<&Value> {
    table.get("project")?.get("requires-python")
}

/// Whether the settings file of a folder says something to mypy.
pub fn speaks_to_mypy(root: &Path) -> bool {
    let read = |name: &str| std::fs::read(root.join(name)).ok();
    let speaks = |name: &str| read(name).is_some_and(|text| to_mypy(name, &text).is_some());
    MYPY.iter()
        .chain(&[PYPROJECT, SETUP])
        .any(|name| speaks(name))
}

/// Whether mypy's settings have it name each module from the folders on its path, so that one more
/// folder there gives other names.
pub fn names_modules_by_path(root: &Path) -> bool {
    let read = |name: &&&str| {
        let text = std::fs::read(root.join(name)).ok()?;
        to_mypy(name, &text)?;
        Some(of_mypy(name, &String::from_utf8_lossy(&text)))
    };
    // mypy reads the first of them that speaks to it, and no other.
    let settings = MYPY
        .iter()
        .chain(&[PYPROJECT, SETUP])
        .find_map(|name| read(&name));
    settings
        .into_iter()
        .flatten()
        .any(|(_, key, value)| key == "explicit_package_bases" && !is_off(&value))
}

/// Whether a `pyproject.toml` says something to Black.
pub fn speaks_to_black(file: &Path) -> bool {
    let text = std::fs::read(file).unwrap_or_default();
    // One that cannot be read is Black's to refuse.
    table(&String::from_utf8_lossy(&text)).map_or(true, |table| of_tool(&table, "black").is_some())
}

/// What a file at the root says to mypy, or `None`.
fn to_mypy(name: &str, text: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(text);
    match name {
        PYPROJECT => match table(&text) {
            Ok(table) => of_tool(&table, "mypy").map(Table::to_string),
            Err(_) => Some(text.into_owned()),
        },
        SETUP
            if !text
                .lines()
                .any(|line| line.trim_start().starts_with("[mypy")) =>
        {
            None
        }
        _ => Some(text.into_owned()),
    }
}

impl Settings for PythonSettings {
    type Tool = Tool;
    const TOOLS: &'static [Tool] = &[Tool::Ruff, Tool::Black, Tool::Mypy];
    const NAME: &'static str = "python";

    fn read(tree: &Tree) -> Self {
        let names = [PYPROJECT, RUFF[0], RUFF[1], MYPY[0], MYPY[1], SETUP];
        let mut settings = Self {
            files: BTreeMap::new(),
            extended: Vec::new(),
            outside: Vec::new(),
        };
        for (path, name) in tree.opened(&names) {
            let is_of_root = !path.contains('/');
            if (base(&path) == PYPROJECT || RUFF.contains(&base(&path)) || is_of_root)
                && let Ok(text) = std::fs::read(tree.root.join(&name))
            {
                settings.files.insert(path, File { name, text });
            }
        }
        settings.follow(tree);
        settings
    }

    fn files(&self) -> &BTreeMap<String, File> {
        &self.files
    }

    fn is_same(&self, other: &Self, tool: Tool) -> bool {
        self.said_to(tool) == other.said_to(tool)
    }

    fn may_differ(&self, tool: Tool, one: &str, other: &str) -> bool {
        match tool {
            // Its settings name files, so moving one is enough.
            Tool::Ruff => [one, other]
                .iter()
                .any(|file| self.nearest(tool, file).is_some()),
            Tool::Black => self.nearest(tool, one) != self.nearest(tool, other),
            // A module at its old place is another one to each file that imports it, so nothing
            // could be told from the change with that one moved back.
            Tool::Mypy => false,
        }
    }
}

impl PythonSettings {
    /// Adds the files that ruff's settings name under `extend`, and those that these name.
    fn follow(&mut self, tree: &Tree) {
        let is_ruffs = |path: &&String| base(path) == PYPROJECT || RUFF.contains(&base(path));
        let mut left: Vec<String> = self.files.keys().filter(is_ruffs).cloned().collect();
        while let Some(path) = left.pop() {
            let Some(extends) = self.ruff(&path).and_then(|ruff| {
                let extends = ruff.get("extend").and_then(Value::as_str);
                extends.map(String::from)
            }) else {
                continue;
            };
            let Some(name) = inside(folder(&path), &extends)
                .and_then(|named| tree.real_name(&tree.root.join(named)))
                .filter(|name| tree.tracked.contains(name))
            else {
                self.outside.push((path, extends));
                continue;
            };
            if self.extended.contains(&name) {
                continue;
            }
            self.extended.push(name.clone());
            if !self.files.contains_key(&name)
                && let Ok(text) = std::fs::read(tree.root.join(&name))
            {
                let file = File {
                    name: name.clone(),
                    text,
                };
                self.files.insert(name.clone(), file);
                left.push(name);
            }
        }
    }

    fn is_ruff_file(&self, path: &str) -> bool {
        base(path) != PYPROJECT
            && (RUFF.contains(&base(path)) || self.extended.iter().any(|one| one == path))
    }

    /// What a file says to ruff.
    fn ruff(&self, path: &str) -> Option<Table> {
        let mut table = table(&String::from_utf8_lossy(&self.files.get(path)?.text)).ok()?;
        if self.is_ruff_file(path) {
            return Some(table);
        }
        match table.remove("tool")? {
            Value::Table(mut tools) => match tools.remove("ruff")? {
                Value::Table(ruff) => Some(ruff),
                _ => None,
            },
            _ => None,
        }
    }

    /// What each file says to one tool, by its path. A file that cannot be read says all it holds.
    fn said_to(&self, tool: Tool) -> BTreeMap<&str, String> {
        let said = self.files.iter().filter_map(|(path, file)| {
            let text = String::from_utf8_lossy(&file.text);
            let said = match tool {
                Tool::Mypy if path.contains('/') => None,
                Tool::Mypy if self.is_ruff_file(path) => None,
                Tool::Mypy => to_mypy(path, &file.text),
                Tool::Ruff if self.is_ruff_file(path) => Some(text.into_owned()),
                _ if base(path) != PYPROJECT => None,
                _ => match table(&text) {
                    Err(_) => Some(text.into_owned()),
                    Ok(table) => {
                        let name = if tool == Tool::Ruff { "ruff" } else { "black" };
                        let own = of_tool(&table, name).map(Table::to_string);
                        let oldest = oldest(&table).map(Value::to_string);
                        let is_silent = own.is_none() && oldest.is_none();
                        (!is_silent).then(|| format!("{own:?} {oldest:?}"))
                    }
                },
            };
            Some((path.as_str(), said?))
        });
        said.collect()
    }

    /// The nearest folder above a file whose settings a tool takes for it.
    fn nearest(&self, tool: Tool, file: &str) -> Option<&str> {
        let speaks: Vec<&str> = self.said_to(tool).keys().map(|path| folder(path)).collect();
        let above = Path::new(file).ancestors().skip(1);
        let mut above = above.filter_map(|above| above.to_str());
        let nearest = above.find(|above| speaks.contains(above))?;
        self.files
            .keys()
            .map(|path| folder(path))
            .find(|f| *f == nearest)
    }

    /// Every setting that may let ruff or Black pass over a layout.
    pub fn looser_formats(&self, tool: Tool) -> Vec<Listed> {
        let (mut looser, name) = match tool {
            Tool::Black => (self.of_black(), "Black"),
            _ => (Vec::new(), "ruff"),
        };
        if tool == Tool::Ruff {
            for (path, file) in &self.files {
                let format = self.ruff(path).and_then(|mut ruff| ruff.remove("format"));
                let quotes = format.as_ref().and_then(|format| format.get("quote-style"));
                if quotes.and_then(Value::as_str) == Some("preserve") {
                    looser.push((
                        file.name.clone(),
                        "format.quote-style = \"preserve\"".into(),
                    ));
                }
            }
        }
        list(looser, name)
    }

    fn of_black(&self) -> Vec<(String, String)> {
        let mut looser = Vec::new();
        for (path, file) in &self.files {
            let table = table(&String::from_utf8_lossy(&file.text));
            let Ok(table) = table.as_ref() else { continue };
            let black = (base(path) == PYPROJECT).then(|| of_tool(table, "black"));
            for (key, value) in black.flatten().into_iter().flatten() {
                let is_looser = match key.replace('_', "-").as_str() {
                    "line-length" => value.as_integer().is_none_or(|n| n > LINE_LENGTH),
                    "skip-string-normalization" | "skip-source-first-line" => {
                        value.as_bool() != Some(false)
                    }
                    _ => false,
                };
                if is_looser {
                    looser.push((file.name.clone(), said(key, value)));
                }
            }
        }
        looser
    }

    /// Every setting that may take a finding of ruff away. dod names each file to ruff, so none
    /// that leaves files out counts.
    pub fn looser_lints(&self) -> Vec<Listed> {
        /// Those that take no finding away, or only bring more.
        const NO_LOOSER: [&str; 36] = [
            "analyze",
            "cache-dir",
            "exclude",
            "extend",
            "extend-exclude",
            "extend-fixable",
            "extend-include",
            "extend-safe-fixes",
            "extend-select",
            "extend-unsafe-fixes",
            "fix",
            "fix-only",
            "fixable",
            "flake8-copyright",
            "flake8-import-conventions",
            "flake8-quotes",
            "flake8-tidy-imports",
            "force-exclude",
            "format",
            "future-annotations",
            "include",
            "indent-width",
            "isort",
            "lint",
            "namespace-packages",
            "output-format",
            "per-file-target-version",
            "preview",
            "required-version",
            "respect-gitignore",
            "show-fixes",
            "src",
            "target-version",
            "typing-extensions",
            "unfixable",
            "unsafe-fixes",
        ];
        let mut looser = Vec::new();
        for (path, File { name, .. }) in &self.files {
            let Some(ruff) = self.ruff(path) else {
                continue;
            };
            let lint = ruff.get("lint").and_then(Value::as_table);
            // Older releases read what is under `lint` at the top too.
            for (key, value) in ruff.iter().chain(lint.into_iter().flatten()) {
                let is_looser = match key.as_str() {
                    "line-length" => value.as_integer().is_none_or(|n| n > LINE_LENGTH),
                    "select" => {
                        let all = value.as_array().into_iter().flatten();
                        !all.into_iter().any(|one| one.as_str() == Some("ALL"))
                    }
                    key => !NO_LOOSER.contains(&key),
                };
                if is_looser {
                    looser.push((name.clone(), said(key, value)));
                }
            }
        }
        let mut listed_here = list(looser, "ruff");
        listed_here.extend(self.outside.iter().map(|(path, extends)| {
            listed(format!(
                "{path} extends {extends}, which the project does not track, so another computer may \
                 judge by other settings"
            ))
        }));
        listed_here
    }

    /// Every setting that may take an error of mypy away.
    pub fn looser_types(&self) -> Vec<Listed> {
        let mut looser = Vec::new();
        for name in MYPY.iter().chain(&[PYPROJECT, SETUP]) {
            let Some(file) = self.files.get(*name) else {
                continue;
            };
            let text = String::from_utf8_lossy(&file.text);
            let settings = of_mypy(name, &text);
            if settings.is_empty() {
                continue;
            }
            for (modules, key, value) in settings {
                if is_looser_type(&key, &value) {
                    let of = modules.map_or(String::new(), |modules| format!(" for {modules}"));
                    looser.push((file.name.clone(), format!("{key} = {value}{of}")));
                }
            }
            // mypy reads no other file.
            break;
        }
        list(looser, "mypy")
    }
}

fn list(looser: Vec<(String, String)>, tool: &str) -> Vec<Listed> {
    let looser = looser.into_iter();
    looser
        .map(|(name, said)| {
            listed(format!(
                "{name} sets {said}, which may be looser than {tool}'s own"
            ))
        })
        .collect()
}

/// A setting on one line.
fn said(key: &str, value: &Value) -> String {
    let value = value.to_string();
    let words: Vec<&str> = value.split_whitespace().collect();
    format!("{key} = {}", words.join(" "))
}

/// The name from the root of a file that a settings file in `folder` names, or `None` when it lies
/// outside of the project.
fn inside(folder: &str, named: &str) -> Option<PathBuf> {
    let mut path = PathBuf::new();
    for part in Path::new(folder).join(named).components() {
        match part {
            Component::Normal(name) => path.push(name),
            Component::CurDir => {}
            Component::ParentDir if path.pop() => {}
            _ => return None,
        }
    }
    Some(path)
}

/// The modules that a setting is for, its name and its value.
type OfMypy = (Option<String>, String, String);

fn of_mypy(name: &str, text: &str) -> Vec<OfMypy> {
    match name {
        PYPROJECT => table(text).ok().as_ref().map(in_toml).unwrap_or_default(),
        _ => in_ini(text),
    }
}

fn is_off(value: &str) -> bool {
    ["false", "no", "off", "0"].contains(&value.to_lowercase().as_str())
}

fn in_toml(table: &Table) -> Vec<OfMypy> {
    let Some(mypy) = of_tool(table, "mypy") else {
        return Vec::new();
    };
    let plain = |value: &Value| match value {
        Value::String(text) => text.clone(),
        value => value.to_string(),
    };
    let mut settings = Vec::new();
    for (key, value) in mypy {
        if key != "overrides" {
            settings.push((None, key.clone(), plain(value)));
        }
    }
    let overrides = mypy.get("overrides").and_then(Value::as_array);
    for one in overrides.into_iter().flatten().filter_map(Value::as_table) {
        let modules = match one.get("module") {
            Some(Value::Array(modules)) => {
                let modules: Vec<String> = modules.iter().map(plain).collect();
                modules.join(", ")
            }
            module => module.map(plain).unwrap_or_default(),
        };
        let own = one.iter().filter(|(key, _)| *key != "module");
        settings.extend(own.map(|(key, value)| (Some(modules.clone()), key.clone(), plain(value))));
    }
    settings
}

fn in_ini(text: &str) -> Vec<OfMypy> {
    let mut settings: Vec<OfMypy> = Vec::new();
    // `None` in a section that is not mypy's.
    let mut section: Option<Option<String>> = None;
    for line in text.lines() {
        let is_more = line.starts_with([' ', '\t']);
        let line = line.trim();
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        let title = line
            .strip_prefix('[')
            .and_then(|line| line.split(']').next());
        if let Some(title) = title.filter(|_| !is_more) {
            section = match title.strip_prefix("mypy") {
                Some("") => Some(None),
                Some(modules) => modules.strip_prefix('-').map(|m| Some(m.into())),
                None => None,
            };
            continue;
        }
        let Some(modules) = &section else { continue };
        if let (true, Some((.., value))) = (is_more, settings.last_mut()) {
            *value = format!("{value} {line}").trim_start().into();
        } else if let Some((key, value)) = line.split_once(['=', ':']) {
            settings.push((modules.clone(), key.trim().into(), value.trim().into()));
        }
    }
    settings
}

/// Whether a setting of mypy may let an error through that mypy's own would name.
pub fn is_looser_type(key: &str, value: &str) -> bool {
    /// Those that say where the code is, or how to print.
    const NO_LOOSER: [&str; 31] = [
        "cache_dir",
        "cache_fine_grained",
        "color_output",
        "custom_typeshed_dir",
        "enable_error_code",
        "error_summary",
        "exclude",
        "exclude_gitignore",
        "explicit_package_bases",
        "files",
        "hide_error_codes",
        "incremental",
        "install_types",
        "modules",
        "mypy_path",
        "namespace_packages",
        "non_interactive",
        "output",
        "packages",
        "plugins",
        "pretty",
        "python_executable",
        "python_version",
        "scripts_are_modules",
        "show_absolute_path",
        "show_column_numbers",
        "show_error_code_links",
        "show_error_codes",
        "show_error_context",
        "show_traceback",
        "sqlite_cache",
    ];
    /// Those that bring errors when they are on, by the start of the name.
    const STRICTER: [&str; 8] = [
        "check_untyped_defs",
        "disallow_",
        "extra_checks",
        "local_partial_types",
        "no_implicit_",
        "strict",
        "verbosity",
        "warn_",
    ];
    if STRICTER.iter().any(|start| key.starts_with(start)) {
        return is_off(value);
    }
    !NO_LOOSER.contains(&key)
}
