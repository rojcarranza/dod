//! What betterleaks finds in each content of a change, paired with main file by file.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use dod_core::{Finding, Version};
use sha2::{Digest, Sha256};

use crate::betterleaks::{Raw, Scanner, path_in, plain_name};
use crate::contents::{Contents, File, History, Main, Written, moved};
use crate::files::{At, Project};
use crate::hidden::Hidden;
use crate::scan_folders::{ScanFolder, ScanFolders};
use crate::scanner_settings::Config;

/// One finding of betterleaks.
#[derive(Clone)]
pub struct Secret {
    /// Its `line` is the text of the lines that the secret stands on, so it never leaves dod.
    pub finding: Finding,
    /// Where it stands in its file, such as `:2`.
    at: String,
    pub says: String,
}

impl AsRef<Finding> for Secret {
    fn as_ref(&self) -> &Finding {
        &self.finding
    }
}

impl Secret {
    pub fn place(&self) -> String {
        let Finding { check, file, .. } = &self.finding;
        format!("{file}{} ({check})", self.at)
    }

    /// Its file, with its name in an archive, and its line. A file may be the secret as a whole.
    pub fn at(&self) -> (String, Option<usize>) {
        let (within, line) = match self.at.rsplit_once(':') {
            Some((within, line)) if line.parse::<usize>().is_ok() => (within, line.parse().ok()),
            _ => (self.at.as_str(), None),
        };
        (format!("{}{within}", self.finding.file), line)
    }

    /// The file it stands in, the secret, and all that the file holds.
    fn of(raw: &Raw, folder: &ScanFolder) -> Result<(File, Self, Vec<u8>), String> {
        let path = &raw.location.path;
        let (file, name, within) = folder
            .file(path)
            .ok_or_else(|| format!("betterleaks names {path}, which dod did not give it"))?;
        let content = read(folder, name, file)?;
        let (start, end) = (raw.location.start_line, raw.location.end_line);
        let line = if !within.is_empty() {
            format!("{within}\n{}", raw.matched.full)
        } else if start == 0 {
            // The file is the secret, as a key store is.
            format!("{:x?}", Sha256::digest(&content))
        } else {
            let lines = content.split(|byte| *byte == b'\n').skip(start - 1);
            let lines = lines.take(end.max(start) + 1 - start);
            let lines = lines.map(String::from_utf8_lossy);
            let lines: Vec<String> = lines.map(|line| line.trim().into()).collect();
            lines.join("\n")
        };
        let secret = Self {
            finding: Finding {
                check: raw.rule_id.clone(),
                file: file.name.clone(),
                line,
            },
            at: match start {
                0 => within.into(),
                start => format!("{within}:{start}"),
            },
            says: raw.description.clone(),
        };
        Ok((file.clone(), secret, content))
    }
}

fn read(folder: &ScanFolder, name: &str, file: &File) -> Result<Vec<u8>, String> {
    std::fs::read(folder.path.join(name))
        .map_err(|why| format!("{} cannot be read: {why}", file.name))
}

/// What the scanner found in one folder, file by file.
fn secrets(
    mut found: Vec<Raw>,
    folder: &ScanFolder,
    hidden: &mut Hidden,
) -> Result<HashMap<File, Vec<Secret>>, String> {
    // It works on many files at once, and prints in the order they end.
    found.sort_by(|a, b| a.order().cmp(&b.order()));
    let mut secrets: HashMap<File, Vec<Secret>> = HashMap::new();
    for raw in &found {
        let (file, secret, content) = Secret::of(raw, folder)?;
        hidden.add(&raw.matched.value);
        let of_file = secrets.entry(file).or_default();
        if of_file.is_empty() {
            hidden.add_words(&String::from_utf8_lossy(&content));
        }
        of_file.push(secret);
    }
    Ok(secrets)
}

/// What the scanner found under one side's settings.
pub struct Run {
    found: HashMap<File, Vec<Secret>>,
    /// What it could not read, in its own words.
    pub unread: BTreeSet<String>,
}

impl Run {
    pub fn of(
        scanner: &Scanner,
        folders: &ScanFolders,
        config: &Config,
        hidden: &mut Hidden,
    ) -> Result<Self, String> {
        let mut run = Self {
            found: HashMap::new(),
            unread: BTreeSet::new(),
        };
        let mut scan = |folder: &ScanFolder| {
            let scan = scanner.scan(&folder.path, &folder.tops(), config)?;
            Ok::<_, String>((secrets(scan.found, folder, hidden)?, scan.unread))
        };
        // It takes a file for an archive by its name too, and then reads nothing of a text file.
        let mut plain = folders.beside();
        let mut unopened: HashMap<File, Vec<String>> = HashMap::new();
        for folder in folders.iter() {
            let (found, log) = scan(folder)?;
            run.found.extend(found);
            for line in log {
                let path = path_in(&line).unwrap_or_default();
                let Some((file, name, _)) = folder.file(&path) else {
                    run.unread.insert(line);
                    continue;
                };
                plain.add_as(&plain_name(name), file, &read(folder, name, file)?)?;
                unopened.entry(file.clone()).or_default().push(line);
            }
        }
        for folder in plain.iter() {
            let (mut found, log) = scan(folder)?;
            for line in log {
                let path = path_in(&line).unwrap_or_default();
                let Some((file, ..)) = folder.file(&path) else {
                    run.unread.insert(line);
                    continue;
                };
                // The content is an archive's as well, which the first look read as far as it goes.
                found.remove(file);
                run.unread.extend(unopened[file].iter().cloned());
            }
            for (file, secrets) in found {
                run.found.entry(file).or_default().extend(secrets);
            }
        }
        Ok(run)
    }

    pub fn found(&self, file: &File) -> &[Secret] {
        self.found.get(file).map_or(&[], Vec::as_slice)
    }

    /// Pairs each version of the change's files with the same files on main.
    pub fn versions(
        &self,
        project: &Project,
        contents: &Contents,
        main: &Main,
        history: &History,
    ) -> Result<Versions, String> {
        let mut versions = Versions {
            all: vec![self.version(contents.change.iter(), &main.files, &main.moved)],
            at: vec![At::WorkingCopy],
        };
        let mut seen: HashSet<&File> = history.bases.values().flatten().collect();
        seen.extend(&contents.change);
        for Written { commit, files } in &history.commits {
            let new = files.iter().filter(|file| seen.insert(*file));
            let new: Vec<&File> = new.filter(|file| !self.found(file).is_empty()).collect();
            if new.is_empty() {
                continue;
            }
            // A change that merged main since then had an older one beside it.
            let base = history.base(project, main, commit);
            let at = At::Commit(commit.clone());
            let moved = moved(project.renames(&base, &at)?);
            let version = self.version(new.into_iter(), &history.bases[&base], &moved);
            versions.all.push(version);
            versions.at.push(at);
        }
        let staged = contents.staged.iter().filter(|file| !seen.contains(file));
        let staged: Vec<&File> = staged.filter(|file| !self.found(file).is_empty()).collect();
        if !staged.is_empty() {
            let moved = moved(project.renames(&main.commit, &At::Index)?);
            let version = self.version(staged.into_iter(), &main.files, &moved);
            versions.all.push(version);
            versions.at.push(At::Index);
        }
        Ok(versions)
    }

    /// The findings in some files, beside those of the same files on main.
    fn version<'a>(
        &self,
        files: impl Iterator<Item = &'a File>,
        main: &[File],
        moved: &BTreeMap<String, String>,
    ) -> Version<Secret> {
        let on_main: HashMap<&str, &File> =
            main.iter().map(|file| (file.name.as_str(), file)).collect();
        let mut version = Version {
            found: Vec::new(),
            main: Vec::new(),
        };
        for file in files {
            version.found.extend_from_slice(self.found(file));
            let old = moved.get(&file.name).unwrap_or(&file.name);
            let old = on_main.get(old.as_str());
            let old = old.map_or(&[][..], |old| self.found(old));
            version.main.extend(old.iter().cloned().map(|mut secret| {
                secret.finding.file.clone_from(&file.name);
                secret
            }));
        }
        version
    }
}

/// The change as it is, then what its commits wrote before, then what is staged.
pub struct Versions {
    pub all: Vec<Version<Secret>>,
    pub at: Vec<At>,
}
