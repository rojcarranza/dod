//! Which kinds of test the project needs: whether its files are code or scripts, and which of its
//! packages have a program or may go to a registry.

use std::path::Path;

use dod_core::{Layer, Tracked, applies};

use crate::cargo;
use crate::languages;
use crate::report::Listed;
use crate::tested::TESTED;
use crate::tests_run::Project;

/// A library that a registry may take, whose contract is compared with main's.
#[derive(Clone)]
pub struct Library {
    pub name: String,
    /// By its name from the root.
    pub manifest: String,
    pub version: String,
    /// `None` where main lets no registry take a library of that name.
    pub on_main: Option<OnMain>,
}

/// Main's copy of a library, which may stand in another folder.
#[derive(Clone)]
pub struct OnMain {
    pub manifest: String,
    pub version: String,
}

pub struct Needs {
    code: Vec<bool>,
    /// Whether each may be started as it stands.
    scripts: Vec<bool>,
    /// Or why nobody knows them.
    packages: Result<Vec<dod_core::Package>, String>,
    pub libraries: Vec<Library>,
    /// The libraries that main lets a registry take, and that the change no longer has.
    gone: Vec<String>,
}

impl Needs {
    pub fn read(project: &Project) -> Self {
        let mut needs = Self {
            code: languages::code(project.root, project.tracked),
            scripts: project
                .tracked
                .iter()
                .map(|file| {
                    let mut whole = TESTED.iter().filter(|one| one.is_script);
                    file.program.is_some() || whole.any(|one| one.language.holds(file))
                })
                .collect(),
            packages: Ok(Vec::new()),
            libraries: Vec::new(),
            gone: Vec::new(),
        };
        // Without a Rust file there is nothing for cargo to build.
        let (Some(sides), Some(rust)) = (project.sides, &project.code.rust) else {
            return needs;
        };
        let toolchain = &rust.tools;
        let (own, failed) = cargo::packages(toolchain, &sides.change.tree);
        if !failed.is_empty() {
            needs.packages = Err(format!("cargo cannot read every manifest: {failed}"));
            return needs;
        }
        let main = match &sides.main {
            Ok(main) => &main.side.tree,
            Err(why) => {
                needs.packages = Err(why.clone());
                return needs;
            }
        };
        // What cargo cannot read on main publishes nothing, or no change could repair it.
        let (mains, _) = cargo::packages(toolchain, main);
        let mut facts = Vec::new();
        for package in &own {
            let is_it = |other: &&cargo::Package| other.name == package.name;
            let on_main = mains.iter().find(is_it);
            let fact = dod_core::Package {
                has_program: package.has_program(),
                has_library: package.has_library(),
                is_published: package.is_published(),
                is_published_on_main: on_main.is_some_and(cargo::Package::is_published),
            };
            facts.push(fact);
            if fact.has_library && (fact.is_published || fact.is_published_on_main) {
                needs.libraries.push(Library {
                    name: package.name.clone(),
                    manifest: from(&sides.change.tree.root, &package.manifest_path),
                    version: package.version.clone(),
                    on_main: on_main
                        .filter(|package| package.has_library() && package.is_published())
                        .map(|package| OnMain {
                            manifest: from(&main.root, &package.manifest_path),
                            version: package.version.clone(),
                        }),
                });
            }
        }
        needs.gone = mains
            .iter()
            .filter(|main| main.has_library() && main.is_published())
            .filter(|main| !own.iter().any(|p| p.name == main.name && p.has_library()))
            .map(|main| main.name.clone())
            .collect();
        needs.packages = Ok(facts);
        needs
    }

    pub fn tracked(&self) -> Tracked<'_> {
        Tracked {
            code: &self.code,
            scripts: &self.scripts,
            packages: self.packages.as_deref().ok(),
        }
    }

    pub fn has_code(&self) -> bool {
        self.code.contains(&true)
    }

    pub fn applies(&self, layer: Layer) -> Option<bool> {
        applies(layer, self.tracked())
    }

    /// Why the project does not need a layer, or why nobody can tell.
    pub fn why_not(&self, layer: Layer) -> String {
        match (&self.packages, layer) {
            (Err(why), _) => why.clone(),
            (Ok(_), Layer::Smoke) => "no package has a program or may go to a registry, and no \
                                      tracked script starts with `#!`"
                .into(),
            (Ok(_), _) => "no package has a program, no library may go to a registry, and no \
                           tracked script starts with `#!`"
                .into(),
        }
    }

    /// The libraries whose users lose them.
    pub fn gone(&self) -> Vec<Listed> {
        let listed = |name: &String| Listed {
            saw: format!("main has the library {name} for a registry, and the change has none"),
            write: "see for yourself that nobody still uses it".into(),
        };
        self.gone.iter().map(listed).collect()
    }
}

fn from(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}
