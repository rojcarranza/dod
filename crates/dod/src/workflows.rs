//! The workflow files of the change, which GitHub runs in place of main's. No check can hold them:
//! the gate itself is one of their steps. So each one that differs from main's is listed.

use std::collections::BTreeMap;

use crate::contents::{Contents, File, Reader};
use crate::files::Project;
use crate::report::Listed;

const FOLDERS: [&str; 2] = [".github/workflows/", ".github/actions/"];
const GATE: [&str; 2] = ["dod check", "dod join"];

pub fn listed(project: &Project, contents: &Contents) -> Result<Vec<Listed>, String> {
    let Ok(main) = &contents.main else {
        return Ok(Vec::new());
    };
    let is_workflow = |file: &&File| FOLDERS.iter().any(|folder| file.name.starts_with(folder));
    let mut sides: BTreeMap<&str, [Option<&File>; 2]> = BTreeMap::new();
    for (side, files) in [&main.files, &contents.change].into_iter().enumerate() {
        for file in files.iter().filter(is_workflow) {
            sides.entry(&file.name).or_default()[side] = Some(file);
        }
    }
    let mut reader = Reader::open(project)?;
    let mut listed = Vec::new();
    for (name, sides) in sides {
        let mut read = |file: Option<&File>| file.map(|file| reader.read(file)).transpose();
        let (mains, change) = (read(sides[0])?, read(sides[1])?);
        if mains == change {
            continue;
        }
        let did = match (&mains, &change) {
            (None, _) => "adds",
            (_, None) => "takes out",
            _ => "edits",
        };
        let holds_gate = |text: &Vec<u8>| {
            let text = String::from_utf8_lossy(text);
            GATE.iter().any(|command| text.contains(command))
        };
        let (what, why) = if mains.iter().chain(&change).any(holds_gate) {
            (
                "which runs the gate",
                "GitHub runs the change's own file, which can drop a step of the gate and still \
                 pass",
            )
        } else {
            (
                "which GitHub runs beside the gate",
                "any job there can report a check by the name of the gate's",
            )
        };
        listed.push(Listed {
            saw: format!("the change {did} {name}, {what}"),
            write: format!("read how it differs from main's before the merge, since {why}"),
        });
    }
    Ok(listed)
}
