//! How dod runs betterleaks and reads what it says. Its report holds the secrets themselves, so it
//! goes through a pipe and never to a file, and an error names no part of it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::scanner_settings::Config;

pub struct Scanner {
    pub program: PathBuf,
    pub version: String,
}

#[derive(Deserialize)]
struct Report {
    schema_version: String,
    findings: Vec<Raw>,
    scan: End,
}

#[derive(Deserialize)]
struct End {
    state: String,
    betterleaks_version: String,
}

/// One finding as betterleaks writes it.
#[derive(Deserialize)]
pub struct Raw {
    pub rule_id: String,
    #[serde(default)]
    pub description: String,
    #[serde(rename = "match")]
    pub matched: Match,
    pub location: Location,
    /// What else its rule asks for, such as the half that proves a key.
    #[serde(default)]
    component_sets: Vec<Components>,
}

#[derive(Deserialize)]
struct Components {
    components: Vec<Raw>,
}

impl Raw {
    /// Its secret parts as findings of their own. A change may write one beside another that main
    /// has.
    fn take_parts(&mut self) -> Vec<Raw> {
        let sets = std::mem::take(&mut self.component_sets);
        let parts = sets.into_iter().flat_map(|set| set.components);
        let mut parts: Vec<Raw> = parts.filter(|part| !only_names(&part.rule_id)).collect();
        for part in &mut parts {
            part.description = format!("a part of what {} finds", self.rule_id);
        }
        parts
    }

    fn is(&self, other: &Self) -> bool {
        let place = |raw: &Self| (raw.location.start_line, raw.location.start_column);
        self.rule_id == other.rule_id
            && self.location.path == other.location.path
            && place(self) == place(other)
    }

    /// By place first, so that the report has one order.
    pub fn order(&self) -> (&str, usize, &str, &str) {
        let Location {
            path, start_line, ..
        } = &self.location;
        (path, *start_line, &self.rule_id, &self.matched.full)
    }
}

/// Whether a part says whose the secret is or where it opens a door, as a user name and a host do.
/// betterleaks tells that by the last word of the rule's name alone. Any other part counts.
fn only_names(rule: &str) -> bool {
    const NAMES: [&str; 9] = [
        "address",
        "domain",
        "host",
        "id",
        "identifier",
        "name",
        "public-key",
        "url",
        "username",
    ];
    // Some end in a number, such as `razorpay-key-id.1`.
    let rule = rule.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let ends = |name: &str| {
        rule.strip_suffix(name)
            .is_some_and(|rest| rest.ends_with('-'))
    };
    NAMES.iter().any(|name| ends(name))
}

#[derive(Deserialize)]
pub struct Match {
    #[serde(default)]
    pub full: String,
    #[serde(default)]
    pub value: String,
}

/// Lines and columns count from 1, and the last line is within the secret. A rule about a file as a
/// whole gives none.
#[derive(Deserialize)]
pub struct Location {
    pub path: String,
    #[serde(default)]
    pub start_line: usize,
    #[serde(default)]
    pub start_column: usize,
    #[serde(default)]
    pub end_line: usize,
}

pub struct Scan {
    pub found: Vec<Raw>,
    /// Its log, with a line for each file that it could not read.
    pub unread: Vec<String>,
}

/// The file that a line of its log is about, or `None` where the line names none.
pub fn path_in(line: &str) -> Option<String> {
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('=') {
        // A value with a space or a quote in it stands in quotes.
        let is_quoted = after.starts_with('"');
        let mut escaped = false;
        let ends = |byte: u8| {
            let is_end = !escaped && byte == if is_quoted { b'"' } else { b' ' };
            escaped = is_quoted && !escaped && byte == b'\\';
            is_end
        };
        let quote = usize::from(is_quoted);
        let end = after.bytes().skip(quote).position(ends);
        let end = end.map_or(after.len(), |end| end + 2 * quote);
        let (value, next) = after.split_at(end);
        if before.ends_with(" path") {
            return match is_quoted {
                true => unquoted(value),
                false => Some(value.into()),
            };
        }
        rest = next;
    }
    None
}

/// What stands in a value that Go wrote in quotes.
fn unquoted(value: &str) -> Option<String> {
    let mut all = String::new();
    let mut chars = value.strip_prefix('"')?.strip_suffix('"')?.chars();
    while let Some(next) = chars.next() {
        if next != '\\' {
            all.push(next);
            continue;
        }
        let escaped = chars.next()?;
        let mut code = |digits| {
            let digits: String = chars.by_ref().take(digits).collect();
            char::from_u32(u32::from_str_radix(&digits, 16).ok()?)
        };
        all.push(match escaped {
            'a' => '\u{7}',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\u{b}',
            'x' => code(2)?,
            'u' => code(4)?,
            'U' => code(8)?,
            quoted => quoted,
        });
    }
    Some(all)
}

/// A name under which it reads a file as plain text, unless the content is an archive's. It goes
/// by the last part of a file's name, and by a `tar` before it. Some rules go by the last part of
/// other names, so that stays.
pub fn plain_name(name: &str) -> String {
    const ARCHIVES: [&str; 17] = [
        "7z", "br", "bz2", "gz", "lz", "lz4", "mz", "rar", "s2", "sz", "tar", "tgz", "xz", "zip",
        "zst", "zstd", "zz",
    ];
    let start = name.rfind('/').map_or(0, |at| at + 1);
    let last = name[start..].rfind('.').map(|dot| start + dot);
    let is_plain = |dot: &usize| !ARCHIVES.contains(&&*name[dot + 1..].to_lowercase());
    let end = last.filter(is_plain).unwrap_or(name.len());
    let stem = name[start..end].replace('.', "_");
    format!("{}{stem}{}", &name[..start], &name[end..])
}

/// The release of the program.
pub fn version(program: &Path, at: &Path) -> Result<String, String> {
    let out = command(program, at)
        .arg("--version")
        .output()
        .map_err(|why| format!("betterleaks did not start: {why}"))?;
    let printed = String::from_utf8_lossy(&out.stdout).trim().to_string();
    match printed.split_whitespace().last() {
        Some(version) if out.status.success() => Ok(version.trim_start_matches('v').into()),
        _ => Err(plain(&out.stderr)),
    }
}

/// betterleaks with no setting of this shell. One of them would send each secret to its issuer to
/// ask whether it works.
fn command(program: &Path, at: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(at).stdin(Stdio::null());
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if text.starts_with("BETTERLEAKS_") || text.starts_with("GITLEAKS_") {
            command.env_remove(&name);
        }
    }
    command
}

impl Scanner {
    /// The settings in full, with those they extend, or betterleaks' own for no file.
    pub fn settings(&self, at: &Path, file: Option<&str>) -> Result<String, String> {
        let mut command = command(&self.program, at);
        command.args(["config", "show", "toml", "--no-color"]);
        if let Some(file) = file {
            command.args(["--config", file]);
        }
        let out = command
            .output()
            .map_err(|why| format!("betterleaks did not start: {why}"))?;
        match String::from_utf8(out.stdout) {
            Ok(settings) if out.status.success() => Ok(settings),
            _ => Err(plain(&out.stderr)),
        }
    }

    /// Scans files and folders of `at`. No mark in the code and no list of known secrets takes a
    /// finding out, since the change could bring either with the secret.
    pub fn scan(&self, at: &Path, names: &[&str], config: &Config) -> Result<Scan, String> {
        // A command line holds some two million letters on Linux, and one on macOS.
        const AT_ONCE: usize = 1000;
        let mut all = Scan {
            found: Vec::new(),
            unread: Vec::new(),
        };
        for names in names.chunks(AT_ONCE) {
            let mut command = command(&self.program, at);
            command
                .args(["filesystem", "--no-banner", "--silent", "--no-color"])
                .args(["--log-level", "warn", "--no-allow-signatures"])
                .args(["--output", "-"]);
            if let Config::File(settings) = config {
                command.arg("--config").arg(settings);
            }
            let out = command
                .arg("--")
                .args(names)
                .output()
                .map_err(|why| format!("betterleaks did not start: {why}"))?;
            let log = plain(&out.stderr);
            // It exits 1 for a finding and for a scan that broke off, so only the report tells.
            let report: Report = serde_json::from_slice(&out.stdout)
                .map_err(|_| format!("betterleaks gave no report that dod can read\n{log}"))?;
            if report.schema_version != "1" || report.scan.state != "complete" {
                return Err(format!("betterleaks did not finish\n{log}"));
            }
            if report.scan.betterleaks_version != self.version {
                return Err(format!(
                    "betterleaks {} ran in place of {}",
                    report.scan.betterleaks_version, self.version
                ));
            }
            all.found.extend(report.findings);
            let parts: Vec<Raw> = all.found.iter_mut().flat_map(Raw::take_parts).collect();
            for part in parts {
                if !all.found.iter().any(|found| found.is(&part)) {
                    all.found.push(part);
                }
            }
            let is_count = |line: &str| line.contains("leaks found");
            let unread = log.lines().filter(|line| !is_count(line));
            all.unread.extend(unread.map(String::from));
        }
        Ok(all)
    }
}

/// What it logged, without the time of day in front of each line.
fn plain(log: &[u8]) -> String {
    let log = String::from_utf8_lossy(log);
    let untimed = |line: &str| match line.split_once(' ') {
        Some((time, rest)) if time.ends_with("AM") || time.ends_with("PM") => rest.to_string(),
        _ => line.to_string(),
    };
    log.lines().map(untimed).collect::<Vec<_>>().join("\n")
}
