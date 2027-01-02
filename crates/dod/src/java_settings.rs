//! What a project's own files say to Spotless and to PMD, on each side: the files of Maven or of
//! Gradle, the rule sets of PMD, and the files that a setup of Spotless names.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

use crate::gradle_scripts::{Scripts, Word, block, is_of_build, opens};
use crate::maven_poms::{Element, Poms, is_pom, without};
use crate::report::Listed;
use crate::settings::{listed, within};
use crate::sides::{Tree, put};
use crate::spotless_setup;
use crate::under_main::{File, Settings};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Spotless,
    Pmd,
}

/// PMD's own set for a project that names none.
pub const QUICKSTART: &str = "rulesets/java/quickstart.xml";
/// The other files of PMD that its quickstart set reads, and that a rule set mostly names.
const CATEGORIES: [&str; 8] = [
    "bestpractices",
    "codestyle",
    "design",
    "documentation",
    "errorprone",
    "multithreading",
    "performance",
    "security",
];
const PMD_PLUGIN: &str = "maven-pmd-plugin";
pub const COMPILER_PLUGIN: &str = "maven-compiler-plugin";

pub struct JavaSettings {
    files: BTreeMap<String, File>,
    pub poms: Result<Poms, String>,
    pub scripts: Result<Scripts, String>,
    /// Every tracked file, which says what a path in a setup may lead to.
    tracked: HashSet<String>,
    root: PathBuf,
    /// The files that the build is made of, and those that one of them names.
    of_build: BTreeSet<String>,
    /// The tracked files that PMD may take a rule from.
    of_pmd: BTreeSet<String>,
    /// Why dod cannot tell all that PMD reads for a rule set, by the name that a build gives it.
    unfollowed: BTreeMap<String, String>,
    sealed: Vec<(Tool, String)>,
}

/// Takes what would keep a tool from a file without a word of it out of a copy, and says what it was.
pub fn seal(tree: &Tree) -> Result<Vec<(Tool, String)>, String> {
    let mut sealed = Vec::new();
    if !tree.tracked.iter().any(|name| name.ends_with(".java")) {
        return Ok(sealed);
    }
    for name in tree.tracked.iter().filter(|name| name.ends_with(".xml")) {
        // One that is no UTF-8 stays, and its tool reads it or says why not.
        let Ok(mut text) = std::fs::read_to_string(tree.root.join(name)) else {
            continue;
        };
        let (tool, found) = match is_pom(name) {
            true => {
                // Maven takes these before what it is given for the same setting on its command line.
                let compiled = without(&text, |node| {
                    let name = node.tag_name().name();
                    ["failOnError", "skip", "skipMain"].contains(&name)
                        && is_of_plugin(node, COMPILER_PLUGIN)
                });
                if let Some((without, _)) = compiled {
                    put(&tree.root, name, &without)?;
                    text = without;
                }
                let is_passed_over = |node: &Node| match node.tag_name().name() {
                    "ratchetFrom" => true,
                    // Without the index that it keeps, Spotless does not tell which files it read.
                    "upToDateChecking" | "skip" => is_of_plugin(node, spotless_setup::PLUGIN),
                    _ => false,
                };
                (Tool::Spotless, without(&text, is_passed_over))
            }
            false if is_rule_set(&text) => (
                Tool::Pmd,
                without(&text, |node| node.has_tag_name_of("exclude-pattern")),
            ),
            false => continue,
        };
        let Some((text, said)) = found else {
            continue;
        };
        put(&tree.root, name, text)?;
        let what = match tool {
            Tool::Spotless => "has Spotless pass over files",
            Tool::Pmd => "has PMD pass over files",
        };
        sealed.extend(said.into_iter().map(|said| {
            let said = match said.is_empty() {
                true => String::new(),
                false => format!(" by \"{said}\""),
            };
            (
                tool,
                format!("{name} {what}{said}, which dod does not follow"),
            )
        }));
    }
    Ok(sealed)
}

fn is_of_plugin(node: &Node, plugin: &str) -> bool {
    node.ancestors().any(|above| {
        let mut children = above.children();
        let id = children.find(|one| one.has_tag_name_of("artifactId"));
        id.and_then(|id| id.text()).map(str::trim) == Some(plugin)
    })
}

/// A name with no regard to its namespace, which a rule set and a pom each have one of.
trait Named {
    fn has_tag_name_of(&self, name: &str) -> bool;
}

impl Named for Node<'_, '_> {
    fn has_tag_name_of(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}

/// What Maven is started with in a project.
const MVN: &str = ".mvn";
/// The code that Gradle builds first, for its scripts to use.
const BUILD_SRC: &str = "buildSrc";

/// The files that a build is made of. A tool opens a folder by its name, also where that is a link, so
/// what stands behind one has its name through the link here.
fn files_of_build(tree: &Tree, scripts: &Result<Scripts, String>) -> BTreeSet<String> {
    let is_set_up = |name: &str| is_pom(name) || is_of_build(name);
    let own = tree.tracked.iter().filter(|name| is_set_up(name));
    let mut files: BTreeSet<String> = own.cloned().collect();
    let mut folders = scripts
        .as_ref()
        .map_or_else(|_| BTreeSet::new(), Scripts::included);
    folders.extend([MVN.to_string(), BUILD_SRC.to_string()]);
    for folder in folders {
        let place = tree.root.join(&folder);
        let Some(real) = tree.real_name(&place).filter(|_| place.is_dir()) else {
            continue;
        };
        for name in &tree.tracked {
            let Ok(rest) = Path::new(name).strip_prefix(&real) else {
                continue;
            };
            let is_code = [".kt", ".kts", ".groovy"]
                .iter()
                .any(|end| name.ends_with(end));
            // Java code is what the change is judged for, and no setting.
            if is_set_up(name) || is_code || folder == MVN && !name.ends_with(".java") {
                files.insert(format!("{folder}/{}", rest.to_string_lossy()));
            }
        }
    }
    files
}

fn is_rule_set(text: &str) -> bool {
    text.contains("<ruleset")
}

/// The names of files in the text of a build: whole ones, and the start or the end of one whose rest the
/// build computes, as in `${team}-format.xml` or `team + "-format.xml"`.
#[derive(Default)]
struct Names<'t> {
    whole: HashSet<&'t str>,
    starts: HashSet<&'t str>,
    ends: HashSet<&'t str>,
}

impl<'t> Names<'t> {
    fn of(texts: impl Iterator<Item = &'t str>) -> Self {
        let ends_a_name = |c: char| "\"'`<>=:;,&()[]{}/\\\n\r".contains(c);
        let mut names = Self::default();
        for text in texts {
            for part in text.split(ends_a_name) {
                // A name may hold a space, and a space may end one.
                names.add(part.trim());
                part.split_whitespace().for_each(|word| names.add(word));
            }
            let behind = text.split('}').skip(1);
            let behind = behind.filter_map(|text| text.split(ends_a_name).next());
            names.ends.extend(behind);
        }
        names.ends.remove("");
        // A start such as "." or "-" alone says nothing of a name.
        names
            .starts
            .retain(|start| start.contains(char::is_alphanumeric));
        names
    }

    fn add(&mut self, word: &'t str) {
        let is_sign = |letter: char| !letter.is_alphanumeric();
        self.whole.insert(word);
        if word.contains('.') || word.starts_with(is_sign) {
            self.ends.insert(word);
        }
        if word.ends_with(['-', '_']) {
            self.starts.insert(word);
        }
        // `$team-format.xml`, and the `format-$` that the bracket of `format-${team}` leaves.
        if let Some((start, rest)) = word.split_once('$') {
            self.starts.insert(start);
            let signs = rest.match_indices(is_sign);
            self.ends.extend(signs.map(|(at, _)| &rest[at..]));
        }
    }

    fn hold(&self, file: &str) -> bool {
        let mut cuts = file.char_indices().map(|(at, _)| file.split_at(at));
        self.whole.contains(file)
            || cuts.any(|(start, end)| self.starts.contains(start) || self.ends.contains(end))
    }
}

impl Settings for JavaSettings {
    type Tool = Tool;
    const TOOLS: &'static [Tool] = &[Tool::Spotless, Tool::Pmd];
    const NAME: &'static str = "java";

    fn read(tree: &Tree) -> Self {
        let read = |name: &String| std::fs::read(tree.root.join(name)).ok();
        let mut files = BTreeMap::new();
        let scripts = Scripts::read(&tree.root, &tree.tracked);
        let of_build = files_of_build(tree, &scripts);
        let names: BTreeSet<&String> = tree.tracked.iter().chain(&of_build).collect();
        for name in names {
            let is_set_up = of_build.contains(name);
            let text = match is_set_up || name.ends_with(".xml") {
                true => read(name),
                false => None,
            };
            let text = text.filter(|text| is_set_up || is_rule_set(&String::from_utf8_lossy(text)));
            if let Some(text) = text {
                let name = name.clone();
                files.insert(name.clone(), File { name, text });
            }
        }
        let mut settings = Self {
            files,
            poms: Poms::read(&tree.root, &tree.tracked),
            scripts,
            tracked: tree.tracked.iter().cloned().collect(),
            root: tree.root.clone(),
            of_build,
            of_pmd: BTreeSet::new(),
            unfollowed: BTreeMap::new(),
            sealed: Vec::new(),
        };
        settings.follow_rule_sets();
        let mut new = settings.of_build.clone();
        while !new.is_empty() {
            new = &settings.named_by(&new) - &settings.of_build;
            settings.add(&new);
            settings.of_build.extend(new.iter().cloned());
            // `follow_rule_sets` reads what such a file names, and it gives nothing to Spotless.
            new.retain(|name| !settings.is_for_pmd_alone(name));
        }
        settings.add(&settings.of_pmd.clone());
        settings
    }

    fn files(&self) -> &BTreeMap<String, File> {
        &self.files
    }

    fn is_same(&self, other: &Self, tool: Tool) -> bool {
        let is_same = |names: BTreeSet<String>| {
            let text = |side: &Self, name: &String| side.files.get(name).map(|f| f.text.clone());
            names
                .iter()
                .all(|name| text(self, name) == text(other, name))
        };
        match tool {
            // A setup may take a value from any file of the build, so each counts as a whole.
            Tool::Spotless => is_same(&self.of_build | &other.of_build),
            Tool::Pmd => {
                let (own, others) = (self.all_rule_sets(), other.all_rule_sets());
                own == others
                    && self.unfollowed == other.unfollowed
                    && is_same(&self.of_pmd | &other.of_pmd)
            }
        }
    }

    fn may_differ(&self, tool: Tool, one: &str, other: &str) -> bool {
        match tool {
            Tool::Spotless => spotless_setup::may_differ(self, one, other),
            Tool::Pmd => self.rule_sets(one) != self.rule_sets(other),
        }
    }
}

impl JavaSettings {
    /// `sealed` is what `seal` took out of this side's copy.
    pub fn with_sealed(&mut self, sealed: &[(Tool, String)]) {
        self.sealed = sealed.to_vec();
    }

    pub fn sealed(&self, tool: Tool) -> Vec<Listed> {
        let own = self.sealed.iter().filter(|(of, _)| *of == tool);
        own.map(|(_, saw)| listed(saw.clone())).collect()
    }

    fn add(&mut self, names: &BTreeSet<String>) {
        for name in names {
            if let Ok(text) = std::fs::read(self.root.join(name)) {
                let name = name.clone();
                self.files.insert(name.clone(), File { name, text });
            }
        }
    }

    /// Whether a file is a rule set of PMD. One that only speaks of rule sets, as a pom may, is none.
    fn is_for_pmd_alone(&self, name: &str) -> bool {
        let text = self.files.get(name).map(|file| &file.text);
        let text = text.and_then(|text| std::str::from_utf8(text).ok());
        text.and_then(|text| Document::parse(text).ok())
            .is_some_and(|read| read.root_element().has_tag_name_of("ruleset"))
    }

    /// The tracked files whose name one of these files holds, such as `${rootDir}/config/eclipse.xml`.
    /// The folder before it may be a value that only the build knows. Any file of a build can give a
    /// value to its setup of Spotless, and so can any file that one of them names.
    fn named_by(&self, files: &BTreeSet<String>) -> BTreeSet<String> {
        let texts = files.iter().filter_map(|name| self.files.get(name));
        let texts: Vec<_> = texts
            .map(|file| String::from_utf8_lossy(&file.text))
            .collect();
        let names = Names::of(texts.iter().map(AsRef::as_ref));
        let tracked = self.tracked.iter().filter(|path| !path.ends_with(".java"));
        let is_named = |path: &&String| names.hold(path.rsplit('/').next().unwrap_or(path));
        tracked.filter(is_named).cloned().collect()
    }

    fn modules(&self) -> impl Iterator<Item = &str> {
        let poms = self.poms.iter().flat_map(Poms::names);
        let scripts = self.scripts.iter().flat_map(Scripts::iter);
        poms.chain(scripts.map(|(name, _)| name))
    }

    /// The rule sets of each module, by what sets the module up.
    fn all_rule_sets(&self) -> BTreeMap<String, Result<Vec<String>, String>> {
        self.modules()
            .map(|name| (name.to_string(), self.rule_sets(name)))
            .collect()
    }

    /// The rule sets that PMD takes for a file, each as PMD takes it from the root.
    pub fn rule_sets(&self, file: &str) -> Result<Vec<String>, String> {
        let sets = self.named_rule_sets(file)?;
        match sets.iter().find_map(|set| self.unfollowed.get(set)) {
            Some(why) => Err(why.clone()),
            None => Ok(sets),
        }
    }

    /// Finds every file that PMD may take a rule from: what a build names, what such a file names in
    /// turn, and what stands where PMD looks before it opens a file of its own.
    fn follow_rule_sets(&mut self) {
        let under = |name: &&String| {
            let is_one = ["category/", "rulesets/"]
                .iter()
                .any(|start| name.starts_with(start));
            is_one && !name.ends_with(".java")
        };
        let mut of_pmd: BTreeSet<String> = self.tracked.iter().filter(under).cloned().collect();
        // What a build says is the same for each file of a folder.
        let java = self.tracked.iter().filter(|name| name.ends_with(".java"));
        let by_folder: BTreeMap<&str, &String> = java.map(|name| (folder(name), name)).collect();
        let files = by_folder.into_values().map(String::as_str);
        let sets: BTreeSet<String> = files
            .chain(self.modules())
            .filter_map(|name| self.named_rule_sets(name).ok())
            .flatten()
            .chain([QUICKSTART.into()])
            .collect();
        let mut unfollowed = BTreeMap::new();
        for set in sets {
            if let Err(why) = self.follow(&set, &mut of_pmd) {
                unfollowed.insert(set, why);
            }
        }
        (self.of_pmd, self.unfollowed) = (of_pmd, unfollowed);
    }

    fn follow(&self, set: &str, of_pmd: &mut BTreeSet<String>) -> Result<(), String> {
        let mut left = vec![set.to_string()];
        for path in files_of_pmd() {
            left.extend(self.own_file(&path, &path, &[""])?);
        }
        let mut seen = HashSet::new();
        while let Some(name) = left.pop() {
            if !self.tracked.contains(&name) || !seen.insert(name.clone()) {
                continue;
            }
            of_pmd.insert(name.clone());
            let text = std::fs::read_to_string(self.root.join(&name))
                .map_err(|why| format!("{name} cannot be read as a rule set of PMD: {why}"))?;
            let read = Document::parse(&text)
                .map_err(|why| format!("{name} cannot be read as a rule set of PMD: {why}"))?;
            for node in read.descendants() {
                // `seal` knows a rule set by its name and its first element, and PMD by neither.
                if node.has_tag_name_of("exclude-pattern") {
                    return Err(format!(
                        "{name} has PMD pass over files, and dod takes that only out of a `.xml` file \
                         with a `<ruleset`"
                    ));
                }
                if node.has_tag_name_of("rule")
                    && let Some(path) = node.attribute("ref").and_then(file_of)
                {
                    left.push(self.rule_set(&name, path, &[folder(&name), ""])?);
                }
            }
        }
        Ok(())
    }

    fn named_rule_sets(&self, file: &str) -> Result<Vec<String>, String> {
        let poms = self.poms.as_ref().map_err(String::clone)?;
        let scripts = self.scripts.as_ref().map_err(String::clone)?;
        let named = match poms.nearest(file) {
            Some(module) => self.of_maven(poms, module)?,
            None => Vec::new(),
        };
        let named = match named.is_empty() {
            true => self.of_gradle(scripts, file)?,
            false => named,
        };
        Ok(match named.is_empty() {
            true => vec![QUICKSTART.into()],
            false => named,
        })
    }

    fn of_maven(&self, poms: &Poms, module: &str) -> Result<Vec<String>, String> {
        for (pom, plugin) in poms.plugins(module, PMD_PLUGIN) {
            let sets = plugin.below("rulesets").into_iter();
            let sets: Vec<&Element> = sets.flat_map(|sets| &sets.children).collect();
            if sets.is_empty() {
                continue;
            }
            let folders = [folder(module), folder(pom), ""];
            let sets = sets.iter().map(|set| {
                let path = match in_folder(&set.text) {
                    Some(path) => path.to_string(),
                    None => poms.value(module, &set.text)?,
                };
                self.rule_set(pom, &path, &folders)
            });
            return sets.collect();
        }
        Ok(Vec::new())
    }

    /// A file's own script comes first, then those of the folders above it, and then any other, which
    /// may set up each module as a plugin of the project's own.
    fn of_gradle(&self, scripts: &Scripts, file: &str) -> Result<Vec<String>, String> {
        let is_above = |name: &str| {
            let folder = folder(name);
            folder.is_empty() || file.starts_with(&format!("{folder}/"))
        };
        let mut set_up = Vec::new();
        for (name, words) in scripts.iter() {
            let opens = words.iter().enumerate().find_map(|(at, word)| match word {
                Word::Name(word) if word == "pmd" || word.ends_with("PmdExtension") => {
                    opens(words, at)
                }
                _ => None,
            });
            let read = opens.map_or(&words[..0], |opens| block(words, opens));
            // One more stands on a task, in another block or outside of any.
            if words.iter().filter(|word| is_rule_set_of(word)).count()
                > read.iter().filter(|word| is_rule_set_of(word)).count()
            {
                return Err(format!(
                    "{name} gives PMD's rule sets outside the first `pmd` block, where dod does not \
                     read them"
                ));
            }
            if opens.is_some() {
                set_up.push((name, read));
            }
        }
        let set_up = set_up.into_iter();
        let (mut above, others): (Vec<_>, Vec<_>) = set_up.partition(|(name, _)| is_above(name));
        above.sort_by_key(|(name, _)| std::cmp::Reverse(folder(name).len()));
        for (name, words) in above.into_iter().chain(others) {
            let folders = [folder(file), folder(name), ""];
            let sets = named_in(name, words)?.into_iter();
            let sets = sets.map(|set| {
                let path = in_folder(&set).unwrap_or(&set);
                self.rule_set(name, path, &folders)
            });
            let sets = sets.collect::<Result<Vec<_>, _>>()?;
            if !sets.is_empty() {
                return Ok(sets);
            }
        }
        Ok(Vec::new())
    }

    /// A tracked file, or a set that PMD itself holds.
    fn rule_set(&self, by: &str, path: &str, folders: &[&str]) -> Result<String, String> {
        if path.contains("://") {
            return Err(format!(
                "{by} has PMD take its rules from {path}, which no tracked file holds"
            ));
        }
        // Maven reads from the class path what has a slash before it.
        let plain = path.trim_start_matches('/');
        if let Some(own) = self.own_file(by, plain, folders)? {
            return Ok(own);
        }
        match ["category/", "rulesets/"]
            .iter()
            .any(|start| plain.starts_with(start))
        {
            true => Ok(plain.into()),
            false => Err(format!(
                "{by} names the rule set {path}, which is no tracked file"
            )),
        }
    }

    /// The first tracked file that a tool opens at a path from one of the folders. The copy holds no
    /// other file, so what is there under a name that Git does not track is reached by a link, or on
    /// macOS in other capitals.
    fn own_file(&self, by: &str, path: &str, folders: &[&str]) -> Result<Option<String>, String> {
        let mut places = folders.iter().map(|folder| within(folder, path));
        match places.find(|place| self.root.join(place).is_file()) {
            Some(place) if !self.tracked.contains(&place) => Err(format!(
                "{by} has PMD open {place}, which Git tracks under another name"
            )),
            place => Ok(place),
        }
    }

    /// Each rule set that is not the one of a project that names none.
    pub fn looser_rules(&self) -> Vec<Listed> {
        let all = self.all_rule_sets();
        let own: BTreeSet<&String> = all.values().flatten().flatten().collect();
        let own = own.into_iter().filter(|set| *set != QUICKSTART);
        let own = own.map(|set| {
            listed(format!(
                "PMD takes the rules of {set}, which may find less than its quickstart set"
            ))
        });
        let stand_ins = files_of_pmd().filter(|name| self.of_pmd.contains(name));
        let stand_ins = stand_ins.map(|name| {
            listed(format!(
                "PMD opens {name} before a file of its own of that name, and it may find less"
            ))
        });
        let sealed = self.sealed(Tool::Pmd).into_iter();
        sealed.chain(own).chain(stand_ins).collect()
    }
}

/// Where PMD looks in the folder it starts in before it opens its own rule sets. It looks beside the set
/// that names one first, and its quickstart set names the categories.
fn files_of_pmd() -> impl Iterator<Item = String> {
    let categories = ["", "rulesets/java/"].into_iter().flat_map(|before| {
        CATEGORIES
            .iter()
            .map(move |name| format!("{before}category/java/{name}.xml"))
    });
    categories.chain([QUICKSTART.into()])
}

/// The file in a `ref` as PMD reads it, which may end with the name of one rule. A name alone is a rule
/// of the same file. Of several with commas PMD takes the first.
fn file_of(named: &str) -> Option<&str> {
    let named = named.split(',').next()?.trim();
    let is_file = |path: &str| path.to_lowercase().ends_with(".xml");
    if is_file(named) {
        return Some(named);
    }
    let (before, _) = named.rsplit_once(['/', '\\'])?;
    Some(if is_file(before) { before } else { named })
}

/// Whether a script names one of what Gradle calls PMD's rule sets, also by `setRuleSets(...)` or behind
/// what holds it.
fn is_rule_set_of(word: &Word) -> bool {
    const SETS: [&str; 3] = ["ruleSets", "ruleSetFiles", "ruleSetConfig"];
    let is_one = |part: &str| {
        let part = part.strip_prefix("set").unwrap_or(part);
        SETS.iter().any(|set| part.eq_ignore_ascii_case(set))
    };
    matches!(word, Word::Name(name) if name.split('.').any(is_one))
}

/// The texts that a `pmd { }` block gives as its rule sets.
fn named_in(script: &str, words: &[Word]) -> Result<Vec<String>, String> {
    /// The calls around a path, which say nothing of their own.
    const CALLS: [&str; 12] = [
        "listOf",
        "emptyList",
        "setOf",
        "files",
        "file",
        "rootProject.file",
        "rootProject.files",
        "project.file",
        "project.files",
        "resources.text.fromFile",
        "layout.projectDirectory.file",
        "rootProject.layout.projectDirectory.file",
    ];
    let mut named = Vec::new();
    for (at, word) in words.iter().enumerate() {
        if !is_rule_set_of(word) {
            continue;
        }
        let mut depth = 0_i32;
        for word in &words[at + 1..] {
            match word {
                Word::Line if depth <= 0 => break,
                Word::Sign('(' | '[') => depth += 1,
                Word::Sign(')' | ']') => depth -= 1,
                Word::Text(text) => named.push(text.clone()),
                Word::Name(name) if !CALLS.contains(&name.as_str()) => {
                    return Err(format!(
                        "{script} gives PMD's rule set as {name}, and no file says what that is"
                    ));
                }
                _ => {}
            }
        }
    }
    Ok(named)
}

/// What follows a folder that only a build knows by its path, such as `${project.basedir}/`. Where it
/// leads is looked for among the tracked files.
fn in_folder(path: &str) -> Option<&str> {
    const FOLDERS: [&str; 10] = [
        "basedir",
        "project.basedir",
        "project.parent.basedir",
        "maven.multiModuleProjectDirectory",
        "session.executionRootDirectory",
        "rootDir",
        "projectDir",
        "rootProject.projectDir",
        "rootProject.rootDir",
        "project.rootDir",
    ];
    let (first, rest) = path.split_once('/')?;
    let name = first.strip_prefix('$')?;
    let name = name
        .strip_prefix('{')
        .map_or(name, |name| name.trim_end_matches('}'));
    FOLDERS.contains(&name).then_some(rest)
}

pub fn folder(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |(folder, _)| folder)
}
