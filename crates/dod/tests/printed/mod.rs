//! What the report must never print: a secret, or a piece of one that another tool quotes.

use crate::common::*;
use crate::json::{check_of, with_json};
use crate::opened::Opened;
use crate::shell_tools::shell_pins;
use crate::{aws_key, other_token, token};

/// Runs dod, and looks for the texts in all that it prints, in the JSON, in the report that it
/// keeps and in each part that `dod show` opens of it (RPT-1).
fn printed_nowhere(sample: &Sample, texts: &[&str]) -> (Run, serde_json::Value) {
    let (run, report) = with_json(sample, &["check"]);
    let json = report.to_string();
    for text in texts {
        assert!(!run.out.contains(text), "{}", run.out);
        assert!(!json.contains(text), "{json}");
    }

    let kept = sample.root.with_extension("github").join("cache/dod");
    let kept = std::fs::read_dir(kept).unwrap().next().unwrap().unwrap();
    let kept = std::fs::read_to_string(kept.path()).unwrap();
    let numbers = 1..=report["issues"].as_array().unwrap().len();
    let parts = numbers.map(|number| number.to_string());
    let parts = parts.chain(["all", "noted", "rules", "handover"].map(String::from));
    let mut shown = vec![crate::common::run(&sample.root, &["show"], &[])];
    shown.extend(parts.map(|part| crate::common::run(&sample.root, &["show", &part], &[])));
    for text in texts {
        assert!(!kept.contains(text), "{kept}");
        for shown in &shown {
            shown.ended(0);
            assert!(!shown.out.contains(text), "{}", shown.out);
        }
    }
    (run, report)
}

// Row Secrets, and the build plan's "without being printed". rustfmt quotes the line that each
// secret stands on, a private key over several lines and a token that is encoded among them. The
// rule file's check quotes a changed block.
#[test]
fn a_planted_secret_refuses_and_is_printed_nowhere() {
    // In parts for the same reason as the tokens.
    let key_line = [
        "MIIEpAIBAAKC",
        "AQEA7bq9Zx7L",
        "mN2vBtR5yUwE",
        "aSdFgHjKl8Po",
    ]
    .concat();
    let kind = "RSA PRIVATE KEY";
    let key = format!("-----BEGIN {kind}-----\n{key_line}\n{key_line}\n-----END {kind}-----");
    // `TOKEN=` and the token, in base64.
    let encoded = base64(&format!("TOKEN={}", token()));
    let code = format!(
        "{UNFORMATTED}pub const  TOKEN:&str=\"{}\";\npub const  KEY:&str=\"{key}\";\npub const  MORE:&str=\"{encoded}\";\n",
        other_token()
    );
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    let block = format!(
        "<!-- dod:standard start -->\nSign in with {}\n<!-- dod:standard end -->\n",
        token()
    );
    sample.commit(&[("src/lib.rs", &code), ("AGENTS.md", &block)]);
    let texts = [token(), other_token(), key_line, encoded];
    let (run, report) = printed_nowhere(&sample, &texts.each_ref().map(String::as_str));
    run.expect(1, "      [left out, since AGENTS.md holds a secret]");
    run.expect(1, "    [left out, since src/lib.rs holds a secret]");
    let says = "Identified a Private Key, which may compromise";
    run.opens_as(1, "src/lib.rs:3", "private-key", says);
    let secrets = check_of(&report, "secrets", "betterleaks");
    assert_eq!(secrets["result"], "fail", "{}", run.out);
    let saw = secrets["fix"]["saw"].as_str().unwrap();
    for place in [
        "AGENTS.md:2 (github-pat)",
        "src/lib.rs:2 (github-pat)",
        "src/lib.rs:3 (private-key)",
        "src/lib.rs:7 (github-pat)",
    ] {
        assert!(saw.contains(place), "no {place} in {saw}");
    }
}

// betterleaks knows this key by its name and says nothing of the other half, so no list of what it
// found can tell what else a tool quotes.
#[test]
fn a_half_of_a_key_that_the_scanner_passes_over_is_not_printed() {
    let [name, proof] = aws_key();
    let code = format!("pub const  KEY:(&str,&str)=(\"{name}\",\"{proof}\");\n");
    let sample = Sample::package(&[("src/lib.rs", &code)]);
    let (run, _) = printed_nowhere(&sample, &[&name, &proof]);
    run.opens(1, "src/lib.rs:1", "aws-access-token");
    run.expect(1, "    [left out, since src/lib.rs holds a secret]");
}

// The release rule prints what the notes say of crash reports, and no scanner names this half.
#[test]
fn a_stated_line_beside_a_secret_is_not_printed() {
    let [name, proof] = aws_key();
    let notes = format!(
        "# 1.1.0\n\nCrash reports reach the store with {name}.\nIts proof for crash reports is {proof}.\n"
    );
    let sample = Sample::beside(
        &[("VERSION", "1.0.0\n")],
        &[("VERSION", "1.1.0\n"), ("docs/releases/1.1.0.md", &notes)],
    );
    let (run, _) = printed_nowhere(&sample, &[&name, &proof]);
    let left_out = "[left out, since docs/releases/1.1.0.md holds a secret]";
    run.expect(1, &format!("release: stated: {left_out}"));
}

// clippy cuts a long line short, and what is left of the secret is not the text that was found.
#[test]
fn a_piece_of_a_secret_is_not_printed() {
    let claims: String = (0..40)
        .map(|at| format!("\"claim{at}\":\"{}\",", at * 7919))
        .collect();
    let part = |text: &str| base64(text).trim_end_matches('=').to_string();
    let signature = "Zy8xW6vU4tS2rQ0pO9nM7lK5jH3gF1eD2cB4aZ6yX8w";
    let session = [
        part("{\"alg\":\"HS256\",\"typ\":\"JWT\"}"),
        part(&format!("{{{claims}\"sub\":\"1\"}}")),
        signature.into(),
    ]
    .join(".");
    let code = format!(
        "pub fn session() -> String {{\n    let session = \"{session}\"; return session.to_string();\n}}\n"
    );
    let sample = Sample::package(&[("src/lib.rs", &code)]);
    let (run, _) = printed_nowhere(&sample, &[&signature[signature.len() - 12..]]);
    run.opens(1, "src/lib.rs:2", "clippy::needless_return");
    run.expect(1, "    [left out, since src/lib.rs holds a secret]");
}

// What reads TOML quotes the line that it stops at. No scanner has run then.
#[test]
fn a_line_that_dod_cannot_read_is_named_and_not_printed() {
    let broken = format!("[tools]\nTOKEN = {}\n", token());
    let sample = Sample::package(&[("mise.toml", &broken), ("src/lib.rs", FORMATTED)]);
    let (run, _) = printed_nowhere(&sample, &[&token()]);
    let start = "secrets: not run: mise.toml cannot be read: line 2: ";
    assert!(run.out.contains(start), "{}", run.out);

    // dod reads the version in this file, and cargo reads it too.
    let [name, proof] = aws_key();
    let broken = format!("{MANIFEST}[package.metadata]\nkey = \"{name}\"\nproof = {proof}\n");
    let sample = Sample::package(&[("Cargo.toml", &broken), ("src/lib.rs", FORMATTED)]);
    let (run, _) = printed_nowhere(&sample, &[&name, &proof]);
    let start = "release: not run: Cargo.toml cannot be read: line ";
    assert!(run.out.contains(start), "{}", run.out);
    run.expect(1, "    [left out, since Cargo.toml holds a secret]");

    let broken = format!("[[rules]]\nid = \"a\"\nregex = '''({}'''\n", token());
    let sample = Sample::new(&[(".betterleaks.toml", &broken)]);
    let (run, _) = printed_nowhere(&sample, &[&token()]);
    run.expect(
        1,
        "  write: mend what `betterleaks config check .betterleaks.toml` names",
    );
}

// The tools read the working copy. An edit that Git is told to pass over is the project's to keep,
// so it refuses nothing, and it is no more to be printed than another.
#[test]
fn a_secret_that_only_the_working_copy_holds_is_not_printed() {
    let sample = Sample::package(&[("src/lib.rs", FORMATTED)]);
    sample.git(&["update-index", "--assume-unchanged", "src/lib.rs"]);
    let [name, proof] = aws_key();
    let code = format!("pub const  KEY:(&str,&str)=(\"{name}\",\"{proof}\");\n");
    sample.write("src/lib.rs", code);
    let (run, report) = printed_nowhere(&sample, &[&name, &proof]);
    run.expect(1, "    [left out, since src/lib.rs holds a secret]");
    assert_eq!(
        check_of(&report, "secrets", "betterleaks")["result"],
        "pass"
    );
}

// clippy names the link that it was given, and rustfmt the file that the link leads to.
#[test]
fn a_secret_behind_a_link_is_not_printed() {
    let [name, proof] = aws_key();
    let code = format!("pub fn  key()->[&'static str;2]{{ return [\"{name}\",\"{proof}\"]; }}\n");
    let sample = Sample::package(&[("shared/keys.txt", &code)]);
    std::fs::create_dir(sample.root.join("src")).unwrap();
    std::os::unix::fs::symlink("../shared/keys.txt", sample.root.join("src/lib.rs")).unwrap();
    sample.commit(&[]);
    let (run, _) = printed_nowhere(&sample, &[&name, &proof]);
    run.opens(1, "src/lib.rs:1", "clippy::needless_return");
    for file in ["src/lib.rs", "shared/keys.txt"] {
        run.expect(1, &format!("    [left out, since {file} holds a secret]"));
    }
}

// shfmt judges a script that moved at its place on main too, for the settings there, and names that.
#[test]
fn a_secret_in_a_script_that_moved_is_not_printed() {
    let [name, proof] = aws_key();
    let settings =
        "root = true\n[*]\nindent_style = space\nindent_size = 4\n[scripts/**]\nindent_size = 2\n";
    let steps = |more: &str| {
        let steps: String = (0..20).map(|at| format!("echo step {at}\n")).collect();
        format!("#!/bin/sh\n{steps}if true; then\n{more}fi\n")
    };
    let pins = shell_pins();
    let sample = Sample::beside(
        &[
            (".tool-versions", &pins),
            (".editorconfig", settings),
            ("scripts/run.sh", &steps("  echo last\n")),
        ],
        &[],
    );
    sample.git(&["rm", "--quiet", "scripts/run.sh"]);
    let keys = format!("    echo {name}\n    echo {proof}\n");
    sample.commit(&[("bin/go.sh", &steps(&keys))]);
    let (run, _) = printed_nowhere(&sample, &[&name, &proof]);
    run.expect(
        1,
        "  saw: under main's settings, shfmt would change bin/go.sh",
    );
    run.expect(1, "    [left out, since bin/go.sh holds a secret]");
}

// The compiler gives this error no code of its own, and its words quote the number.
#[test]
fn a_secret_that_an_error_quotes_is_not_printed() {
    let [name, proof] = aws_key();
    let code = format!("pub const KEY: &str = \"{name}\";\npub const PROOF: u8 = 1{proof};\n");
    let sample = Sample::package(&[("src/lib.rs", &code)]);
    let (run, _) = printed_nowhere(&sample, &[&name, &proof]);
    run.opens(1, "src/lib.rs:2", "");
}

// What a build script prints names no file that it read, and cargo sets each line in from the left.
#[test]
fn a_key_that_a_build_prints_is_not_printed() {
    let line = [
        "MIIEpAIBAAKC",
        "AQEA7bq9Zx7L",
        "mN2vBtR5yUwE",
        "aSdFgHjKl8Po",
    ]
    .concat();
    let kind = "RSA PRIVATE KEY";
    let key = format!("-----BEGIN {kind}-----\n{line}\n{line}\n-----END {kind}-----\n");
    let build = "fn main() {\n    panic!(\"{}\", include_str!(\"key.pem\"));\n}\n";
    let sample = Sample::package(&[
        ("src/lib.rs", FORMATTED),
        ("key.pem", &key),
        ("build.rs", build),
    ]);
    let (run, _) = printed_nowhere(&sample, &[&line]);
    assert!(run.out.contains("panicked at build.rs"), "{}", run.out);
}

// The rule file's check quotes a path that is gone, and no scanner names this half of the key.
#[test]
fn a_secret_that_reads_as_a_path_is_not_printed() {
    let [name, proof] = aws_key();
    let rules = format!("Sign in with {name} and [its proof]({proof}).\n");
    let sample = Sample::new(&[("AGENTS.md", &rules)]);
    let (run, _) = printed_nowhere(&sample, &[&name, &proof]);
    run.expect(
        1,
        "  ·   line 1 of AGENTS.md names `[secret]`, which Git does not track",
    );
}

// dod quotes a version in lines of its own, and without the `v` this is not the text that was found.
#[test]
fn a_key_that_reads_as_a_version_is_not_printed() {
    let hex = |digits: usize, by: usize| -> String {
        let digit = |at: usize| char::from_digit((at * at * by + at * 7) as u32 / 5 % 16, 16);
        (0..digits).filter_map(digit).collect()
    };
    let key = [hex(24, 11), hex(146, 13)].join("-");
    let version = format!("v1.0-{key}\n");
    let sample = Sample::beside(&[("VERSION", "0.1.0\n")], &[("VERSION", &version)]);
    let (run, _) = printed_nowhere(&sample, &[&key, &key[..12], &key[key.len() - 12..]]);
    run.opens(1, "VERSION:1", "cloudflare-origin-ca-key");
    run.expect(
        1,
        "  cause: the change raises the version to [secret] in VERSION, so it is a release",
    );
}

// What dod says of a setting quotes it, and no scanner names this half of the key.
#[test]
fn a_secret_that_stands_as_a_setting_is_not_printed() {
    let [name, proof] = aws_key();
    let letters = ["wJxrXUtnFqMIKb", "MDEbPxRfiCYzhQkd", "LpavTsaBxe"].concat();
    let pins = format!("{}rust {}\n", shell_pins(), installed());
    let files = [
        (".shellcheckrc", format!("source-path={proof}\n")),
        (".editorconfig", format!("[*]\nkeep_padding = {letters}\n")),
        ("clippy.toml", format!("doc-valid-idents = [\"{proof}\"]\n")),
        (
            "rustfmt.toml",
            format!("license_template_path = \"{proof}\"\n"),
        ),
        ("run", format!("#!/usr/bin/env {proof}\n")),
    ];
    let files = files.map(|(file, text)| (file, format!("{text}# {name}\n")));
    let mut all = vec![
        (".tool-versions", pins.as_str()),
        ("src/lib.rs", FORMATTED),
        ("run.sh", "#!/bin/sh\necho one\n"),
    ];
    all.extend(files.iter().map(|(file, text)| (*file, text.as_str())));
    let (run, report) = printed_nowhere(&Sample::package(&all), &[&name, &proof, &letters]);
    for line in [
        ".shellcheckrc sets source-path = [secret], which may be looser than shellcheck's own",
        ".editorconfig sets keep_padding = [secret], which may be looser than shfmt's own",
        "clippy.toml sets doc-valid-idents = [\"[secret]\"], which may be looser than clippy's own",
        "rustfmt.toml sets license_template_path = \"[secret]\", which may be looser than rustfmt's own",
    ] {
        run.expect(1, &format!("  ·   {line}"));
    }
    assert_eq!(report["unjudged"][0]["language"], "[secret] script");
}

// A passphrase has spaces. dod writes one where the setting has two, and shellcheck reads
// the setting up to a `#`.
#[test]
fn a_piece_of_a_passphrase_is_not_printed() {
    let words = "orbit  velvet  canyon7 maple Tundra#quartz ember";
    let sample = Sample::package(&[
        (".tool-versions", &shell_pins()),
        ("app.yml", &format!("password: \"{words}\"\n")),
        (".shellcheckrc", &format!("source-path={words}\n")),
        ("run.sh", "#!/bin/sh\necho one\n"),
    ]);
    let pieces = ["orbit velvet", "canyon7 maple", "maple Tundra", words];
    let (run, _) = printed_nowhere(&sample, &pieces);
    run.opens(1, "app.yml:1", "generic-password");
    let sets = "  ·   .shellcheckrc sets source-path = [secret], which may be looser";
    assert!(run.out.contains(sets), "{}", run.out);
}

// A file with a secret may name others, and a password may begin as a folder does.
#[test]
fn the_name_of_a_file_is_printed_whole() {
    let name = "infrastructure/Report2026.py";
    let settings = format!(
        "TOKEN={}\nRUN={name}\nNOTES=https://example.com/blob/main/docs/releases/1.0.0.md\n",
        token()
    );
    let login = "password: \"infrastructure-k9Vr2pLx7\"\n";
    let sample = Sample::beside(
        &[("VERSION", "1.0.0\n")],
        &[
            ("VERSION", "1.1.0\n"),
            ("deploy.env", &settings),
            ("app.yml", login),
            (name, &crate::script(600)),
        ],
    );
    let (run, _) = printed_nowhere(&sample, &[&token(), "infrastructure-k9Vr2pLx7"]);
    let listed = format!("  ·   code files from 500 lines: {name} has 600 lines");
    run.expect(1, &listed);
    run.opens(1, "app.yml:1", "generic-password");
    run.opens(1, "deploy.env:1", "github-pat");
    run.opens(1, "CHANGELOG.md", "");
    run.opens(1, "docs/releases/1.1.0.md", "");
}

// The same for the project's own page on GitHub, which such a file may link to.
#[test]
fn the_page_of_the_merge_rule_is_printed_whole() {
    let page = "https://github.com/sample/sample/actions/workflows/Test2.yml";
    let sample = Sample::new(&[("deploy.env", &format!("TOKEN={}\nRUNS={page}\n", token()))]);
    let rules = github(&sample.root).join("sample_sample_rules_branches_main");
    std::fs::write(rules, "200\n[]").unwrap();
    let (run, _) = printed_nowhere(&sample, &[&token()]);
    let write = "      write: set in an active ruleset for main at https://github.com/sample/sample/settings/rules: ";
    assert!(run.out.contains(write), "{}", run.out);
}

// The JSON names what dod asked GitHub, and so the default branch.
#[test]
fn a_secret_in_the_name_of_the_default_branch_is_not_printed() {
    let settings = format!("TOKEN={}\n", token());
    let sample = Sample::new(&[("deploy.env", &settings)]);
    let mut project: serde_json::Value = serde_json::from_str(PROJECT).unwrap();
    project["default_branch"] = token().into();
    let answer = github(&sample.root).join("sample_sample");
    std::fs::write(answer, format!("200\n{project}")).unwrap();
    let (_, report) = printed_nowhere(&sample, &[&token()]);
    let asked = report["answers"][2]["asked"].as_str().unwrap();
    assert!(
        asked.ends_with("repos/sample/sample/branches/[secret]"),
        "{asked}"
    );
}

// clippy ends each finding with the address of a page, `index.html`, that explains it.
#[test]
fn a_page_on_the_web_is_no_file_with_a_secret() {
    let page = format!("<p>{}</p>\n", token());
    let code = "pub fn one() -> u32 {\n    return 1;\n}\n";
    let sample = Sample::package(&[("web/index.html", &page), ("src/lib.rs", code)]);
    let run = sample.check();
    run.opens(1, "web/index.html:1", "github-pat");
    assert!(
        run.out.contains("unneeded `return` statement"),
        "{}",
        run.out
    );
}

#[test]
fn a_secret_in_a_name_is_not_printed() {
    let sample = Sample::new(&[
        ("run", &format!("#!/usr/bin/{}\n", token())),
        (&format!("{}.env", token()), &format!("TOKEN={}\n", token())),
    ]);
    let (run, report) = printed_nowhere(&sample, &[&token()]);
    run.opens(1, "[secret].env:1", "github-pat");
    run.opens(1, "run:1", "github-pat");
    assert_eq!(report["unjudged"][0]["language"], "[secret] script");
}

fn base64(text: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("base64")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(text.as_bytes()).unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout).unwrap().replace('\n', "")
}
