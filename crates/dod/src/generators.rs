//! Which package makes the inputs of a layer's tests, by the `Cargo.lock` that pins it.

use dod_core::{Layer, Pin};
use toml::{Table, Value};

use crate::nextest::Selection;
use crate::report::Fix;
use crate::sides::Tree;

type Release = (u64, u64, u64);

struct Generator {
    name: &'static str,
    /// The first release that dod can use.
    first: Release,
    /// What an older one lacks.
    lacks: &'static str,
    /// What brings that release in.
    write: &'static str,
}

/// An older one reads no seed from a variable, and draws other inputs in each run.
const PROPTEST: Generator = Generator {
    name: "proptest",
    first: (1, 7, 0),
    lacks: "takes no seed",
    write: "run `cargo update proptest`, so that it is 1.7 or newer",
};

/// An older one does not say how many of dod's inputs a test ran on.
const BOLERO: Generator = Generator {
    name: "bolero",
    first: (0, 13, 2),
    lacks: "does not say how many inputs a test ran on",
    write: "ask for bolero 0.13.2 or newer in Cargo.toml, and run `cargo update bolero`",
};

/// Whether the lock names a release of the layer's package that dod can use. One that names none
/// is no fault here: with no test of that package, no input is counted, and the layer fails for
/// that.
pub fn pinned(tree: &Tree, selection: &Selection, layer: Layer) -> Result<(), (Pin, Fix)> {
    let (generator, tests) = match layer {
        Layer::Property => (PROPTEST, "property"),
        Layer::Fuzz => (BOLERO, "fuzz"),
        _ => return Ok(()),
    };
    let cause = "each run has to try the same generated inputs, or one commit could get two \
                 verdicts";
    let Some(lock) = selection.lock(&tree.tracked) else {
        let fix = Fix {
            saw: format!("no tracked Cargo.lock pins the packages of the {tests} tests"),
            cause: cause.into(),
            write: "run `cargo generate-lockfile`, and commit Cargo.lock".into(),
        };
        return Err((Pin::Absent, fix));
    };
    let versions = std::fs::read_to_string(tree.root.join(&lock))
        .map_err(|why| why.to_string())
        .and_then(|text| versions(&text, generator.name));
    match versions {
        Err(why) => {
            let fix = Fix {
                saw: format!("{lock} cannot be read: {why}"),
                cause: cause.into(),
                write: "mend it and commit it".into(),
            };
            Err((Pin::Absent, fix))
        }
        Ok(versions) => match versions.iter().find(|v| release(v) < Some(generator.first)) {
            None => Ok(()),
            Some(old) => {
                let fix = Fix {
                    saw: format!(
                        "{lock} pins {} {old}, which {}",
                        generator.name, generator.lacks
                    ),
                    cause: cause.into(),
                    write: generator.write.into(),
                };
                Err((Pin::Differs, fix))
            }
        },
    }
}

fn versions(lock: &str, name: &str) -> Result<Vec<String>, String> {
    let table: Table = lock
        .parse()
        .map_err(|why: toml::de::Error| why.to_string())?;
    let packages = table.get("package").and_then(Value::as_array);
    let versions = packages.into_iter().flatten().filter_map(|package| {
        let is_it = package.get("name")?.as_str()? == name;
        is_it.then(|| package.get("version")?.as_str().map(String::from))?
    });
    Ok(versions.collect())
}

/// The three numbers of a version, without what may stand behind them.
fn release(version: &str) -> Option<Release> {
    let numbers = version.split(['-', '+']).next()?;
    let mut numbers = numbers.split('.').map(|number| number.parse().ok());
    Some((numbers.next()??, numbers.next()??, numbers.next()??))
}
