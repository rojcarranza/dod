//! How the file of the model checker stands against its pins: the one tool that says no version of its
//! own, so a pin holds its checksum too.

use std::path::Path;

use dod_core::{File, Pin, all_pins, pin_state};
use toml::Value;

use crate::issues::Issue;
use crate::pins::{MISE, Reader, State, read_all, three_numbers, versions};
use crate::report::Fix;
use crate::toml_text::table;

/// The file that holds the model checker, as mise's files name it. mise fetches it by its address,
/// with a checksum beside the version.
pub const TLA2TOOLS: [&str; 2] = ["http:tla2tools", "tla2tools"];
/// A pin of it to start from. Its later release, 1.8.0, is built anew in place, so no checksum of
/// that one holds for long.
const TLA2TOOLS_PIN: &str = "\
[tools.\"http:tla2tools\"]
version = \"1.7.4\"
url = \"https://github.com/tlaplus/tlaplus/releases/download/v{{version}}/tla2tools.jar\"
checksum = \"sha256:936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88\"";

/// The files where a checksum may stand beside the version.
const CHECKSUMS: [(&str, Reader); 3] = [
    ("mise.toml", checksums),
    (".mise.toml", checksums),
    ("mise.lock", checksums),
];

/// How the file of the model checker stands against its pins, by the SHA-256 of what is in it: the
/// file does not say which release it is. `Err` is why there is none.
pub fn tla2tools(
    root: &Path,
    tracked: &[File],
    found: Result<String, String>,
    rule: &str,
) -> State {
    let versions = read_all(root, tracked, &MISE, &TLA2TOOLS);
    let pairs = read_all(root, tracked, &CHECKSUMS, &TLA2TOOLS);
    let (versions, pairs) = match (versions, pairs) {
        (Ok(versions), Ok(pairs)) => (versions, pairs),
        (Err(why), _) | (_, Err(why)) => {
            let write = "mend that pin file and commit it";
            let file = why.split(' ').next().unwrap_or_default();
            let issue = Issue::default().at(file).says(&why);
            return unpinned(Pin::Absent, why, write.into(), rule, issue);
        }
    };
    // Each pair is a version and its checksum, so that a file that holds an older pair than another
    // one does not match by the checksum alone.
    let pair = found.as_ref().ok().and_then(|sha256| {
        let mut pairs = pairs.iter().flat_map(|source| &source.named);
        pairs.find(|pair| pair.ends_with(sha256.as_str())).cloned()
    });
    let version = pair.as_ref().and_then(|pair| pair.split(' ').next());
    let exact: Vec<Vec<String>> = versions
        .iter()
        .map(|source| source.exact(three_numbers))
        .filter(|versions| !versions.is_empty())
        .collect();
    let of_pairs: Vec<Vec<String>> = pairs.iter().map(|source| source.named.clone()).collect();
    let pin = all_pins(&[
        pin_state(&exact, version),
        pin_state(&of_pairs, pair.as_deref()),
    ]);
    let said: Vec<String> = versions
        .iter()
        .map(|source| {
            let pair = pairs.iter().find(|pair| pair.file == source.file);
            let said = pair.unwrap_or(source);
            format!("{} says {}", said.file, said.named())
        })
        .collect();
    let said = said.join("; ");
    let (saw, write) = match (pin, &found) {
        (Pin::Matches, _) => {
            return State {
                pin,
                version: version.map(String::from),
                fix: None,
                issues: Vec::new(),
                log: String::new(),
            };
        }
        (Pin::Absent, _) => (
            if said.is_empty() {
                "no tracked pin file names tla2tools".into()
            } else {
                format!(
                    "no tracked pin file names an exact tla2tools version beside its SHA-256: \
                     {said}"
                )
            },
            format!("pin it in mise.toml as here, and commit it:\n{TLA2TOOLS_PIN}"),
        ),
        (Pin::Differs, found) => (
            format!(
                "pinned tla2tools: {said}, and {}",
                match found {
                    Ok(sha256) => format!("the tla2tools.jar found has {sha256}"),
                    Err(why) => why.clone(),
                }
            ),
            "have every pin file name one release with its checksum, and the folder of that \
             tla2tools.jar first on the search path, as `mise exec -- dod check` does"
                .into(),
        ),
    };
    let file = versions.first().map_or("mise.toml", |source| &source.file);
    let words = match (pin, &found) {
        (Pin::Absent, _) => "tla2tools has no pinned version and checksum",
        (_, Err(why)) => why,
        _ => "another tla2tools.jar is here than the pinned one",
    };
    unpinned(pin, saw, write, rule, Issue::default().at(file).says(words))
}

/// `issue` holds its place and its words in the list.
fn unpinned(pin: Pin, saw: String, write: String, rule: &str, issue: Issue) -> State {
    let cause =
        format!("the {rule} check counts only from the tla2tools file that the project pins");
    State {
        pin,
        version: None,
        issues: vec![Issue {
            saw: saw.clone(),
            cause: cause.clone(),
            fix: write.clone(),
            ..issue
        }],
        fix: Some(Fix { saw, cause, write }),
        log: String::new(),
    }
}

/// Each version of an entry with each SHA-256 that stands beside it, or below it for a system.
fn checksums(text: &str, names: &[&str]) -> Result<Vec<String>, String> {
    let table = table(text)?;
    let tools = table.get("tools");
    let entries = names.iter().filter_map(|name| tools?.get(*name));
    let entries = entries.flat_map(|entry| match entry {
        Value::Array(entries) => entries.iter().collect(),
        entry => vec![entry],
    });
    let mut pairs: Vec<String> = entries
        .flat_map(|entry| {
            let sums = sha256(entry).into_iter();
            let versions = versions(entry);
            sums.flat_map(move |sum| {
                let pair = |version: &String| format!("{version} {sum}");
                versions.iter().map(pair).collect::<Vec<_>>()
            })
        })
        .collect();
    // A lock names the one file for each system.
    pairs.sort();
    pairs.dedup();
    Ok(pairs)
}

fn sha256(entry: &Value) -> Vec<String> {
    let Value::Table(entry) = entry else {
        return Vec::new();
    };
    let sums = entry.iter().flat_map(|(name, value)| match value {
        Value::String(sum) if name == "checksum" => {
            let sum = sum.strip_prefix("sha256:").map(str::to_lowercase);
            sum.into_iter().collect()
        }
        value => sha256(value),
    });
    sums.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sides::Folder;

    /// How a jar with a checksum stands against one pin file.
    fn judged(text: &str, found: Result<&str, &str>) -> (Pin, String) {
        let folder = Folder::new().unwrap();
        std::fs::write(folder.0.join("mise.toml"), text).unwrap();
        let tracked = [File {
            path: "mise.toml".into(),
            program: None,
        }];
        let found = found.map(String::from).map_err(String::from);
        let state = tla2tools(&folder.0, &tracked, found, "tests run");
        let saw = state.fix.map(|fix| fix.saw).unwrap_or_default();
        (state.pin, saw)
    }

    #[test]
    fn the_model_checker_counts_only_as_the_file_with_the_pinned_checksum() {
        let sum = "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88";
        let pin = TLA2TOOLS_PIN;
        assert_eq!(judged(pin, Ok(sum)), (Pin::Matches, String::new()));
        let (state, saw) = judged(pin, Ok("0000"));
        assert_eq!(state, Pin::Differs);
        assert!(saw.contains("the tla2tools.jar found has 0000"), "{saw}");
        let (state, saw) = judged(pin, Err("no tla2tools.jar is on the search path"));
        assert_eq!(state, Pin::Differs);
        assert!(
            saw.ends_with("and no tla2tools.jar is on the search path"),
            "{saw}"
        );
        let (state, saw) = judged("", Ok(sum));
        assert_eq!(
            (state, saw.as_str()),
            (Pin::Absent, "no tracked pin file names tla2tools")
        );
        let (state, saw) = judged("[tools]\n\"http:tla2tools\" = \"1.7.4\"\n", Ok(sum));
        assert_eq!(state, Pin::Absent);
        assert!(saw.contains("beside its SHA-256: mise.toml says"), "{saw}");
        let (state, saw) = judged("[tools", Ok(sum));
        assert_eq!(state, Pin::Absent);
        assert!(saw.starts_with("mise.toml "), "{saw}");
    }
}
