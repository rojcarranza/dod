//! Piece 62 of the build plan: a project with Java code, built by Maven and by Gradle, from its commit
//! to dod's whole answer, with the real tools.
//! Every sample names its rule or requirement and expects its result and reason (TST-1, TST-2).

mod common;
mod java_builds;
mod java_lint;
mod java_project;
mod java_settings;
mod java_tools;
mod json;
mod opened;
mod refused;
mod shell_tools;

use common::*;
use java_project::{APP, CLEAN, SHARED, class, pom, project, script};
use java_tools::{GRADLE, MAVEN, java_pins, version};
use json::{check_of, with_json};
use opened::Opened;
use refused::Refused;
use serde_json::{Value, json};
use shell_tools::shell_pins;

const LONG: &str = "src/main/java/sample/Long.java";
const TEST: &str = "src/test/java/sample/AppTest.java";
const STATIC: [&str; 2] = ["check", "--static"];

/// Tells the build to pass over what the compiler finds.
const SOFT_MAVEN: &str = "\
      <plugin>
        <artifactId>maven-compiler-plugin</artifactId>
        <configuration><failOnError>false</failOnError></configuration>
      </plugin>
";
const SOFT_GRADLE: &str = "
tasks.withType(JavaCompile) {
  options.failOnError = false
  enabled = false
  onlyIf { false }
}
";

/// A clean project passes, and then one fault of each kind refuses, a wrong type in a test among them,
/// while the build is told to pass over errors and to speak German.
fn each_fault_refuses(build: &str, soft: &[(&str, &str)]) {
    let sample = project(build, &[], &[]);
    let (run, report) = with_json(&sample, &STATIC);
    passes(&run, 1);
    by_the_pinned_tools(&report);

    let wrong_layout = CLEAN.replace("  private App() {}", "    private App() {}");
    let unused = class("Lint", 9).replace("/** One", "import java.util.List;\n\n/** One");
    let unused = unused.replace(
        "    int sum = 0;\n",
        "    List<String> none = null;\n    int sum = 0;\n",
    );
    let wrong_type = "package sample;\n\nfinal class AppTest {\n  private AppTest() {}\n\n  \
                      static String one() {\n    return App.one();\n  }\n}\n";
    sample.commit(soft);
    sample.commit(&[
        (APP, &wrong_layout),
        ("src/main/java/sample/Lint.java", &unused),
        (LONG, &class("Long", 101)),
        (TEST, wrong_type),
    ]);
    let (run, report) = with_json(&sample, &STATIC);
    run.refuses(1, &["format", "lint", "types"]);
    run.expect(
        1,
        "format: fail: google-java-format would change or cannot read the code",
    );
    run.expect(1, &format!("  saw: google-java-format would change {APP}"));
    run.opens(
        1,
        "src/main/java/sample/Lint.java:11",
        "UnusedLocalVariable",
    );
    run.opens(1, &format!("{LONG}:8"), "function length");
    run.expect(1, "  saw: 101 lines, and the limit is 100");
    run.expect(1, "types: fail: the compiler finds errors: 1");
    run.opens_as(
        1,
        &format!("{TEST}:7"),
        "",
        "incompatible types: int cannot be converted to",
    );
    assert_eq!(check_of(&report, "types", "javac")["result"], "fail");
}

fn passes(run: &Run, files: usize) {
    for line in [
        format!("format: pass: Java files read by google-java-format: {files}"),
        format!("lint: pass: Java files read by PMD: {files}"),
        format!("lint: pass: Java files measured by Checkstyle: {files}"),
        format!("types: pass: Java files compiled: {files}"),
    ] {
        run.expect(0, &line);
    }
}

fn by_the_pinned_tools(report: &Value) {
    for (rule, tool, release) in [
        (
            "format",
            "google-java-format",
            version("google-java-format"),
        ),
        ("lint", "pmd", version("pmd")),
        ("lint", "checkstyle", version("checkstyle")),
        ("types", "javac", java()),
    ] {
        assert_eq!(check_of(report, rule, tool)["tool_version"], release);
    }
}

#[test]
fn r1_r5_each_fault_in_a_maven_project_refuses_under_its_own_rule() {
    let german = (".mvn/jvm.config", "-Duser.language=de\n");
    each_fault_refuses(MAVEN, &[("pom.xml", &pom(SOFT_MAVEN)), german]);
}

#[test]
fn r1_r5_each_fault_in_a_gradle_project_refuses_under_its_own_rule() {
    let german = (
        "gradle.properties",
        "org.gradle.jvmargs=-Duser.language=de\n",
    );
    each_fault_refuses(
        GRADLE,
        &[("build.gradle", &script("", SOFT_GRADLE)), german],
    );
}

// WRK-1. No check reads the tests, skips and uncovered lines of Java yet, so a pass must not read as one
// of all its code.
#[test]
fn r9_java_is_named_as_judged_in_part_beside_rust_and_shell() {
    let pins = format!("rust {}\n{}{}", installed(), shell_pins(), java_pins(MAVEN));
    let sample = Sample::package(&[
        (".tool-versions", &pins),
        ("src/lib.rs", FORMATTED),
        ("run.sh", "#!/bin/bash\necho one\n"),
        (APP, CLEAN),
        ("pom.xml", &pom("")),
        (".mvn/maven.config", SHARED),
    ]);
    let (run, report) = with_json(&sample, &STATIC);
    passes(&run, 1);
    run.expect(
        0,
        "judged in part: the tests, skips, silenced checks and coverage of Java were not checked",
    );
    assert_eq!(report["languages_judged"], json!(["Rust", "Shell"]));
    assert_eq!(report["unjudged"], json!([]));
    assert_eq!(report["judged_in_part"][0]["language"], "Java");

    sample.commit(&[("src/lib.rs", UNFORMATTED)]);
    sample.check().refuses(1, &["format"]);
}
