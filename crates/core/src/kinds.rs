//! Which kinds of test a project needs, by what its tracked files show that it has.

use crate::Layer;

/// One package of the change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Package {
    pub has_program: bool,
    pub has_library: bool,
    /// Whether its manifest lets a registry take it.
    pub is_published: bool,
    /// Whether main's does, for the package of that name.
    pub is_published_on_main: bool,
}

impl Package {
    /// A change that stops publishing a package still owes the tests that main asks of it.
    fn ships(self) -> bool {
        self.is_published || self.is_published_on_main
    }
}

/// What the tracked files show.
#[derive(Clone, Copy, Debug)]
pub struct Tracked<'a> {
    /// Of every tracked file, whether it is code.
    pub code: &'a [bool],
    /// Of the same files, whether it runs or is taken in as it stands: a script that starts with
    /// `#!`, or one in a language that needs no build.
    pub scripts: &'a [bool],
    /// `None` when a manifest of the change could not be read, or main is not known.
    pub packages: Option<&'a [Package]>,
}

/// Whether the project needs the layer, or `None` when nobody can tell. dod cannot prove that a
/// program reads no outside input, so a fuzz test is asked wherever there is code.
pub fn applies(layer: Layer, project: Tracked) -> Option<bool> {
    if !project.code.contains(&true) {
        return Some(false);
    }
    let has_script = project.scripts.contains(&true);
    let some = |is_it: fn(&Package) -> bool| project.packages.map(|all| all.iter().any(is_it));
    match layer {
        Layer::Smoke | Layer::ProgramContract if has_script => Some(true),
        Layer::Smoke => some(|package| package.has_program || package.ships()),
        Layer::ProgramContract => some(|package| package.has_program),
        Layer::LibraryContract => some(|package| package.has_library && package.ships()),
        _ => Some(true),
    }
}
