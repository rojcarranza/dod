//! What a project's own `pom.xml` files say. dod reads them as text and starts no Maven for it, so a
//! value that only a parent outside the project, a profile of this computer or a program gives is
//! none.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use roxmltree::{Document, Node};

use crate::settings::within;

const POM: &str = "pom.xml";

/// One element with what stands in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub text: String,
    pub children: Vec<Element>,
}

impl Element {
    fn of(node: Node) -> Self {
        let children = node.children().filter(Node::is_element).map(Self::of);
        let texts = node.children().filter_map(|child| match child.is_text() {
            true => child.text(),
            false => None,
        });
        Self {
            name: node.tag_name().name().into(),
            text: texts.collect::<String>().trim().into(),
            children: children.collect(),
        }
    }

    pub fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.name == name)
    }

    pub fn text_of(&self, name: &str) -> Option<&str> {
        let text = self.child(name).map(|child| child.text.as_str());
        text.filter(|text| !text.is_empty())
    }

    /// Every element of these names below this one, whatever stands between.
    pub fn below<'e>(&'e self, name: &'e str) -> Vec<&'e Self> {
        let mut found = Vec::new();
        for child in &self.children {
            if child.name == name {
                found.push(child);
            }
            found.extend(child.below(name));
        }
        found
    }
}

pub struct Poms(BTreeMap<String, Element>);

impl Poms {
    /// `Err` names the first file that cannot be read: what it says may be what is asked for.
    pub fn read(root: &Path, tracked: &[String]) -> Result<Self, String> {
        let mut poms = BTreeMap::new();
        for name in tracked.iter().filter(|name| is_pom(name)) {
            let text = std::fs::read_to_string(root.join(name)).map_err(|why| why.to_string());
            let pom = text.and_then(|text| {
                let read = Document::parse(&text).map_err(|why| why.to_string())?;
                Ok(Element::of(read.root_element()))
            });
            poms.insert(
                name.clone(),
                pom.map_err(|why| format!("{name} cannot be read: {why}"))?,
            );
        }
        Ok(Self(poms))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// The one that the module of a file has.
    pub fn nearest(&self, file: &str) -> Option<&str> {
        let folders = Path::new(file).ancestors().skip(1);
        let mut poms = folders.map(|folder| folder.join(POM).to_string_lossy().into_owned());
        poms.find_map(|pom| self.0.get_key_value(&pom))
            .map(|(name, _)| name.as_str())
    }

    /// A pom with those it inherits from, as far as they stand in the project. The nearest is first.
    fn chain<'p>(&'p self, name: &'p str) -> Vec<(&'p str, &'p Element)> {
        let mut chain = Vec::new();
        let mut next = self.0.get_key_value(name);
        while let Some((name, pom)) = next {
            if chain.iter().any(|(seen, _)| seen == name) {
                break;
            }
            chain.push((name.as_str(), pom));
            next = self.parent(name, pom);
        }
        chain
    }

    fn parent(&self, name: &str, pom: &Element) -> Option<(&String, &Element)> {
        let parent = pom.child("parent")?;
        let path = match parent.child("relativePath") {
            Some(path) => path.text.as_str(),
            None => "../pom.xml",
        };
        let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
        let path = within(folder, path);
        let (found, above) = self
            .0
            .get_key_value(&path)
            .or_else(|| self.0.get_key_value(&within(&path, POM)))?;
        // Maven takes the file only where it is the parent that the pom names.
        let is_it = above.text_of("artifactId") == parent.text_of("artifactId");
        is_it.then_some((found, above))
    }

    /// Each pom whose parent stands in no file of the project, with the name of that parent.
    pub fn outside(&self) -> Vec<(&str, &str)> {
        let poms = self.0.iter();
        let outside = poms.filter(|(name, pom)| self.parent(name, pom).is_none());
        outside
            .filter_map(|(name, pom)| {
                let parent = pom.child("parent")?.text_of("artifactId")?;
                Some((name.as_str(), parent))
            })
            .collect()
    }

    /// A text with each `${...}` that the project's own files give put in its place.
    pub fn value(&self, module: &str, text: &str) -> Result<String, String> {
        const DEPTH: usize = 16;
        let chain = self.chain(module);
        let property = |name: &str| {
            chain.iter().find_map(|(_, pom)| {
                let own = pom.child("properties").and_then(|all| all.child(name));
                own.map(|own| own.text.clone())
            })
        };
        let mut value = text.trim().to_string();
        for _ in 0..DEPTH {
            let Some(range) = placeholder(&value) else {
                return Ok(value);
            };
            let name = &value[range.start + 2..range.end - 1];
            let Some(given) = property(name) else {
                return Err(format!("no pom.xml of the project gives ${{{name}}}"));
            };
            value.replace_range(range, &given);
        }
        Err(format!("{text} names itself"))
    }

    /// The setups of a plugin that a module takes, from its own pom up, those of a profile and of
    /// `pluginManagement` with them.
    pub fn plugins<'p>(&'p self, module: &'p str, artifact: &str) -> Vec<(&'p str, &'p Element)> {
        let chain = self.chain(module).into_iter();
        chain
            .flat_map(|(name, pom)| {
                let plugins = plugins(pom).into_iter();
                let is_it = |plugin: &&Element| plugin.text_of("artifactId") == Some(artifact);
                plugins.filter(is_it).map(move |plugin| (name, plugin))
            })
            .collect()
    }

    /// Every plugin that one of the files names, with that file.
    pub fn all_plugins(&self) -> impl Iterator<Item = (&str, &Element)> {
        let poms = self.0.iter();
        poms.flat_map(|(name, pom)| {
            let plugins = plugins(pom).into_iter();
            plugins.map(move |plugin| (name.as_str(), plugin))
        })
    }
}

pub fn is_pom(name: &str) -> bool {
    name == POM || name.ends_with("/pom.xml")
}

/// A report takes a plugin too, but runs it at no build.
fn plugins(pom: &Element) -> Vec<&Element> {
    let builds = pom.children.iter().filter(|child| child.name == "build");
    let profiles = pom.child("profiles").into_iter();
    let profiles = profiles.flat_map(|all| &all.children);
    let of_profiles = profiles.filter_map(|profile| profile.child("build"));
    builds
        .chain(of_profiles)
        .flat_map(|build| build.below("plugin"))
        .collect()
}

fn placeholder(text: &str) -> Option<Range<usize>> {
    let start = text.find("${")?;
    let length = text[start..].find('}')?;
    Some(start..start + length + 1)
}

/// A file without the elements of a name that stand where `is_there` says, and what each of them
/// said. The rest keeps its bytes.
pub fn without(text: &str, is_there: impl Fn(&Node) -> bool) -> Option<(String, Vec<String>)> {
    let read = Document::parse(text).ok()?;
    let nodes = read.descendants().filter(|node| node.is_element());
    let gone: Vec<Node> = nodes.filter(|node| is_there(node)).collect();
    if gone.is_empty() {
        return None;
    }
    let mut kept = String::new();
    let mut from = 0;
    for range in gone.iter().map(Node::range) {
        if range.start >= from {
            kept.push_str(&text[from..range.start]);
            from = range.end;
        }
    }
    kept.push_str(&text[from..]);
    let said = gone.iter().map(|node| {
        let said = node.text().unwrap_or_default().trim();
        said.to_string()
    });
    Some((kept, said.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sides::Folder;

    #[test]
    fn a_value_is_taken_from_the_poms_that_a_module_inherits_and_from_its_profiles() {
        let folder = Folder::new().unwrap();
        let parent = "<project><artifactId>above</artifactId><properties><one>${two}</one>\
                      <two>2</two><self>${self}</self></properties><profiles><profile><build>\
                      <plugins><plugin><artifactId>late</artifactId></plugin></plugins></build>\
                      </profile></profiles></project>";
        let child = "<project><parent><artifactId>above</artifactId></parent></project>";
        let lone = "<project><parent><artifactId>from-a-registry</artifactId></parent></project>";
        let names = ["pom.xml", "app/pom.xml", "lone/pom.xml"];
        for (name, text) in names.iter().zip([parent, child, lone]) {
            let path = folder.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let poms = Poms::read(&folder.0, &names.map(String::from)).unwrap();
        assert_eq!(poms.nearest("app/src/App.java"), Some("app/pom.xml"));
        assert_eq!(poms.outside(), [("lone/pom.xml", "from-a-registry")]);
        assert_eq!(poms.value("app/pom.xml", "v${one}"), Ok("v2".into()));
        let unknown = poms.value("app/pom.xml", "${none}").unwrap_err();
        assert_eq!(unknown, "no pom.xml of the project gives ${none}");
        let circle = poms.value("app/pom.xml", "${self}").unwrap_err();
        assert_eq!(circle, "${self} names itself");
        let late = poms.plugins("app/pom.xml", "late");
        assert_eq!(late.len(), 1);
        let unread = Poms::read(&folder.0, &["gone/pom.xml".to_string()]);
        assert!(
            unread
                .err()
                .unwrap()
                .starts_with("gone/pom.xml cannot be read: ")
        );
    }
}
