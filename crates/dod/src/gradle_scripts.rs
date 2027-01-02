//! What a project's Gradle scripts and version catalog say, as far as their text alone tells it. A
//! script is a program, so a value that it computes is none.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use toml::{Table, Value};

use crate::java_settings::folder;
use crate::settings::within;
use crate::toml_text::table;

const CATALOG: &str = "gradle/libs.versions.toml";

pub fn is_script(name: &str) -> bool {
    name.ends_with(".gradle") || name.ends_with(".gradle.kts")
}

/// A lock that Gradle writes, which names each package of a project or of its scripts.
fn is_lock(name: &str) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name);
    ["gradle.lockfile", "buildscript-gradle.lockfile"].contains(&file)
}

/// A file that a build is set up with.
pub fn is_of_build(name: &str) -> bool {
    is_script(name)
        || is_lock(name)
        || name.ends_with(".versions.toml")
        || name.ends_with("gradle/verification-metadata.xml")
        || name.ends_with("gradle.properties")
        // Each file there has the name of a plugin that the build makes itself.
        || name.contains("META-INF/gradle-plugins/")
}

/// One part of a script's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    /// A name, with the dots between its parts.
    Name(String),
    /// What stands between quotes.
    Text(String),
    Sign(char),
    Line,
}

pub struct Scripts {
    scripts: BTreeMap<String, Vec<Word>>,
    locks: BTreeMap<String, String>,
    catalog: Table,
}

impl Scripts {
    pub fn read(root: &Path, tracked: &[String]) -> Result<Self, String> {
        let read = |name: &String| {
            std::fs::read_to_string(root.join(name))
                .map_err(|why| format!("{name} cannot be read: {why}"))
        };
        let mut all = Self {
            scripts: BTreeMap::new(),
            locks: BTreeMap::new(),
            catalog: Table::new(),
        };
        for name in tracked {
            if is_script(name) {
                all.scripts.insert(name.clone(), words(&read(name)?));
            } else if is_lock(name) {
                all.locks.insert(name.clone(), read(name)?);
            } else if name == CATALOG {
                let catalog = table(&read(name)?);
                all.catalog = catalog.map_err(|why| format!("{name} cannot be read: {why}"))?;
            }
        }
        Ok(all)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &[Word])> {
        let scripts = self.scripts.iter();
        scripts.map(|(name, words)| (name.as_str(), words.as_slice()))
    }

    /// Each name that a settings script with an `includeBuild` holds, from the root: one of them is the
    /// folder of that build.
    pub fn included(&self) -> BTreeSet<String> {
        let is_one =
            |word: &Word| matches!(word, Word::Name(name) if name.ends_with("includeBuild"));
        let scripts = self.iter().filter(|(name, words)| {
            let file = name.rsplit('/').next().unwrap_or(name);
            file.starts_with("settings.gradle") && words.iter().any(is_one)
        });
        let named = scripts.flat_map(|(script, words)| {
            words.iter().filter_map(move |word| match word {
                Word::Text(text) => Some(within(folder(script), text)),
                _ => None,
            })
        });
        named.filter(|name| !name.is_empty()).collect()
    }

    /// Each exact version that a file gives a plugin, by its name and by the library that holds it.
    pub fn plugin(&self, id: &str, library: &str) -> Vec<(String, String)> {
        let mut pins = Vec::new();
        for (name, text) in &self.locks {
            let line = |line: &str| {
                let version = line.trim().strip_prefix(library)?.strip_prefix(':')?;
                Some(version.split('=').next()?.to_string())
            };
            pins.extend(text.lines().filter_map(line).map(|pin| (name.clone(), pin)));
        }
        let of_catalog = self.of_catalog(id, library).into_iter();
        pins.extend(of_catalog.map(|pin| (CATALOG.to_string(), pin)));
        for (name, words) in &self.scripts {
            let pinned = plugin_in(words, id, library).into_iter();
            pins.extend(pinned.map(|pin| (name.clone(), pin)));
        }
        pins.retain(|(_, pin)| is_exact(pin));
        pins
    }

    /// The names of the plugins that a script or the catalog gives.
    pub fn plugin_ids(&self) -> Vec<String> {
        let plugins = self.catalog.get("plugins").and_then(Value::as_table);
        let of_catalog = plugins.into_iter().flat_map(Table::values);
        let of_catalog = of_catalog.filter_map(|entry| match entry.get("id") {
            Some(id) => id.as_str(),
            None => entry.as_str()?.split(':').next(),
        });
        let mut ids: Vec<String> = of_catalog.map(String::from).collect();
        for words in self.scripts.values() {
            for (at, word) in words.iter().enumerate() {
                let Word::Text(id) = word else {
                    continue;
                };
                // `id("...")`, `id '...'` and `apply plugin: '...'`
                let mut before = words[..at].iter().rev();
                let before = before.find(|word| !matches!(word, Word::Sign('(' | ':' | '=')));
                if let Some(Word::Name(name)) = before
                    && ["id", "plugin"].contains(&name.as_str())
                {
                    ids.push(id.clone());
                }
            }
        }
        ids
    }

    fn of_catalog(&self, id: &str, library: &str) -> Vec<String> {
        let entries = |table: &str| {
            let table = self.catalog.get(table).and_then(Value::as_table);
            table.into_iter().flat_map(Table::values)
        };
        let plain = |entry: &Value, name: &str| {
            let text = entry.as_str()?.strip_prefix(name)?.strip_prefix(':')?;
            Some(text.to_string())
        };
        let full = |entry: &Value| match entry.get("version")? {
            Value::String(version) => Some(version.clone()),
            version => self.version(version.get("ref")?.as_str()?),
        };
        let plugins = entries("plugins").filter_map(|entry| {
            let is_it = entry.get("id").and_then(Value::as_str) == Some(id);
            plain(entry, id).or_else(|| is_it.then(|| full(entry)).flatten())
        });
        let libraries = entries("libraries").filter_map(|entry| {
            let field = |name: &str| entry.get(name).and_then(Value::as_str);
            let is_it = field("module") == Some(library)
                || field("group").zip(field("name")) == library.split_once(':');
            plain(entry, library).or_else(|| is_it.then(|| full(entry)).flatten())
        });
        plugins.chain(libraries).collect()
    }

    /// A version by the name that the catalog gives it. A script writes a dot where the name there
    /// may have a dash.
    fn version(&self, name: &str) -> Option<String> {
        let plain = |name: &str| name.replace(['-', '_'], ".");
        let versions = self.catalog.get("versions")?.as_table()?;
        let (_, version) = versions.iter().find(|(key, _)| plain(key) == plain(name))?;
        version.as_str().map(String::from)
    }

    /// The version that a call is given, such as `googleJavaFormat("1.28.0")`, or the words that no
    /// file says the value of. `at` is the place behind the name of the call.
    pub fn given(&self, words: &[Word], at: usize) -> Option<Result<String, String>> {
        let inner = match words.get(at)? {
            Word::Sign('(') => at + 1,
            // Groovy takes a call with no brackets.
            Word::Text(_) => at,
            _ => return None,
        };
        Some(match words.get(inner) {
            Some(Word::Text(version)) if is_exact(version) => Ok(version.clone()),
            Some(Word::Text(version)) => Err(format!("\"{version}\"")),
            Some(Word::Name(name)) => {
                let key = name.strip_prefix("libs.versions.");
                let key = key.map(|key| key.strip_suffix(".get").unwrap_or(key));
                let version = key.and_then(|key| self.version(key));
                version
                    .filter(|version| is_exact(version))
                    .ok_or_else(|| name.clone())
            }
            _ => Err("no version".into()),
        })
    }
}

/// The versions behind `id("...") version "..."`, and in `"group:name:version"`.
fn plugin_in(words: &[Word], id: &str, library: &str) -> Vec<String> {
    let mut pins = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let Word::Text(text) = word else {
            continue;
        };
        if let Some(version) = text
            .strip_prefix(library)
            .and_then(|rest| rest.strip_prefix(':'))
        {
            pins.push(version.into());
        }
        if text == id {
            let mut next = words[at + 1..].iter();
            let mut next = next.by_ref().skip_while(|word| **word == Word::Sign(')'));
            if next.next() == Some(&Word::Name("version".into()))
                && let Some(Word::Text(version)) = next.find(|word| **word != Word::Sign('('))
            {
                pins.push(version.clone());
            }
        }
    }
    pins
}

/// Whether a version names one release. A range holds a sign that no release has, a snapshot is
/// built anew under its name, and Maven takes `LATEST` and `RELEASE` for whatever is newest.
pub fn is_exact(version: &str) -> bool {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "._-".contains(letter);
    version.starts_with(|first: char| first.is_ascii_digit())
        && version.chars().all(is_plain)
        && !version.to_ascii_uppercase().ends_with("SNAPSHOT")
}

/// The parts of a block such as `java { ... }`. `at` is the place of its bracket.
pub fn block(words: &[Word], at: usize) -> &[Word] {
    let mut depth = 0_usize;
    for (length, word) in words[at..].iter().enumerate() {
        match word {
            Word::Sign('{') => depth += 1,
            Word::Sign('}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return &words[at + 1..at + length];
                }
            }
            _ => {}
        }
    }
    &words[at + 1..]
}

/// The place of the bracket that opens a block behind a name.
pub fn opens(words: &[Word], at: usize) -> Option<usize> {
    let behind = words[at + 1..].iter();
    let skipped = behind.take_while(|word| {
        matches!(word, Word::Sign('>' | ')' | ':' | ',') | Word::Line)
            || matches!(word, Word::Name(name) if name == ".class" || name == "class.java")
    });
    let opens = at + 1 + skipped.count();
    (words.get(opens) == Some(&Word::Sign('{'))).then_some(opens)
}

/// Takes a script apart. Comments are no part of it.
pub fn words(text: &str) -> Vec<Word> {
    let letters: Vec<char> = text.chars().collect();
    let mut words = Vec::new();
    let mut at = 0;
    while let Some(letter) = letters.get(at).copied() {
        let next = letters.get(at + 1).copied();
        match (letter, next) {
            ('/', Some('/')) => {
                at = until(&letters, at, &['\n']);
            }
            ('/', Some('*')) => {
                at = until(&letters, at + 2, &['*', '/']) + 2;
            }
            ('"' | '\'', _) => {
                let (text, end) = quoted(&letters, at, letter);
                words.push(Word::Text(text));
                at = end;
            }
            ('\n', _) => {
                words.push(Word::Line);
                at += 1;
            }
            _ if is_of_name(letter) => {
                let length = letters[at..].iter().take_while(|one| is_of_name(**one));
                let end = at + length.count();
                words.push(Word::Name(letters[at..end].iter().collect()));
                at = end;
            }
            _ => {
                if !letter.is_whitespace() {
                    words.push(Word::Sign(letter));
                }
                at += 1;
            }
        }
    }
    words
}

fn is_of_name(letter: char) -> bool {
    letter.is_alphanumeric() || "_.$".contains(letter)
}

fn until(letters: &[char], from: usize, end: &[char]) -> usize {
    let rest = letters.get(from..).unwrap_or_default();
    let length = rest.windows(end.len()).position(|part| part == end);
    length.map_or(letters.len(), |length| from + length)
}

/// What stands in quotes, one or three, and the place behind them.
fn quoted(letters: &[char], at: usize, quote: char) -> (String, usize) {
    let three = [quote; 3];
    if letters[at..].starts_with(&three) {
        let end = until(letters, at + 3, &three);
        return (letters[at + 3..end].iter().collect(), end + 3);
    }
    let mut text = String::new();
    let mut at = at + 1;
    while let Some(letter) = letters.get(at).copied() {
        match letter {
            '\\' => {
                text.extend(letters.get(at + 1));
                at += 2;
            }
            '\n' => break,
            _ if letter == quote => return (text, at + 1),
            _ => {
                text.push(letter);
                at += 1;
            }
        }
    }
    (text, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sides::Folder;

    const CATALOG_TEXT: &str = r#"
[versions]
spotless-plugin = "8.12.0"

[plugins]
short = "com.diffplug.spotless:8.1.0"
named = { id = "com.diffplug.spotless", version.ref = "spotless-plugin" }
other = { id = "org.example.other", version = "1.0" }

[libraries]
short = "com.diffplug.spotless:spotless-plugin-gradle:8.2.0"
module = { module = "com.diffplug.spotless:spotless-plugin-gradle", version = "8.3.0" }
parts = { group = "com.diffplug.spotless", name = "spotless-plugin-gradle", version = "8.4.0" }
"#;

    fn read(files: &[(&str, &str)]) -> Scripts {
        let folder = Folder::new().unwrap();
        for (name, text) in files {
            let path = folder.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let names: Vec<String> = files.iter().map(|(name, _)| name.to_string()).collect();
        Scripts::read(&folder.0, &names).unwrap()
    }

    #[test]
    fn a_version_of_a_plugin_is_read_from_a_lock_a_catalog_and_a_script() {
        let scripts = read(&[
            (
                "buildscript-gradle.lockfile",
                "com.diffplug.spotless:spotless-plugin-gradle:8.5.0=classpath\n",
            ),
            (CATALOG, CATALOG_TEXT),
            (
                "build.gradle",
                "plugins { id(\"com.diffplug.spotless\") version \"8.6.0\" }\n\
                 classpath 'com.diffplug.spotless:spotless-plugin-gradle:8.7.0'\n\
                 classpath 'com.diffplug.spotless:spotless-plugin-gradle:8.+'\n",
            ),
        ]);
        let pins = scripts.plugin(
            "com.diffplug.spotless",
            "com.diffplug.spotless:spotless-plugin-gradle",
        );
        let mut versions: Vec<&str> = pins.iter().map(|(_, pin)| pin.as_str()).collect();
        versions.sort_unstable();
        let all = [
            "8.1.0", "8.12.0", "8.2.0", "8.3.0", "8.4.0", "8.5.0", "8.6.0", "8.7.0",
        ];
        assert_eq!(versions, all);
    }

    #[test]
    fn the_plugins_and_the_included_builds_that_files_name_are_listed() {
        let scripts = read(&[
            (CATALOG, CATALOG_TEXT),
            (
                "tools/settings.gradle.kts",
                "pluginManagement { includeBuild(\"logic\") }\n",
            ),
            (
                "app/build.gradle",
                "apply plugin: 'org.example.applied'\nid 'org.example.short'\n",
            ),
        ]);
        let ids = scripts.plugin_ids();
        for id in [
            "com.diffplug.spotless",
            "org.example.other",
            "org.example.applied",
            "org.example.short",
        ] {
            assert!(ids.iter().any(|one| one == id), "{id} in {ids:?}");
        }
        assert_eq!(scripts.included(), BTreeSet::from(["tools/logic".into()]));
    }

    #[test]
    fn the_version_that_a_call_is_given_counts_only_where_a_file_says_it() {
        let scripts = read(&[(CATALOG, CATALOG_TEXT)]);
        let given = |call: &str| scripts.given(&words(call), 1);
        let version = |said: &str| Some(Ok(said.to_string()));
        assert_eq!(given("format(\"1.28.0\")"), version("1.28.0"));
        assert_eq!(given("format '1.28.0'"), version("1.28.0"));
        assert_eq!(
            given("format(libs.versions.spotless.plugin.get())"),
            version("8.12.0")
        );
        assert_eq!(given("format(\"1.+\")"), Some(Err("\"1.+\"".into())));
        assert_eq!(given("format(computed)"), Some(Err("computed".into())));
        assert_eq!(given("format()"), Some(Err("no version".into())));
        assert_eq!(given("format { }"), None);
    }
}
