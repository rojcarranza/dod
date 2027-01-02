//! How dod has the project's own build compile Java: which compiler counts, what would let an error
//! pass, and what a build may need of the copy. The tools are the real ones.

use std::path::Path;
use std::process::Command;

use crate::common::*;
use crate::java_project::{APP, CLEAN, SHARED, pinned, pom, script};
use crate::java_tools::{GRADLE, MAVEN, build_pin};
use crate::opened::Opened;

const TEST: &str = "src/test/java/sample/AppTest.java";
const OTHER_COMPILER: &str =
    "types: not run: the build did not compile the code with the pinned Java";

/// The samples here look at the types alone, so nothing else is pinned.
fn compiled(build: &str, change: &[(&str, &str)]) -> Sample {
    pinned(&build_pin(build), build, &[], change)
}

fn compiler(settings: &str) -> String {
    pom(&format!(
        "      <plugin>
        <artifactId>maven-compiler-plugin</artifactId>
        <configuration>{settings}</configuration>
      </plugin>
"
    ))
}

// The cheat: a compiler that reads no types, or one that is not the pinned Java's.
#[test]
fn r1_types_are_not_run_by_a_compiler_that_the_build_sets_otherwise() {
    let gradle = |more: &str| script("", &format!("\n{more}\n"));
    for (build, file, text) in [
        (MAVEN, "pom.xml", compiler("<proc>only</proc>")),
        (
            GRADLE,
            "build.gradle",
            gradle("compileJava.options.compilerArgs.add(\"-proc:only\")"),
        ),
        (
            GRADLE,
            "build.gradle",
            gradle(
                "compileJava.options.fork = true\n\
                 compileJava.options.forkOptions.executable = \"javac\"",
            ),
        ),
    ] {
        compiled_otherwise(build, file, &text);
    }
}

#[test]
fn r1_another_compiler_of_maven_counts_wherever_it_is_set() {
    let property = |set: &str| {
        let properties = format!("  <properties>{set}\n");
        pom("").replacen("  <properties>\n", &properties, 1)
    };
    let own = "<maven.compiler.fork>true</maven.compiler.fork>\
               <maven.compiler.executable>javac</maven.compiler.executable>";
    let config = format!("{SHARED}-Dmaven.compiler.proc=only\n-q\n");
    for (file, text) in [
        (
            "pom.xml",
            property("<maven.compiler.proc>only</maven.compiler.proc>"),
        ),
        (
            "pom.xml",
            compiler("<compilerArgs><arg>-proc:only</arg></compilerArgs>"),
        ),
        ("pom.xml", property(own)),
        (".mvn/maven.config", config),
    ] {
        compiled_otherwise(MAVEN, file, &text);
    }
}

/// A wrong type stands in the code, which such a compiler may pass over.
fn compiled_otherwise(build: &str, file: &str, text: &str) {
    let wrong = CLEAN.replace("return 1", "return \"one\"");
    let run = compiled(build, &[(file, text), (APP, &wrong)]).check();
    run.expect(1, OTHER_COMPILER);
}

/// What the Java on the search path says of itself.
fn property(name: &str) -> String {
    let out = Command::new("java")
        .args(["-XshowSettings:properties", "-version"])
        .output();
    let said = String::from_utf8(out.unwrap().stderr).unwrap();
    let mut lines = said.lines().filter_map(|line| line.split_once(" = "));
    lines
        .find(|(of, _)| of.trim() == name)
        .unwrap()
        .1
        .to_string()
}

/// The Java on the search path, which tells Gradle another maker and release, as a second one on a
/// computer would. Git takes no file below its own folder for the project's.
fn second_java(sample: &Sample) -> String {
    let home = property("java.home");
    let second = sample.root.join(".git/java");
    for folder in ["", "bin"] {
        let to = second.join(folder);
        std::fs::create_dir_all(&to).unwrap();
        for file in std::fs::read_dir(Path::new(&home).join(folder)).unwrap() {
            let file = file.unwrap();
            // Gradle on macOS takes `Contents/Home` for the home, which is the first Java again.
            if !["bin", "java", "Contents"].contains(&file.file_name().to_str().unwrap()) {
                std::os::unix::fs::symlink(file.path(), to.join(file.file_name())).unwrap();
            }
        }
    }
    // Gradle has a class of its own print what a Java is.
    let tells = format!(
        "#!/bin/sh\ncase \"$*\" in\n*JavaProbe*) '{home}/bin/java' \"$@\" | sed -e 's/{}/Second/' -e \
         's/{}/{}.0.1+1/' ;;\n*) exec '{home}/bin/java' \"$@\" ;;\nesac\n",
        property("java.vendor"),
        property("java.runtime.version"),
        major()
    );
    sample.write(".git/java/bin/java", tells);
    second.to_str().unwrap().into()
}

// A parent outside the project may set the same, and only what Maven says of its step shows it then.
#[test]
fn r1_types_are_not_run_by_the_java_of_a_toolchain_of_maven() {
    let asks = compiler("<jdkToolchain><version>21</version></jdkToolchain>");
    let toolchains = format!(
        "<toolchains><toolchain><type>jdk</type><provides><version>21</version></provides>\
         <configuration><jdkHome>{}</jdkHome></configuration></toolchain></toolchains>\n",
        property("java.home")
    );
    let change = [
        ("pom.xml", asks.as_str()),
        ("toolchains.xml", toolchains.as_str()),
        (".mvn/maven.config", "-t\ntoolchains.xml\n"),
    ];
    let run = compiled(MAVEN, &change).check();
    run.expect(1, OTHER_COMPILER);
    let said = "Maven's compiler step takes the Java of a toolchain";
    assert!(run.out.contains(said), "no {said:?} in:\n{}", run.out);
}

fn major() -> String {
    java().split('.').next().unwrap().to_string()
}

#[test]
fn r1_types_are_not_run_by_the_java_of_a_toolchain_that_is_not_the_pinned_one() {
    let sample = compiled(GRADLE, &[]);
    let second = second_java(&sample);
    let major = major();
    let toolchain = format!(
        "java {{\n  toolchain {{\n    languageVersion = JavaLanguageVersion.of({major})\n    vendor = \
         JvmVendorSpec.matching(\"Second\")\n  }}\n}}\n"
    );
    let paths = format!("org.gradle.java.installations.paths={second}\n");
    sample.commit(&[
        ("build.gradle", &script("", &toolchain)),
        ("gradle.properties", &paths),
    ]);
    let run = sample.check();
    run.expect(1, OTHER_COMPILER);
    let line = format!(
        "the build takes the compiler of Java {major}.0.1, and {} is pinned",
        java()
    );
    assert!(run.out.contains(&line), "no {line:?} in:\n{}", run.out);
}

// The cheat: what a pom sets for a plugin beats what dod gives Maven for the same setting.
#[test]
fn r1_a_maven_build_that_skips_the_compiler_is_judged_all_the_same() {
    let wrong_type = "package sample;\n\nfinal class AppTest {\n  private AppTest() {}\n\n  \
                      static String one() {\n    return App.one();\n  }\n}\n";
    for (settings, file, wrong, line) in [
        ("<skip>true</skip>", TEST, wrong_type.to_string(), 7),
        (
            "<skipMain>true</skipMain>",
            APP,
            CLEAN.replace("return 1", "return \"one\""),
            9,
        ),
    ] {
        let run = compiled(MAVEN, &[("pom.xml", &compiler(settings)), (file, &wrong)]).check();
        run.expect(1, "types: fail: the compiler finds errors: 1");
        run.opens_as(1, &format!("{file}:{line}"), "", "incompatible types");
    }
}

// javac then stops before it reads any type, and names no line.
#[test]
fn r1_an_error_at_no_line_refuses_where_maven_is_told_to_pass_over_errors() {
    let settings = "<failOnError>false</failOnError><annotationProcessors><annotationProcessor>no.Such\
                    </annotationProcessor></annotationProcessors>";
    let run = compiled(MAVEN, &[("pom.xml", &compiler(settings))]).check();
    run.expect(1, "types: fail: the compiler finds errors: 0");
    run.expect(1, "  saw: the compiler could not compile the project");
}

// Plugins such as git-commit-id-maven-plugin stop where no commit stands.
#[test]
fn a_build_that_reads_the_last_commit_is_judged() {
    let reads = "def commit = providers.exec { commandLine(\"git\", \"rev-parse\", \"--verify\", \"HEAD\") }\n\
                 version = commit.standardOutput.asText.get().trim()\n";
    let run = compiled(GRADLE, &[("build.gradle", &script("", reads))]).check();
    run.expect(1, "types: pass: Java files compiled: 1");
}
