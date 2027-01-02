//! What dod reads from GitHub: its own releases, and for the project main's newest commit, the merge
//! rule there and the issues that the change names. It only reads, through the `curl` of this
//! computer, and sends no project content. Of a project on another host it reads its own releases
//! alone, and `plain_git` the rest.

use std::io::Write;
use std::process::{Command, Stdio};

use dod_core::Site;
use serde::{Deserialize, Serialize, Serializer, de::DeserializeOwned, de::IgnoredAny};

use crate::files::Project;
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
}

impl Gap {
    pub fn new(why: impl Into<String>, mend: &str) -> Self {
        Self {
            why: why.into(),
            mend: mend.into(),
            is_missing: false,
        }
    }

    pub fn write(&self) -> String {
        format!("{}, then run dod again", self.mend)
    }
}

/// What GitHub said, and for a project on another host what Git did.
pub struct Host {
    pub site: Site,
    pub releases: Result<Vec<String>, Gap>,
    /// The project on GitHub, as `owner/name`.
    pub repository: Option<String>,
    /// Its default branch, which is main whatever its name, and that branch's newest commit. Only
    /// the host's own word counts: whoever can push may push a branch named main.
    pub branch: Option<String>,
    pub main: Result<Branch, Gap>,
    pub rules: Result<Vec<Rule>, Gap>,
    pub answers: Vec<Answer>,
    /// When dod began to ask, in Unix milliseconds, and for how long.
    pub ran: (u64, u64),
}

#[derive(Serialize, Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

#[derive(Serialize, Deserialize)]
struct Repository {
    default_branch: String,
}

#[derive(Serialize, Deserialize)]
pub struct Branch {
    commit: Commit,
    protection: Protection,
}

#[derive(Serialize, Deserialize)]
struct Commit {
    sha: String,
}

#[derive(Serialize, Deserialize)]
struct Protection {
    /// Whether classic branch protection holds the branch. A ruleset leaves it false.
    enabled: bool,
}

impl Branch {
    /// One that Git named, which says nothing of what protects it.
    fn by_git(commit: String) -> Self {
        Self {
            commit: Commit { sha: commit },
            protection: Protection { enabled: false },
        }
    }

    pub fn newest(&self) -> &str {
        &self.commit.sha
    }

    pub fn classic(&self) -> bool {
        self.protection.enabled
    }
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

pub fn ask(project: &Project, site: Site) -> Host {
    let mut answers = Vec::new();
    let ((releases, there), ran) = timed(|| {
        let releases = releases(&mut answers);
        let there = match site {
            Site::GitHub => There::on_github(project, &mut answers),
            Site::Elsewhere => There::by_git(project, &mut answers),
        };
        (releases, there)
    });
    Host {
        site,
        releases,
        repository: there.repository,
        branch: there.branch,
        main: there.main,
        rules: there.rules,
        answers,
        ran,
    }
}

/// What the project's own host said of it.
struct There {
    repository: Option<String>,
    branch: Option<String>,
    main: Result<Branch, Gap>,
    rules: Result<Vec<Rule>, Gap>,
}

impl There {
    fn on_github(project: &Project, answers: &mut Vec<Answer>) -> Self {
        let repository = named(project);
        let branch = repository.clone().and_then(|repository| {
            let project: Repository = get(answers, &format!("repos/{repository}"))?;
            Ok(project.default_branch)
        });
        let (main, rules) = match (&repository, &branch) {
            (Ok(repository), Ok(branch)) => {
                let branch = encoded(branch);
                let main = format!("repos/{repository}/branches/{branch}");
                let rules = format!("repos/{repository}/rules/branches/{branch}?per_page=100");
                let main = get(answers, &main).and_then(|main: Branch| {
                    let hex = main.newest().bytes().all(|b| b.is_ascii_hexdigit());
                    // Git takes the name as an argument, so it has to be one of a commit.
                    let commit = hex && [40, 64].contains(&main.newest().len());
                    commit.then_some(main).ok_or_else(unreadable)
                });
                (main, get(answers, &rules))
            }
            (Err(gap), _) | (_, Err(gap)) => (Err(gap.clone()), Err(gap.clone())),
        };
        Self {
            repository: repository.ok(),
            branch: branch.ok(),
            main,
            rules,
        }
    }

    fn by_git(project: &Project, answers: &mut Vec<Answer>) -> Self {
        let (branch, main) = match plain_git::head(project, answers) {
            Ok(head) => (Some(head.branch), Ok(Branch::by_git(head.commit))),
            Err(gap) => (None, Err(gap)),
        };
        Self {
            repository: None,
            branch,
            main,
            rules: Err(Gap::new(
                "Git does not say what a merge there needs",
                "read it in the project's settings on its host",
            )),
        }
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
            Some(404 | 410) => Gap::new(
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

/// The tag of each release of dod, without drafts and trial releases.
pub fn releases(answers: &mut Vec<Answer>) -> Result<Vec<String>, Gap> {
    let releases: Vec<Release> = get(answers, &format!("repos/{DOD}/releases?per_page=100"))?;
    let out = releases.into_iter().filter(|r| !r.draft && !r.prerelease);
    Ok(out.map(|release| release.tag_name).collect())
}

/// How to name a project of GitHub as `origin`.
pub const ADDRESS: &str = "https://github.com/<owner>/<name>";

/// Where the project is, and what a person calls that host. Any address on github.com says GitHub, and
/// so does no remote `origin`, since dod then asks for that first. Where an address names no host, as
/// that of a folder, Git is what dod asks.
pub fn place(project: &Project) -> (Site, String) {
    match project.origin() {
        Some(urls) if !urls.iter().any(|url| parts(url).is_some()) => {
            let name = urls.iter().find_map(|url| host_name(url));
            (Site::Elsewhere, name.unwrap_or_else(|| "Git".into()))
        }
        _ => (Site::GitHub, "GitHub".into()),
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

/// The host in the address of a remote, and what follows it. An address may hold a password, so no
/// message quotes more of it than `host_name` gives.
fn split(url: &str) -> (String, &str) {
    let url = url.trim();
    let (host, path) = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/').unwrap_or((rest, "")),
        None => url.split_once(':').unwrap_or(("", url)),
    };
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    (host.to_ascii_lowercase(), path)
}

/// The name of the host in the address of a remote. `None` for a folder, for a host with a number of
/// IPv6, and for an address that a helper of Git reads in its own way, such as `codecommit::`.
fn host_name(url: &str) -> Option<String> {
    let (host, _) = split(url);
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    let scheme = |c: char| c.is_ascii_alphanumeric() || "+-.".contains(c);
    let has_helper = url.trim().trim_start_matches(scheme).starts_with("::");
    let is_name = !host.is_empty() && !has_helper && host.bytes().all(plain);
    is_name.then_some(host)
}

/// What follows the host in the address of a remote on github.com.
fn parts(url: &str) -> Option<&str> {
    let (host, path) = split(url);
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
    let asked = format!("{API}/{path}");
    let answer = curl(&asked);
    answers.push(Answer {
        asked,
        status: answer.as_ref().ok().map(|(status, _)| *status),
        sha256: answer.as_ref().ok().map(|(_, body)| checksum(body)),
    });
    let (status, body) = answer?;
    if status != 200 {
        return Err(refusal(status, &body));
    }
    Ok(body)
}

const LOOK: &str = "see on https://www.githubstatus.com whether GitHub works";

pub fn unreadable() -> Gap {
    Gap::new("GitHub's answer cannot be read", LOOK)
}

/// In dod's own words, since GitHub's may hold the address this computer has on the internet.
fn refusal(status: u16, body: &[u8]) -> Gap {
    #[derive(Deserialize)]
    struct Said {
        message: String,
    }
    let limited =
        serde_json::from_slice::<Said>(body).is_ok_and(|said| said.message.contains("rate limit"));
    let why = match status {
        403 | 429 if limited => "GitHub's limit of requests is used up for now".into(),
        401 if token().is_none() => "GitHub gives this only to a signed-in request (401)".into(),
        401 => "GitHub refused the token (401)".into(),
        404 => "GitHub shows nothing there, or only to a token that may read it (404)".into(),
        410 => "what was there is deleted (410)".into(),
        _ => format!("GitHub refused to answer ({status})"),
    };
    let write = match status {
        500.. => LOOK,
        _ => "set GH_TOKEN to a token that can read the project",
    };
    Gap {
        is_missing: status == 404,
        ..Gap::new(why, write)
    }
}

/// The status and body of one answer, or why none came.
fn curl(url: &str) -> Result<(u16, Vec<u8>), Gap> {
    let headers = headers()?;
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
        .args(["--write-out", "\n%{http_code}", "--", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    if let Some(mut stdin) = child.stdin.take() {
        // A curl that ended before it read this says why by itself.
        stdin.write_all(headers.as_bytes()).ok();
    }
    let out = child.wait_with_output().map_err(failed)?;
    if !out.status.success() {
        return Err(no_answer(out.status.code().unwrap_or_default()));
    }
    let code = out.stdout.iter().rposition(|b| *b == b'\n');
    let (body, code) = out.stdout.split_at(code.unwrap_or_default());
    let code = std::str::from_utf8(code)
        .ok()
        .and_then(|c| c.trim().parse().ok());
    Ok((code.ok_or_else(unreadable)?, body.to_vec()))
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

/// The token, and the name it stands under.
fn token() -> Option<(&'static str, String)> {
    TOKENS.into_iter().find_map(|name| {
        let token = std::env::var(name).ok().filter(|token| !token.is_empty());
        Some((name, token?))
    })
}

/// Curl's settings, which it reads from its input, since any program on this computer can read
/// another one's arguments and a token must not stand there.
fn headers() -> Result<String, Gap> {
    let mut headers = String::from(
        "header = \"Accept: application/vnd.github+json\"\n\
         header = \"X-GitHub-Api-Version: 2022-11-28\"\n",
    );
    if let Some((name, token)) = token() {
        // A quote or a new line would end the header and set something else of curl.
        if !token
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b"\"\\".contains(&b))
        {
            return Err(Gap::new(
                format!("{name} holds no token of GitHub"),
                &format!("set {name} to a token that can read the project"),
            ));
        }
        headers.push_str(&format!("header = \"Authorization: Bearer {token}\"\n"));
    }
    Ok(headers)
}

#[cfg(test)]
mod tests {
    use super::*;

    // WRK-4: a terminal shows the name of the host in an address and nothing else of it. Here a password
    // stands wherever an address may hold one.
    #[test]
    fn wrk_4_only_the_name_of_the_host_is_shown_of_an_address() {
        let shows = |url: String, host: &str| {
            let name = host_name(&url);
            assert_eq!(name, Some(host.to_ascii_lowercase()), "{url}");
        };
        for host in [
            "bitbucket.org",
            "Git.Example.com",
            "build_host-2",
            "10.0.0.7",
        ] {
            for path in ["", "/", "/sample/sample.git", "/~hunter2/a:b@c::d"] {
                for (scheme, port) in [
                    ("https", ""),
                    ("http", ":8080"),
                    ("ssh", ""),
                    ("ssh", ":7999"),
                    ("git+ssh", ":22"),
                ] {
                    for signed_in in [
                        "",
                        "git@",
                        "hunter2@",
                        ":hunter2@",
                        "someone:hunter2@",
                        "someone:hun@ter:2@",
                        "someone:hun::ter2@",
                        "someone@example.com:hunter%2F2@",
                    ] {
                        shows(format!("{scheme}://{signed_in}{host}{port}{path}"), host);
                    }
                }
                for signed_in in ["", "git@", "hunter2@"] {
                    shows(format!("{signed_in}{host}:{path}"), host);
                }
            }
        }
    }

    #[test]
    fn wrk_4_an_address_with_no_name_of_a_host_shows_nothing() {
        for url in [
            "",
            "/srv/git/sample.git",
            "../sample.git",
            "/srv/hunter2:a/sample.git",
            "file:///srv/git/sample.git",
            "https://[2001:db8::1]:8443/sample.git",
            "codecommit::eu-west-1://someone@sample",
            "ext::ssh -i hunter2 someone@example.com",
            "https://\u{1b}[31mexample.com/sample.git",
        ] {
            assert_eq!(host_name(url), None, "{url}");
        }
    }
}
