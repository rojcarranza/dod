//! Where a link of the project leads, on either side. dod follows it from one tracked file to the
//! next and never on the disk, so nothing outside the project is read, and main's links lead to
//! main's files.

use std::collections::HashMap;

use crate::contents::{File, Reader};

/// As many as Linux follows on the way to one file. Links may lead round in a ring.
const MOST: usize = 40;

pub struct Links<'a> {
    files: HashMap<&'a str, &'a File>,
}

impl<'a> Links<'a> {
    pub fn of(files: &'a [File]) -> Self {
        let files = files.iter().map(|file| (file.name.as_str(), file));
        Self {
            files: files.collect(),
        }
    }

    /// The tracked file that a link leads to in the end, or `None` where there is none.
    pub fn end(&self, link: &File, reader: &mut Reader) -> Result<Option<&'a File>, String> {
        let parts = |path: &str| -> Vec<String> { path.rsplit('/').map(String::from).collect() };
        let mut left = parts(&link.name);
        let mut at: Vec<String> = Vec::new();
        let mut followed = 0;
        while let Some(part) = left.pop() {
            match part.as_str() {
                "" | "." => continue,
                ".." if at.pop().is_none() => return Ok(None),
                ".." => continue,
                _ => at.push(part),
            }
            let Some(file) = self.files.get(at.join("/").as_str()) else {
                continue;
            };
            if !file.is_link {
                return Ok(left.is_empty().then_some(*file));
            }
            let to = reader.read(file)?;
            let to = String::from_utf8_lossy(&to);
            followed += 1;
            if followed > MOST || to.starts_with('/') {
                return Ok(None);
            }
            at.pop();
            left.extend(parts(&to));
        }
        Ok(None)
    }
}
