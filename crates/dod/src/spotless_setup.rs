//! Which formatter a Java project's own build files name: the one of its Spotless setup, another
//! formatter plugin, or none.

use std::collections::{BTreeMap, BTreeSet};

use crate::gradle_scripts;
use crate::gradle_scripts::{Scripts, Word, block, is_exact, opens};
use crate::java_build::Build;
use crate::java_settings::{JavaSettings, Tool, folder};
use crate::maven_poms::{Element, Poms};
use crate::report::{Fix, Listed};
use crate::settings::listed;

pub const PLUGIN: &str = "spotless-maven-plugin";
const GROUP: &str = "com.diffplug.spotless";
const GRADLE_LIBRARY: &str = "com.diffplug.spotless:spotless-plugin-gradle";

/// The steps that lay out the whole of a file. Each other one does a part, such as the imports.
const FORMATTERS: [&str; 4] = [
    "googleJavaFormat",
    "palantirJavaFormat",
    "eclipse",
    "princeOfSpace",
];

pub enum Formatter {
    /// The project names none.
    Google,
    Spotless(Setup),
    Other(String),
    /// What it names cannot be told from its files, or is no exact version.
    Unread(Fix),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Setup {
    /// Each version that a file pins Spotless at.
    pub versions: Vec<String>,
    /// The execution that holds the setup, where the plugin as a whole has none.
    pub execution: Option<String>,
}

/// Whether any build file speaks of it at all.
pub fn is_there(settings: &JavaSettings) -> bool {
    let poms = settings.poms.iter().flat_map(Poms::all_plugins);
    let mut poms = poms.filter_map(|(_, plugin)| plugin.text_of("artifactId"));
    let mut scripts = settings.scripts.iter().flat_map(Scripts::iter);
    poms.any(|id| id == PLUGIN) || scripts.any(|(_, words)| mentions(words))
}

pub fn formatter(settings: &JavaSettings, build: Build) -> Formatter {
    match build {
        Build::Maven => match &settings.poms {
            Ok(poms) => of_maven(poms),
            Err(why) => unread(why.clone()),
        },
        Build::Gradle => match &settings.scripts {
            Ok(scripts) => of_gradle(scripts),
            Err(why) => unread(why.clone()),
        },
    }
}

fn unread(why: String) -> Formatter {
    Formatter::Unread(Fix {
        saw: why,
        cause: "that file may name the formatter that judges the layout".into(),
        write: "mend that file and commit it".into(),
    })
}

fn unseen(saw: String) -> Formatter {
    Formatter::Unread(Fix {
        saw,
        cause:
            "the layout is judged by the project's own formatter, and dod cannot tell which that is"
                .into(),
        write: "set Spotless up as `spotless { java { ... } }` in a build file, or take it out"
            .into(),
    })
}

fn inexact(saw: String) -> Formatter {
    Formatter::Unread(Fix {
        saw,
        cause: "the layout is judged by the project's own formatter, at the one release that its \
                files name"
            .into(),
        write: "name one release of Spotless and one of the formatter in that build file, such as \
                1.28.0 of google-java-format, and commit it"
            .into(),
    })
}

fn no_formatter(file: &str) -> Formatter {
    Formatter::Unread(Fix {
        saw: format!("{file} sets up Spotless for Java with no formatter that dod knows"),
        cause: "the layout is judged by the project's own formatter, and dod knows google-java-format, \
                Palantir's, Eclipse's and Prince of Space"
            .into(),
        write: format!(
            "name one of {} in that setup, with its version",
            FORMATTERS.join(", ")
        ),
    })
}

/// A setup for Java in a pom, with the execution that holds it.
fn setups(plugin: &Element) -> Vec<(Option<String>, &Element)> {
    let of = |element: &'_ Element| element.child("configuration").is_some();
    let whole = of(plugin).then_some((None, plugin));
    let executions = plugin.child("executions").into_iter();
    let executions = executions.flat_map(|all| &all.children).map(|one| {
        let id = one.text_of("id").unwrap_or("default");
        (Some(id.to_string()), one)
    });
    let held = whole.into_iter().chain(executions);
    let java =
        held.filter_map(|(id, element)| Some((id, element.child("configuration")?.child("java")?)));
    java.collect()
}

fn of_maven(poms: &Poms) -> Formatter {
    let mut versions = BTreeSet::new();
    let mut executions = BTreeSet::new();
    let mut is_set_up = false;
    for module in poms.names() {
        let plugins = poms.plugins(module, PLUGIN);
        let java = plugins.iter().flat_map(|(pom, plugin)| {
            let setups = setups(plugin).into_iter();
            setups.map(move |(id, java)| (*pom, id, java))
        });
        let java: Vec<_> = java.collect();
        // The nearest setup overrules those that it inherits.
        let Some((pom, id, setup)) = java.first() else {
            continue;
        };
        is_set_up = true;
        executions.insert(id.clone());
        let Some(step) = setup.children.iter().find(|step| is_formatter(&step.name)) else {
            return no_formatter(pom);
        };
        let exact = |of: &str, said: Option<&str>| {
            let said = said.ok_or_else(|| format!("{pom} names no version of {of}"))?;
            let value = poms.value(module, said)?;
            match is_exact(&value) {
                true => Ok(value),
                false => Err(format!(
                    "{pom} names {value} of {of}, which is no one release"
                )),
            }
        };
        let of_plugin = plugins
            .iter()
            .find_map(|(_, plugin)| plugin.text_of("version"));
        let pins =
            exact(&step.name, step.text_of("version")).and_then(|_| exact("Spotless", of_plugin));
        match pins {
            Ok(version) => versions.insert(version),
            Err(why) => return inexact(why),
        };
    }
    if !is_set_up {
        let all = poms.all_plugins();
        let other = all.filter_map(|(_, plugin)| plugin.text_of("artifactId"));
        return other
            .into_iter()
            .find(|id| lays_out(id))
            .map_or(Formatter::Google, |id| Formatter::Other(id.into()));
    }
    let mut executions = executions.into_iter();
    match (versions.len(), executions.next(), executions.next()) {
        (1, Some(execution), None) => Formatter::Spotless(Setup {
            versions: versions.into_iter().collect(),
            execution,
        }),
        _ => inexact("the modules set up more than one Spotless for Java".into()),
    }
}

fn of_gradle(scripts: &Scripts) -> Formatter {
    if let Some(name) = unread_setup(scripts) {
        return unseen(format!(
            "{name} sets up Spotless in a way that dod does not read"
        ));
    }
    let Blocks { is_any, java } = blocks(scripts);
    let is_set_up = !java.is_empty();
    for (name, java) in java {
        let steps = java.iter().enumerate().filter_map(|(at, word)| match word {
            Word::Name(step) if is_formatter(step) => Some((at, step)),
            _ => None,
        });
        let steps: Vec<_> = steps.collect();
        if steps.is_empty() {
            return no_formatter(name);
        }
        for (at, step) in steps {
            match scripts.given(java, at + 1) {
                Some(Ok(_)) => {}
                Some(Err(said)) => {
                    return inexact(format!(
                        "{name} names {said} of {step}, which is no one release"
                    ));
                }
                None => return inexact(format!("{name} names no version of {step}")),
            }
        }
    }
    if !is_set_up {
        // A plugin of the project's own may set it up, in code that is no script.
        let mut named = scripts.iter().filter(|(_, words)| mentions(words));
        if let (false, Some((name, _))) = (is_any, named.next()) {
            return unseen(format!(
                "{name} names Spotless, and no build file says what it does"
            ));
        }
        let other = scripts.plugin_ids().into_iter().find(|id| lays_out(id));
        return other.map_or(Formatter::Google, Formatter::Other);
    }
    let versions = scripts.plugin(GROUP, GRADLE_LIBRARY).into_iter();
    let versions: BTreeSet<String> = versions.map(|(_, version)| version).collect();
    match versions.is_empty() {
        true => inexact("no build file names one release of Spotless".into()),
        false => Formatter::Spotless(Setup {
            versions: versions.into_iter().collect(),
            execution: None,
        }),
    }
}

fn is_formatter(step: &str) -> bool {
    FORMATTERS.contains(&step)
}

/// Whether a plugin has the name of one that lays Java out, such as `fmt-maven-plugin`,
/// `formatter-maven-plugin` or `com.palantir.java-format`.
fn lays_out(plugin: &str) -> bool {
    const FOR_OTHERS: [&str; 7] = ["ktfmt", "xml", "scala", "json", "sql", "proto", "groovy"];
    let plugin = plugin.to_lowercase();
    ["format", "fmt", "prettier"]
        .iter()
        .any(|part| plugin.contains(part))
        && !FOR_OTHERS.iter().any(|part| plugin.contains(part))
}

/// The first script that sets Spotless up in another way than by a block that dod can read, such as
/// `extensions.configure<SpotlessExtension>("spotless") { }`.
fn unread_setup(scripts: &Scripts) -> Option<&str> {
    let mut scripts = scripts.iter();
    let found = scripts.find(|(_, words)| {
        let mut said = words.iter().enumerate();
        said.any(|(at, word)| match word {
            Word::Name(word) if word.ends_with("SpotlessExtension") => {
                let is_import = at > 0 && words[at - 1] == Word::Name("import".into());
                !is_import && opens(words, at).is_none()
            }
            Word::Name(word) if word.starts_with("spotless.java") => opens(words, at).is_none(),
            _ => false,
        })
    });
    found.map(|(script, _)| script)
}

/// Each block of a setup of Spotless, and what it says of Java alone.
struct Blocks<'s> {
    is_any: bool,
    java: Vec<(&'s str, &'s [Word])>,
}

fn blocks(scripts: &Scripts) -> Blocks<'_> {
    let mut blocks = Vec::new();
    let mut is_any = false;
    for (name, words) in scripts.iter() {
        for (at, word) in words.iter().enumerate() {
            let Word::Name(word) = word else {
                continue;
            };
            let opens = opens(words, at);
            match (word.as_str(), opens) {
                ("spotless.java", Some(opens)) => {
                    is_any = true;
                    blocks.push((name, block(words, opens)));
                }
                // `configure<SpotlessExtension> { }` is what a plugin of the project's own writes.
                (word, Some(opens))
                    if word == "spotless" || word.ends_with("SpotlessExtension") =>
                {
                    is_any = true;
                    let all = block(words, opens);
                    let java = (0..all.len()).filter(|at| all[*at] == Word::Name("java".into()));
                    let java = java.filter_map(|at| gradle_scripts::opens(all, at));
                    blocks.extend(java.map(|opens| (name, block(all, opens))));
                }
                _ => {}
            }
        }
    }
    Blocks {
        is_any,
        java: blocks,
    }
}

fn mentions(words: &[Word]) -> bool {
    words.iter().any(|word| match word {
        Word::Name(text) | Word::Text(text) => text.to_lowercase().contains("spotless"),
        _ => false,
    })
}

/// What each module of Maven gives Spotless, with the values that stand for it there.
fn by_module(poms: &Poms) -> BTreeMap<&str, Vec<Element>> {
    fn filled(poms: &Poms, module: &str, element: &Element) -> Element {
        let children = element.children.iter();
        Element {
            name: element.name.clone(),
            text: poms
                .value(module, &element.text)
                .unwrap_or_else(|_| element.text.clone()),
            children: children.map(|child| filled(poms, module, child)).collect(),
        }
    }
    let modules = poms.names().map(|module| {
        let plugins = poms.plugins(module, PLUGIN).into_iter();
        (
            module,
            plugins
                .map(|(_, plugin)| filled(poms, module, plugin))
                .collect(),
        )
    });
    modules.collect()
}

pub fn may_differ(settings: &JavaSettings, one: &str, other: &str) -> bool {
    let names_files = !narrows(settings).is_empty();
    let poms = settings.poms.as_ref().is_ok_and(|poms| {
        let all = by_module(poms);
        let of = |file| poms.nearest(file).and_then(|module| all.get(module));
        of(one) != of(other)
    });
    let scripts = settings.scripts.as_ref().is_ok_and(|scripts| {
        let set_up = scripts.iter().filter(|(_, words)| mentions(words));
        set_up.count() > 1 && folder(one) != folder(other)
    });
    names_files || poms || scripts
}

/// Each setting for Java that may keep Spotless from a file or from a part of one, with its file.
fn narrows(settings: &JavaSettings) -> BTreeSet<(String, String)> {
    const OF_MAVEN: [&str; 4] = ["includes", "excludes", "toggleOffOn", "lintSuppressions"];
    const OF_GRADLE: [&str; 6] = [
        "target",
        "targetExclude",
        "targetExcludeIfContentContains",
        "targetExcludeIfContentContainsRegex",
        "toggleOffOn",
        "suppressLintsFor",
    ];
    let poms = settings.poms.iter().flat_map(Poms::all_plugins);
    let poms = poms.filter(|(_, plugin)| plugin.text_of("artifactId") == Some(PLUGIN));
    let poms = poms.flat_map(|(pom, plugin)| {
        let java = setups(plugin)
            .into_iter()
            .flat_map(|(_, java)| &java.children);
        let java = java.map(|one| one.name.as_str());
        java.filter(|name| OF_MAVEN.contains(name))
            .map(move |name| (pom.to_string(), format!("<{name}>")))
            .collect::<Vec<_>>()
    });
    let scripts = settings
        .scripts
        .iter()
        .flat_map(|scripts| blocks(scripts).java);
    let scripts = scripts.flat_map(|(script, java)| {
        java.iter().filter_map(move |word| match word {
            Word::Name(name) if OF_GRADLE.contains(&name.as_str()) => {
                Some((script.to_string(), name.clone()))
            }
            _ => None,
        })
    });
    poms.chain(scripts).collect()
}

pub fn looser(settings: &JavaSettings) -> Vec<Listed> {
    let narrows = narrows(settings).into_iter().map(|(file, name)| {
        listed(format!(
            "{file} sets {name} for Spotless, which may leave code out"
        ))
    });
    let scripts = settings.scripts.iter().flat_map(Scripts::iter);
    let ratchets = scripts.filter(|(_, words)| words.contains(&Word::Name("ratchetFrom".into())));
    let ratchets = ratchets.map(|(script, _)| {
        listed(format!(
            "{script} has Spotless pass over files by ratchetFrom, which dod does not follow"
        ))
    });
    let sealed = settings.sealed(Tool::Spotless).into_iter();
    sealed.chain(ratchets).chain(narrows).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sides::Folder;

    const LOCK: &str = "com.diffplug.spotless:spotless-plugin-gradle:8.12.0=classpath\n";

    fn files(files: &[(&str, &str)]) -> (Folder, Vec<String>) {
        let folder = Folder::new().unwrap();
        for (name, text) in files {
            let path = folder.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let names = files.iter().map(|(name, _)| name.to_string()).collect();
        (folder, names)
    }

    /// The formatter, in a word, and what dod saw where it cannot tell.
    fn said(formatter: Formatter) -> String {
        match formatter {
            Formatter::Google => "google".into(),
            Formatter::Spotless(setup) => format!("spotless {}", setup.versions.join(" ")),
            Formatter::Other(name) => format!("other {name}"),
            Formatter::Unread(fix) => fix.saw,
        }
    }

    fn gradle(script: &str, lock: &str) -> String {
        let (folder, names) = files(&[("build.gradle", script), ("gradle.lockfile", lock)]);
        said(of_gradle(&Scripts::read(&folder.0, &names).unwrap()))
    }

    #[test]
    fn a_setup_of_gradle_that_dod_cannot_tell_all_of_is_not_read() {
        let format = "spotless { java { googleJavaFormat(\"1.28.0\") } }\n";
        assert_eq!(gradle(format, LOCK), "spotless 8.12.0");
        assert_eq!(
            gradle("spotless.java { palantirJavaFormat '2.90.0' }\n", LOCK),
            "spotless 8.12.0"
        );
        assert_eq!(
            gradle("spotless { java { importOrder() } }\n", LOCK),
            "build.gradle sets up Spotless for Java with no formatter that dod knows"
        );
        assert!(gradle(format, "").contains("no build file names one release of Spotless"));
        let loose = "spotless { java { googleJavaFormat(\"1.+\") } }\n";
        assert!(gradle(loose, LOCK).contains("names \"1.+\" of googleJavaFormat"));
        let bare = "spotless { java { googleJavaFormat() } }\n";
        assert!(gradle(bare, LOCK).contains("no version"));
        let unsaid = "println 'spotless'\n";
        assert!(gradle(unsaid, LOCK).contains("no build file says what it does"));
        assert_eq!(gradle("plugins { id 'java' }\n", LOCK), "google");
    }

    fn maven(plugins: &str) -> String {
        let pom = format!("<project><build><plugins>{plugins}</plugins></build></project>");
        let (folder, names) = files(&[("pom.xml", &pom)]);
        said(of_maven(&Poms::read(&folder.0, &names).unwrap()))
    }

    fn spotless(version: &str, setup: &str) -> String {
        maven(&format!(
            "<plugin><artifactId>spotless-maven-plugin</artifactId>{version}{setup}</plugin>"
        ))
    }

    #[test]
    fn a_setup_of_maven_that_dod_cannot_tell_all_of_is_not_read() {
        let java = |step: &str| format!("<configuration><java>{step}</java></configuration>");
        let format = "<googleJavaFormat><version>1.28.0</version></googleJavaFormat>";
        let pinned = "<version>3.12.0</version>";
        assert_eq!(spotless(pinned, &java(format)), "spotless 3.12.0");
        assert!(spotless("", &java(format)).contains("names no version of Spotless"));
        let loose = "<version>[3,4)</version>";
        assert!(spotless(loose, &java(format)).contains("which is no one release"));
        assert!(
            spotless(pinned, &java("<importOrder/>")).contains("with no formatter that dod knows")
        );
        let module = |version: &str| {
            format!(
                "<project><build><plugins><plugin><artifactId>{PLUGIN}</artifactId>\
                 <version>{version}</version>{}</plugin></plugins></build></project>",
                java(format)
            )
        };
        let (folder, names) = files(&[
            ("pom.xml", &module("3.12.0")),
            ("app/pom.xml", &module("3.11.0")),
        ]);
        let both = said(of_maven(&Poms::read(&folder.0, &names).unwrap()));
        assert!(both.contains("more than one Spotless for Java"), "{both}");
        let other = "<plugin><artifactId>formatter-maven-plugin</artifactId></plugin>";
        assert_eq!(maven(other), "other formatter-maven-plugin");
        assert_eq!(maven(""), "google");
    }
}
