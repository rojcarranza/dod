//! What `dod check` and `dod join` both read before they judge: the project, main, and what the host
//! says of them.

use std::path::{Path, PathBuf};

use crate::files::Project;
use crate::github::{self, Host};
use crate::progress;
use crate::proven_merge::{self, Standing};
use crate::report::Fix;
use crate::saved::State;

pub struct Opened {
    pub project: Project,
    pub state: State,
    /// Where the JSON goes.
    pub json: Option<PathBuf>,
    pub tracked: Vec<String>,
    pub host: Host,
    pub standing: Standing,
    /// Whether the branch holds main's newest commit on the host.
    pub holds: Result<bool, Fix>,
    pub main: Result<String, String>,
}

impl Opened {
    pub fn new(json: Option<&Path>) -> Result<Self, String> {
        let project = Project::open()?;
        let state = State::of(&project)?;
        let json = json.map(|file| outside(&project.root, file)).transpose()?;
        let tracked = project.tracked()?;
        let (site, name) = github::place(&project);
        progress::on(proven_merge::RULE, &name);
        let host = github::ask(&project, site);
        let holds = proven_merge::holds(&project, &host);
        // This computer may know an older main than the host does, and its settings would then judge.
        let main = match (&host.main, &holds) {
            (Ok(main), Ok(true)) => Ok(main.newest().to_string()),
            _ => project.main(host.branch.as_deref()),
        };
        Ok(Self {
            standing: Standing::of(&host.releases),
            project,
            state,
            json,
            tracked,
            host,
            holds,
            main,
        })
    }
}

/// dod writes none of the project's files, so the JSON has to go elsewhere.
fn outside(root: &Path, file: &Path) -> Result<PathBuf, String> {
    let refused = |why: &str| format!("{} {why}", file.display());
    let folder = match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let name = file.file_name().ok_or_else(|| refused("names no file"))?;
    let mut to = folder
        .canonicalize()
        .map_err(|why| refused(&format!("cannot be written: {why}")))?
        .join(name);
    // A link outside the project may lead into it.
    if to.is_symlink() {
        to = to
            .canonicalize()
            .map_err(|why| refused(&format!("cannot be written: {why}")))?;
    }
    let root = root.canonicalize().map_err(|why| why.to_string())?;
    if to.starts_with(root) {
        return Err(refused("is inside the project, where dod writes nothing"));
    }
    Ok(to)
}
