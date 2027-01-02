//! Projects that hold Java code, built by Maven or by Gradle, for the samples that change them.

use crate::common::Sample;
use crate::java_tools::{MAVEN, java_pins};
use crate::shell_tools::BATS_LAYERS;

pub const APP: &str = "src/main/java/sample/App.java";
/// What google-java-format, PMD, Checkstyle and the compiler each pass.
pub const CLEAN: &str = "\
package sample;

/** One number. */
public final class App {
  private App() {}

  /** Gives one. */
  public static int one() {
    return 1;
  }
}
";

/// How a pom names `config/own.xml` as the rules of PMD.
pub const RULES_OF_MAVEN: &str = "\
      <plugin>
        <artifactId>maven-pmd-plugin</artifactId>
        <configuration><rulesets><ruleset>config/own.xml</ruleset></rulesets></configuration>
      </plugin>
";

pub const SETTINGS_GRADLE: &str = "rootProject.name = \"sample\"\n";

/// Packages come over the network, and several samples may write to one folder of them at once.
pub const SHARED: &str = "\
-Daether.syncContext.named.factory=file-lock
-Daether.syncContext.named.nameMapper=file-gav
";

/// A pom with these plugins. The tests share one folder of packages with each other.
pub fn pom(plugins: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<project xmlns=\"http://maven.apache.org/POM/4.0.0\">
  <modelVersion>4.0.0</modelVersion>
  <groupId>sample</groupId>
  <artifactId>sample</artifactId>
  <version>1</version>
  <properties>
    <maven.compiler.release>21</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
  <build>
    <plugins>
{plugins}    </plugins>
  </build>
</project>
"
    )
}

/// A `build.gradle` with these lines among its plugins and these after them.
pub fn script(plugins: &str, more: &str) -> String {
    format!(
        "plugins {{\n  id \"java\"\n{plugins}}}\n\nrepositories {{\n  mavenCentral()\n}}\n{more}"
    )
}

/// A project on main with a clean file, and the branch's change to it. A file of `main` takes the
/// place of one that stands here.
pub fn project(build: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    pinned(&java_pins(build), build, main, change)
}

pub fn pinned(pins: &str, build: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let (pom, script) = (pom(""), script("", ""));
    let mut all = vec![
        (".tool-versions", pins),
        ("AGENTS.md", BATS_LAYERS),
        (APP, CLEAN),
    ];
    match build {
        MAVEN => all.extend([("pom.xml", pom.as_str()), (".mvn/maven.config", SHARED)]),
        _ => all.extend([
            ("settings.gradle", SETTINGS_GRADLE),
            ("build.gradle", script.as_str()),
        ]),
    }
    all.extend_from_slice(main);
    Sample::beside(&all, change)
}

/// A class named `name` in the layout of google-java-format, whose method has `lines` lines by
/// Checkstyle's count, which takes in the two lines with its brackets.
pub fn class(name: &str, lines: usize) -> String {
    let steps: String = (5..lines).map(|n| format!("    sum += {n};\n")).collect();
    format!(
        "package sample;

/** One class. */
public final class {name} {{
  private {name}() {{}}

  /** Adds up. */
  public static int work() {{
    int sum = 0;
{steps}    sum += 1;
    return sum;
  }}
}}
"
    )
}
