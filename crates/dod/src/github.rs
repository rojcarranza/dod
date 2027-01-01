//! What dod reads from GitHub: its own newest release, and for the project the merge rule on main and
//! the issues that the change names. It only reads, through the `curl` of this computer, and sends no
//! project content. `plain_git` reads main, on GitHub too, and of a project on another host nothing
//! else is read.
//!
//! GitHub allows an address 60 questions an hour to its API without a sign-in, and a whole office may
//! share one address. Neither the page of the newest release nor plain Git counts among them.

use std::io::Write;
use std::process::{Command, Stdio};

use dod_core::Site;
use dod_core::commit_day;
use serde::{Deserialize, Serialize, Serializer, de::DeserializeOwned, de::IgnoredAny};

use crate::files::Project;
use crate::marked::written;
use crate::plain_git;
use crate::report::{checksum, timed};

const API: &str = "https://api.github.com";
/// Where dod's own releases are.
const DOD: &str = "rojcarranza/dod";
/// Where a token may stand, the first one set winning, as for GitHub's own `gh`.
const TOKENS: [&str; 2] = ["GH_TOKEN", "GITHUB_TOKEN"];

/// One answer, so that two reports can be held beside each other.
#[derive(Clone, Serialize, Deserialize)]
pub struct Answer {
    pub asked: String,
    /// `None` when no answer came.
    pub status: Option<u16>,
    /// Of what dod read in the answer. GitHub's own words also hold times, counts and the rights of
    /// whoever asks, so two computers never get the same ones. Of all of it where dod could not
    /// read it, and where it is a file.
    pub sha256: Option<String>,
}

/// Why something is not known, and what to do about it.
#[derive(Clone)]
pub struct Gap {
    pub why: String,
    pub mend: String,
    /// Whether GitHub said that nothing is there.
    pub is_missing: bool,
    /// Whether GitHub answers nobody who asks as this computer does, whatever is asked: its limit is
    /// used up, or it takes no such sign-in.
    pub is_refused: bool,
}

impl Gap {
    pub fn new(why: impl Into<String>, mend: &str) -> Self {
        Self {
            why: why.into(),
            mend: mend.into(),
            is_missing: false,
            is_refused: false,
        }
    }

    pub fn write(&self) -> String {
        format!("{}, then run dod again", self.mend)
    }
}

/// What GitHub said, and for a project on another host what Git did.
pub struct Host {
    pub site: Site,
    /// The tag of dod's newest release, or `None` where none is out.
    pub release: Result<Option<String>, Gap>,
    /// The project on GitHub, as `owner/name`.
    pub repository: Option<String>,
    /// Its default branch, which is main whatever its name, and that branch's newest commit. Only
    /// the host's own word counts: whoever can push may push a branch named main.
    pub branch: Option<String>,
    pub main: Result<String, Gap>,
    pub rules: Result<Vec<Rule>, Gap>,
    /// Whether classic protection holds the branch. Only asked where the rulesets lack something.
    pub is_classic: bool,
    pub answers: Vec<Answer>,
    /// How many of the answers came for Proven merge, and not for an issue.
    pub came: usize,
    /// When dod began to ask for these, in Unix milliseconds, and for how long it asked.
    pub ran: (u64, u64),
}

#[derive(Serialize, Deserialize)]
struct Branch {
    protection: Protection,
}

#[derive(Serialize, Deserialize)]
struct Protection {
    /// Whether classic branch protection holds the branch. A ruleset leaves it false.
    enabled: bool,
}

/// One rule of the active rulesets that hold the branch.
#[derive(Serialize, Deserialize)]
pub struct Rule {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub parameters: Parameters,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Parameters {
    #[serde(rename = "strict_required_status_checks_policy")]
    pub up_to_date: bool,
    #[serde(rename = "required_status_checks")]
    pub checks: Vec<Required>,
}

#[derive(Serialize, Deserialize)]
pub struct Required {
    pub context: String,
}

/// Asks for what costs none of the questions that GitHub counts: dod's newest release, and main. The
/// merge rule waits for `ask_rules`.
pub fn ask(project: &Project) -> Host {
    let site = site(project);
    let mut answers = Vec::new();
    let ((release, repository, head), ran) = timed(|| {
        let release = release(&mut answers);
        let (repository, head) = match site {
            Site::GitHub => match named(project) {
                Ok(repository) => {
                    let head = token()
                        .and_then(|token| plain_git::on_github(&repository, token, &mut answers));
                    (Some(repository), head)
                }
                Err(gap) => (None, Err(gap)),
            },
            Site::Elsewhere => (None, plain_git::of_origin(project, &mut answers)),
        };
        (release, repository, head)
    });
    let (branch, main) = match head {
        Ok(head) => (Some(head.branch), Ok(head.commit)),
        Err(gap) => (None, Err(gap)),
    };
    let rules = match site {
        // Without main nobody looks at its rule, and the gap of main says why.
        Site::GitHub => Ok(Vec::new()),
        Site::Elsewhere => Err(Gap::new(
            "Git does not say what a merge there needs",
            "read it in the project's settings on its host",
        )),
    };
    Host {
        site,
        release,
        repository,
        branch,
        main,
        rules,
        is_classic: false,
        came: came(&answers),
        answers,
        ran,
    }
}

impl Host {
    /// Asks GitHub for the rules on main. They refuse nothing, so the issues come before them, and
    /// where GitHub already `refused` to answer it is not asked again. `lacks` is whether these
    /// rulesets leave something open, which classic protection may hold.
    pub fn ask_rules(&mut self, refused: Option<&Gap>, lacks: impl FnOnce(&[Rule]) -> bool) {
        let (Some(repository), Some(branch)) = (&self.repository, &self.branch) else {
            return;
        };
        if let Some(gap) = refused {
            self.rules = Err(gap.clone());
            return;
        }
        let branch = encoded(branch);
        let before = came(&self.answers);
        let answers = &mut self.answers;
        let (rules, (_, took)) = timed(|| {
            let rules = format!("repos/{repository}/rules/branches/{branch}?per_page=100");
            let rules: Vec<Rule> = get(answers, &rules)?;
            let is_classic = lacks(&rules) && {
                let main: Branch = get(answers, &format!("repos/{repository}/branches/{branch}"))?;
                main.protection.enabled
            };
            Ok((rules, is_classic))
        });
        self.rules = rules.map(|(rules, is_classic)| {
            self.is_classic = is_classic;
            rules
        });
        self.came += came(&self.answers) - before;
        self.ran.1 += took;
    }
}

#[derive(Serialize, Deserialize)]
struct Issue {
    number: u64,
    /// `null` for an issue with no text.
    body: Option<String>,
    /// GitHub counts pull requests among the issues, and marks them by this.
    #[serde(serialize_with = "is_there")]
    pull_request: Option<IgnoredAny>,
}

fn is_there<S: Serializer>(mark: &Option<IgnoredAny>, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_bool(mark.is_some())
}

/// The text of an issue of the project, or `None` where the number is a pull request's.
pub fn issue(
    answers: &mut Vec<Answer>,
    repository: &str,
    number: u64,
) -> Result<Option<String>, Gap> {
    let issue = get(answers, &format!("repos/{repository}/issues/{number}"));
    let issue: Issue = issue.map_err(|gap| {
        match answers.last().and_then(|answer| answer.status) {
            // The project itself was read, so more often the number is wrong than the token.
            Some(404 | 410) if !gap.is_refused => Gap::new(
                gap.why,
                "name an issue that is there, or set GH_TOKEN to a token that can read the issues",
            ),
            _ => gap,
        }
    })?;
    // GitHub sends a question about an issue that was moved on to where it is now.
    if issue.number != number {
        return Err(Gap::new(
            "it was moved to another project",
            "name an issue of this project",
        ));
    }
    let is_issue = issue.pull_request.is_none();
    Ok(is_issue.then(|| issue.body.unwrap_or_default()))
}

/// How many answers came.
pub fn came(answers: &[Answer]) -> usize {
    let came = answers.iter().filter(|answer| answer.status.is_some());
    came.count()
}

/// The tag of the release of dod that GitHub calls the latest, which is never a draft or a trial
/// release, or `None` where none is out. GitHub sends the question on to the page of that release,
/// and to the list where there is none.
pub fn release(answers: &mut Vec<Answer>) -> Result<Option<String>, Gap> {
    let asked = format!("https://github.com/{DOD}/releases/latest");
    let said = curl(&asked, &["--head", "--output", "/dev/null"], "");
    let read = said.as_ref().map_err(Gap::clone).and_then(|said| {
        if said.status != 200 {
            return Err(page_refusal(said.status));
        }
        let page = said.address.strip_prefix("https://github.com/");
        let page = page.and_then(|page| page.split_once("/releases"));
        match page.ok_or_else(unreadable)?.1 {
            "" => Ok(None),
            tag => match tag.strip_prefix("/tag/") {
                Some(tag) if !tag.is_empty() => Ok(Some(tag.to_string())),
                _ => Err(unreadable()),
            },
        }
    });
    answers.push(Answer {
        asked,
        status: said.as_ref().ok().map(|said| said.status),
        sha256: said.as_ref().ok().map(|said| match &read {
            Ok(tag) => checksum(tag.as_deref().unwrap_or_default().as_bytes()),
            Err(_) => checksum(said.address.as_bytes()),
        }),
    });
    read
}

/// The same as `refusal`, of a page that takes no token.
fn page_refusal(status: u16) -> Gap {
    let write = match status {
        403 | 429 => "wait some minutes",
        _ => LOOK,
    };
    Gap {
        is_refused: [403, 429].contains(&status),
        ..Gap::new(format!("GitHub refused to answer ({status})"), write)
    }
}

/// How to name a project of GitHub as `origin`.
pub const ADDRESS: &str = "https://github.com/<owner>/<name>";

/// Where the project is. Any address on github.com says GitHub, and so does no remote `origin`,
/// since dod then asks for that first.
fn site(project: &Project) -> Site {
    match project.origin() {
        Some(urls) if !urls.iter().any(|url| parts(url).is_some()) => Site::Elsewhere,
        _ => Site::GitHub,
    }
}

/// The project on GitHub that `origin` names.
fn named(project: &Project) -> Result<String, Gap> {
    let urls = project.origin().ok_or_else(|| {
        let write = format!("run `git remote add origin {ADDRESS}`");
        Gap::new("there is no remote named origin", &write)
    })?;
    urls.iter().find_map(|url| repository(url)).ok_or_else(|| {
        let write =
            format!("name the project on github.com, as in `git remote set-url origin {ADDRESS}`");
        Gap::new("the remote origin is no repository on github.com", &write)
    })
}

/// What follows the host in the address of a remote on github.com. An address may hold a password,
/// so no message quotes it.
fn parts(url: &str) -> Option<&str> {
    let url = url.trim();
    let (host, path) = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/').unwrap_or((rest, "")),
        None => url.split_once(':').unwrap_or(("", url)),
    };
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host).to_ascii_lowercase();
    let known = ["github.com", "www.github.com", "ssh.github.com"].contains(&host.as_str());
    known.then_some(path)
}

/// `owner/name` from the address of a remote on github.com.
fn repository(url: &str) -> Option<String> {
    let path = parts(url)?.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let plain = |part: &str| {
        let letter = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
        !["", ".", ".."].contains(&part) && part.bytes().all(letter)
    };
    match path.split_once('/') {
        Some((owner, name)) if plain(owner) && plain(name) => Some(format!("{owner}/{name}")),
        _ => None,
    }
}

/// A branch's name as one part of an address.
pub fn encoded(name: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-~".contains(&b);
    name.bytes()
        .map(|b| match plain(b) {
            true => char::from(b).to_string(),
            false => format!("%{b:02X}"),
        })
        .collect()
}

pub fn get<T>(answers: &mut Vec<Answer>, path: &str) -> Result<T, Gap>
where
    T: DeserializeOwned + Serialize,
{
    let body = body(answers, path)?;
    let read: T = serde_json::from_slice(&body).map_err(|_| unreadable())?;
    let text = serde_json::to_vec(&read).map_err(|_| unreadable())?;
    if let Some(answer) = answers.last_mut() {
        answer.sha256 = Some(checksum(&text));
    }
    Ok(read)
}

/// What GitHub answered, as it came.
pub fn body(answers: &mut Vec<Answer>, path: &str) -> Result<Vec<u8>, Gap> {
    let (status, body) = one(answers, path)?;
    if status == 200 {
        return Ok(body);
    }
    if !is_limit(status, &body) {
        return Err(refusal(status));
    }
    Err(used_up(renewal(answers)))
}

/// One question to the API, whatever the status of its answer.
fn one(answers: &mut Vec<Answer>, path: &str) -> Result<(u16, Vec<u8>), Gap> {
    let asked = format!("{API}/{path}");
    let said = headers().and_then(|headers| curl(&asked, &[], &headers));
    answers.push(Answer {
        asked,
        status: said.as_ref().ok().map(|said| said.status),
        sha256: said.as_ref().ok().map(|said| checksum(&said.body)),
    });
    said.map(|said| (said.status, said.body))
}

const LOOK: &str = "see on https://www.githubstatus.com whether GitHub works";

pub fn unreadable() -> Gap {
    Gap::new("GitHub's answer cannot be read", LOOK)
}

const A_TOKEN: &str = "set GH_TOKEN to a token that can read the project";

/// In dod's own words, since GitHub's may hold the address this computer has on the internet.
fn refusal(status: u16) -> Gap {
    let why = match status {
        401 if !has_token() => "GitHub gives this only to a signed-in request (401)".into(),
        401 => "GitHub refused the token (401)".into(),
        404 => "GitHub shows nothing there, or only to a token that may read it (404)".into(),
        410 => "what was there is deleted (410)".into(),
        _ => format!("GitHub refused to answer ({status})"),
    };
    let write = match status {
        500.. => LOOK,
        _ => A_TOKEN,
    };
    Gap {
        is_missing: status == 404,
        is_refused: [401, 403, 429].contains(&status),
        ..Gap::new(why, write)
    }
}

/// GitHub has more than one limit, and answers each with one of two statuses.
fn is_limit(status: u16, body: &[u8]) -> bool {
    #[derive(Deserialize)]
    struct Said {
        message: String,
    }
    let said = || serde_json::from_slice::<Said>(body);
    [403, 429].contains(&status) && said().is_ok_and(|said| said.message.contains("rate limit"))
}

/// `renewal` is when the limit renews, as a report names it. Without one it is not the limit of an
/// hour, or GitHub did not say.
fn used_up(renewal: Option<String>) -> Gap {
    let (renews, wait) = match renewal {
        Some(time) => (
            format!(", and renews at {time}"),
            format!("wait until {time}"),
        ),
        None => (String::new(), "wait some minutes".into()),
    };
    let write = match has_token() {
        true => wait,
        false => format!("{wait}, or {A_TOKEN}"),
    };
    let why = format!("GitHub's limit of requests is used up for now{renews}");
    Gap {
        is_refused: true,
        ..Gap::new(why, &write)
    }
}

/// When GitHub counts from nothing again, where the questions of this hour are used up. This answer
/// counts for no limit.
fn renewal(answers: &mut Vec<Answer>) -> Option<String> {
    #[derive(Serialize, Deserialize)]
    struct Limits {
        resources: Resources,
    }
    #[derive(Serialize, Deserialize)]
    struct Resources {
        core: Core,
    }
    #[derive(Serialize, Deserialize)]
    struct Core {
        remaining: u64,
        /// In seconds from the start of 1970.
        reset: u64,
    }
    let (status, body) = one(answers, "rate_limit").ok()?;
    let core = serde_json::from_slice::<Limits>(&body).ok()?.resources.core;
    (status == 200 && core.remaining == 0).then(|| time(core.reset))
}

/// A minute in UTC, since a report is read elsewhere too. No earlier than the second it is given.
fn time(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60);
    let (hour, minute) = (minutes / 60 % 24, minutes % 60);
    format!(
        "{} {hour:02}:{minute:02} UTC",
        written(commit_day(minutes * 60))
    )
}

/// One answer of GitHub, with the address that it came from in the end.
struct Said {
    status: u16,
    address: String,
    body: Vec<u8>,
}

/// One answer, or why none came.
fn curl(url: &str, more: &[&str], settings: &str) -> Result<Said, Gap> {
    let failed = |why: std::io::Error| match why.kind() {
        std::io::ErrorKind::NotFound => Gap::new("curl is not on the search path", "install curl"),
        _ => Gap::new(format!("curl did not start: {why}"), "mend curl"),
    };
    // `--disable` has to come first. It leaves the settings of whoever runs dod out. GitHub sends
    // a project's old name on to its new one, which `--location` follows.
    let mut child = Command::new("curl")
        .args(["--disable", "--silent", "--location"])
        .args(["--proto", "=https", "--connect-timeout", "5"])
        .args(["--max-time", "20", "--config", "-"])
        .args(more)
        .args(["--write-out", "\n%{http_code} %{url_effective}", "--", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    if let Some(mut stdin) = child.stdin.take() {
        // A curl that ended before it read this says why by itself.
        stdin.write_all(settings.as_bytes()).ok();
    }
    let out = child.wait_with_output().map_err(failed)?;
    if !out.status.success() {
        return Err(no_answer(out.status.code().unwrap_or_default()));
    }
    let end = out.stdout.iter().rposition(|b| *b == b'\n');
    let (body, end) = out.stdout.split_at(end.unwrap_or_default());
    let end = std::str::from_utf8(end).ok();
    let (status, address) = end
        .and_then(|end| end.trim().split_once(' '))
        .ok_or_else(unreadable)?;
    Ok(Said {
        status: status.parse().map_err(|_| unreadable())?,
        address: address.into(),
        body: body.to_vec(),
    })
}

/// Why curl failed, from its exit code. Its own words would print a proxy's address, and that may
/// hold a password.
fn no_answer(code: i32) -> Gap {
    let (why, write) = match code {
        5 | 97 => (
            "the proxy cannot be used",
            "correct the proxy in this computer's settings",
        ),
        6 => ("its name cannot be looked up", "connect to a network"),
        7 => ("no connection can be made", "connect to a network"),
        28 => ("it took too long", "connect to a faster network"),
        35 | 60 => (
            "no secure connection can be made",
            "have curl trust the certificates of this network",
        ),
        _ => ("curl failed", "find out why curl fails"),
    };
    Gap::new(format!("GitHub gave no answer: {why} (curl {code})"), write)
}

/// Keeps the token out of what a program that runs code of the change is given.
pub fn without_token(command: &mut Command) -> &mut Command {
    for name in TOKENS {
        command.env_remove(name);
    }
    command
}

/// A token, and the name it stands under.
pub struct Token {
    pub name: &'static str,
    value: String,
}

fn set() -> Option<Token> {
    TOKENS.into_iter().find_map(|name| {
        let value = std::env::var(name).ok().filter(|token| !token.is_empty())?;
        Some(Token { name, value })
    })
}

fn has_token() -> bool {
    set().is_some()
}

/// The token, where it is one. A quote or a new line would end what curl or Git is told and set
/// something else there.
fn token() -> Result<Option<Token>, Gap> {
    let is_letter = |b: u8| b.is_ascii_graphic() && !b"\"\\".contains(&b);
    match set() {
        Some(Token { name, value }) if !value.bytes().all(is_letter) => Err(Gap::new(
            format!("{name} holds no token of GitHub"),
            &format!("set {name} to a token that can read the project"),
        )),
        token => Ok(token),
    }
}

/// Curl's settings, which it reads from its input, since any program on this computer can read
/// another one's arguments and a token must not stand there.
fn headers() -> Result<String, Gap> {
    let mut headers = String::from(
        "header = \"Accept: application/vnd.github+json\"\n\
         header = \"X-GitHub-Api-Version: 2022-11-28\"\n",
    );
    if let Some(Token { value, .. }) = token()? {
        headers.push_str(&format!("header = \"Authorization: Bearer {value}\"\n"));
    }
    Ok(headers)
}
