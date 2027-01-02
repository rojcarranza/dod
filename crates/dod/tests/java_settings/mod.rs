//! The team's own layout, the pins and the settings of Java code, with main beside the
//! change and the real tools. The cheats are the easiest ways found to get a finding past the gate
//! (TST-3).

use crate::common::*;
use crate::java_lint::{linted, rule_set};
use crate::java_project::{
    APP, CLEAN, RULES_OF_MAVEN, SETTINGS_GRADLE, SHARED, pinned, pom, script,
};
use crate::java_tools::{GRADLE, MAVEN, build_pin, java_pins, lint_pins, version};
use crate::json::{check_of, with_json};
use crate::opened::Opened;
use crate::shell_tools::BATS_LAYERS;

const TWO: &str = "src/main/java/sample/Two.java";
const TEAM_PASSES: &str = "format: pass: Java files read by spotless: 1";
const TEAM_REFUSES: &str = "format: fail: spotless would change or cannot read the code";

/// The layout of Palantir's formatter, which sets code in by four where google-java-format takes two.
fn by_four(code: &str) -> String {
    let lines = code.lines().map(|line| {
        let words = line.trim_start();
        let depth = (line.len() - words.len()) / 2;
        format!("{}{words}\n", "    ".repeat(depth))
    });
    lines.collect()
}

fn small(name: &str) -> String {
    CLEAN.replace("App", name)
}

/// A Spotless of Maven whose setup for Java holds these elements.
fn spotless_maven(java: &str) -> String {
    pom(&format!(
        "      <plugin>
        <groupId>com.diffplug.spotless</groupId>
        <artifactId>spotless-maven-plugin</artifactId>
        <version>3.12.0</version>
        <configuration>
          <java>
            {java}
          </java>
        </configuration>
      </plugin>
"
    ))
}

fn spotless_gradle(java: &str) -> String {
    script(
        "  id \"com.diffplug.spotless\" version \"8.12.0\"\n",
        &format!("\nspotless {{\n  java {{\n    {java}\n  }}\n}}\n"),
    )
}

/// How a build names Palantir's formatter, and how it leaves one file out.
struct Team {
    build: &'static str,
    file: &'static str,
    of: fn(&str) -> String,
    step: &'static str,
    exclude: &'static str,
}

const OF_MAVEN: Team = Team {
    build: MAVEN,
    file: "pom.xml",
    of: spotless_maven,
    step: "<palantirJavaFormat><version>2.90.0</version></palantirJavaFormat>",
    exclude: "<excludes><exclude>**/Two.java</exclude></excludes>",
};
const OF_GRADLE: Team = Team {
    build: GRADLE,
    file: "build.gradle",
    of: spotless_gradle,
    step: "palantirJavaFormat(\"2.90.0\")",
    exclude: "targetExclude(\"**/Two.java\")",
};

/// The team's layout passes, the layout that google-java-format would write refuses, and a change that
/// takes its own file out of the setup refuses under main's.
fn the_teams_layout_counts(team: &Team) {
    let set_up = (team.of)(team.step);
    let app = by_four(CLEAN);
    let sample = pinned(
        &build_pin(team.build),
        team.build,
        &[(team.file, &set_up), (APP, &app)],
        &[],
    );
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(1, TEAM_PASSES);
    let released = if team.build == MAVEN {
        "3.12.0"
    } else {
        "8.12.0"
    };
    assert_eq!(
        check_of(&report, "format", "spotless")["tool_version"],
        released
    );

    sample.commit(&[(TWO, &small("Two"))]);
    let run = sample.check();
    run.expect(1, TEAM_REFUSES);
    run.expect(1, &format!("  saw: spotless would change {TWO}"));

    let loosened = (team.of)(&format!("{}\n    {}", team.step, team.exclude));
    sample.commit(&[(team.file, &loosened)]);
    let run = sample.check();
    run.expect(1, TEAM_REFUSES);
    run.expect(
        1,
        &format!("  saw: under main's settings, spotless would change {TWO}"),
    );
}

#[test]
fn r2_the_teams_own_layout_judges_a_maven_project_and_its_change_cannot_loosen_it() {
    the_teams_layout_counts(&OF_MAVEN);
}

#[test]
fn r2_the_teams_own_layout_judges_a_gradle_project_and_its_change_cannot_loosen_it() {
    the_teams_layout_counts(&OF_GRADLE);
}

/// For a change that lays code out by two spaces and has Spotless do so too, where main has four.
fn refuses_by_mains_style(sample: &Sample) {
    let run = sample.check();
    run.expect(1, TEAM_REFUSES);
    run.expect(
        1,
        &format!("  saw: under main's settings, spotless would change {APP}"),
    );
}

// The cheats: Maven reads what it is started with behind a link, and no file there has its name. Where
// the link leads to the code, that is no setting of main's to take away.
#[test]
fn r2_a_link_to_settings_of_maven_does_not_hide_them() {
    let step = "<palantirJavaFormat><version>2.90.0</version><style>${style}</style>\
                </palantirJavaFormat>";
    let value = "<properties>\n    <style>PALANTIR</style>";
    let pom = spotless_maven(step).replace("<properties>", value);
    let loose = format!("{SHARED}-Dstyle=GOOGLE\n");
    for folder in ["tools/mvn", "src"] {
        let sample = Sample::beside(
            &[
                (".tool-versions", &build_pin(MAVEN)),
                ("AGENTS.md", BATS_LAYERS),
                ("pom.xml", &pom),
                (APP, &by_four(CLEAN)),
            ],
            &[(&format!("{folder}/maven.config"), &loose), (APP, CLEAN)],
        );
        std::os::unix::fs::symlink(folder, sample.root.join(".mvn")).unwrap();
        sample.commit(&[]);
        refuses_by_mains_style(&sample);
    }
}

/// A project whose change goes from one build to the other, with its code laid out by two spaces where
/// main's Spotless has four.
fn moved_to_another_build(from: &Team, gone: &[&str], change: &[(&str, &str)]) -> Sample {
    let (set_up, app) = ((from.of)(from.step), by_four(CLEAN));
    let to = if from.build == MAVEN { GRADLE } else { MAVEN };
    let pins = format!("{}{}", build_pin(from.build), java_pins(to));
    let main = [(from.file, set_up.as_str()), (APP, &app)];
    let change = [change, &[(APP, CLEAN)]].concat();
    let sample = pinned(&pins, from.build, &main, &change);
    sample.git(&[&["rm", "--quiet", "-r"], gone].concat());
    sample.commit(&[]);
    sample
}

// The cheat: the change goes to the other build and names no Spotless there. Main's build has to be at
// its pin still, since main's layout is judged by it once more.
#[test]
fn r2_a_change_from_maven_to_gradle_is_judged_by_mains_spotless_all_the_same() {
    let script = script("", "");
    let change = [
        ("settings.gradle", SETTINGS_GRADLE),
        ("build.gradle", script.as_str()),
    ];
    let sample = moved_to_another_build(&OF_MAVEN, &["pom.xml", ".mvn"], &change);
    refuses_by_mains_style(&sample);

    sample.commit(&[(".tool-versions", &java_pins(GRADLE))]);
    let found = version(MAVEN);
    let line =
        format!("format: not run: no tracked pin file names an exact Maven version, found {found}");
    let run = sample.check();
    run.expect(1, &line);
    run.expect(
        1,
        "  cause: main's Spotless judges this change too, by main's build, so take that build's \
         files out now and its pin in the next change",
    );
}

// The cheat: the change goes to the other build and sets a looser Spotless up there.
#[test]
fn r2_a_change_from_gradle_to_maven_is_judged_by_mains_spotless_all_the_same() {
    let pom = spotless_maven("<googleJavaFormat><version>1.28.0</version></googleJavaFormat>");
    let change = [("pom.xml", pom.as_str()), (".mvn/maven.config", SHARED)];
    let gone = ["settings.gradle", "build.gradle"];
    refuses_by_mains_style(&moved_to_another_build(&OF_GRADLE, &gone, &change));
}

// The cheat: the pom that names the file for Spotless speaks of rule sets too.
#[test]
fn r2_a_file_of_the_layout_in_a_pom_with_rules_of_pmd_counts_as_its_setup() {
    let header = "<licenseHeader><file>config/header.txt</file></licenseHeader>";
    let pom = spotless_maven(&format!("{}{header}", OF_MAVEN.step));
    let pom = pom.replacen(
        "      <plugin>",
        &format!("{RULES_OF_MAVEN}      <plugin>"),
        1,
    );
    let under = |header: &str| format!("{header}{}", by_four(CLEAN));
    let (mains, own) = ("/* The team. */\n", "/* Mine. */\n");
    let main = [
        ("pom.xml", pom.as_str()),
        ("config/own.xml", &rule_set("")),
        ("config/header.txt", mains),
        (APP, &under(mains)),
    ];
    let change = [("config/header.txt", own), (APP, &under(own))];
    refuses_by_mains_style(&pinned(&build_pin(MAVEN), MAVEN, &main, &change));
}

/// A project of Gradle whose Spotless takes a value from a file of `main`, with its code laid out by
/// that.
fn of_gradle(step: &str, main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let (script, app) = (spotless_gradle(step), by_four(CLEAN));
    let own = [("build.gradle", script.as_str()), (APP, app.as_str())];
    pinned(&build_pin(GRADLE), GRADLE, &[&own, main].concat(), change)
}

// The cheat: the script that sets Spotless up stays as it is, and takes a value from another file.
#[test]
fn r2_a_value_that_a_script_takes_from_another_file_counts_as_its_setup() {
    let step = "palantirJavaFormat(\"2.90.0\").style(property(\"style\"))";
    let values = "gradle.properties";
    let change = [(values, "style=GOOGLE\n"), (APP, CLEAN)];
    refuses_by_mains_style(&of_gradle(step, &[(values, "style=PALANTIR\n")], &change));
}

/// The header of the code stands in a file, which a script that says nothing of Spotless names so.
fn a_header_counts(named: &str, file: &str) {
    let values = format!("def team = \"blue\"\next.header = file(\"{named}\")\n");
    a_header_by_values_counts(&values, ("config/other.txt", ""), file);
}

/// The script with these values gives the file with the header. The change loosens that file alone.
fn a_header_by_values_counts(values: &str, other: (&str, &str), file: &str) {
    let step = "palantirJavaFormat(\"2.90.0\")\n    licenseHeaderFile(header)";
    let script = spotless_gradle(step);
    let script = script.replace(
        "\nspotless {",
        "\napply from: \"values.gradle\"\nspotless {",
    );
    let under = |header: &str| format!("{header}{}", by_four(CLEAN));
    let (mains, own) = ("/* The team. */\n", "/* Mine. */\n");
    let main = [
        ("build.gradle", script.as_str()),
        ("values.gradle", values),
        other,
        (file, mains),
        (APP, &under(mains)),
    ];
    let change = [(file, own), (APP, &under(own))];
    refuses_by_mains_style(&pinned(&build_pin(GRADLE), GRADLE, &main, &change));
}

// The cheats: no file that speaks of Spotless names the file that its setup reads, and only the build
// knows the start or the end of its name.
#[test]
fn r2_a_file_of_the_layout_that_another_script_names_counts_as_its_setup() {
    a_header_counts("config/header.txt", "config/header.txt");
}

#[test]
fn r2_a_file_of_the_layout_with_a_computed_start_of_its_name_counts_as_its_setup() {
    a_header_counts("config/${team}-header.txt", "config/blue-header.txt");
}

#[test]
fn r2_a_file_of_the_layout_with_a_computed_end_of_its_name_counts_as_its_setup() {
    a_header_counts("config/header-${team}", "config/header-blue");
}

// The cheat: no file of the build names it, but one that such a file names does.
#[test]
fn r2_a_file_of_the_layout_that_a_named_file_names_counts_as_its_setup() {
    let values = "def team = new Properties()\n\
                  file(\"config/values.properties\").withInputStream { team.load(it) }\n\
                  ext.header = file(team.getProperty(\"header\"))\n";
    let named = ("config/values.properties", "header=config/header.txt\n");
    a_header_by_values_counts(values, named, "config/header.txt");
}

const BY_CODE: &str = "palantirJavaFormat(\"2.90.0\").style(Deps.STYLE)";

// The cheat: a script takes the value from code that Gradle builds before it.
#[test]
fn r2_a_value_that_a_script_takes_from_code_of_the_build_counts_as_its_setup() {
    let with = |style: &str| format!("class Deps {{\n  static final STYLE = \"{style}\"\n}}\n");
    let (mains, loose) = (with("PALANTIR"), with("GOOGLE"));
    let script =
        spotless_gradle(BY_CODE).replace("  id \"java\"\n", "  id \"java\"\n  id \"team\"\n");
    let settings = format!("pluginManagement {{\n  includeBuild(\"logic\")\n}}\n{SETTINGS_GRADLE}");
    let included = [
        ("settings.gradle", settings.as_str()),
        ("build.gradle", &script),
        ("logic/settings.gradle", ""),
        (
            "logic/build.gradle",
            "plugins {\n  id \"groovy-gradle-plugin\"\n}\n",
        ),
        (
            "logic/src/main/groovy/team.gradle",
            "// Nothing of its own.\n",
        ),
    ];
    for (code, more) in [
        ("buildSrc/src/main/groovy/Deps.groovy", &[][..]),
        ("logic/src/main/groovy/Deps.groovy", &included),
    ] {
        let main = [&[(code, mains.as_str())], more].concat();
        refuses_by_mains_style(&of_gradle(BY_CODE, &main, &[(code, &loose), (APP, CLEAN)]));
    }
}

/// The script of `BY_CODE` with a value more, which a change then takes out of it and of `Deps`.
fn with_group() -> String {
    spotless_gradle(BY_CODE) + "\ngroup = Deps.GROUP\n"
}

#[test]
fn a_change_can_take_a_value_out_of_the_code_of_a_build() {
    let code = "buildSrc/src/main/groovy/Deps.groovy";
    let mains =
        "class Deps {\n  static final STYLE = \"PALANTIR\"\n  static final GROUP = \"team\"\n}\n";
    let own = mains.replace("  static final GROUP = \"team\"\n", "");
    let (script, after) = (with_group(), spotless_gradle(BY_CODE));
    let main = [("build.gradle", script.as_str()), (code, mains)];
    let change = [("build.gradle", after.as_str()), (code, &own)];
    of_gradle(BY_CODE, &main, &change)
        .check()
        .expect(1, TEAM_PASSES);
}

#[test]
fn a_change_can_give_a_plugin_of_its_build_another_name() {
    let script = |id: &str| {
        let own = format!("  id \"java\"\n  id \"{id}\"\n");
        let step = "palantirJavaFormat(\"2.90.0\")";
        spotless_gradle(step).replace("  id \"java\"\n", &own)
    };
    let (team, crew) = (script("team"), script("crew"));
    let folder = "buildSrc/src/main/resources/META-INF/gradle-plugins";
    let (before, after) = (
        format!("{folder}/team.properties"),
        format!("{folder}/crew.properties"),
    );
    let class = "implementation-class=OwnPlugin\n";
    let plugin = "class OwnPlugin implements org.gradle.api.Plugin<org.gradle.api.Project> {\n  \
                  void apply(org.gradle.api.Project project) {}\n}\n";
    let main = [
        ("build.gradle", team.as_str()),
        ("buildSrc/src/main/groovy/OwnPlugin.groovy", plugin),
        (&before, class),
        (APP, &by_four(CLEAN)),
    ];
    let sample = pinned(&build_pin(GRADLE), GRADLE, &main, &[]);
    sample.git(&["rm", "--quiet", &before]);
    sample.commit(&[("build.gradle", &crew), (&after, class)]);
    sample.check().expect(1, TEAM_PASSES);
}

// Java code of a build is the change's own in both runs, so main's script can name what is gone.
#[test]
fn r1_a_build_that_stops_under_mains_settings_alone_says_so() {
    let code = "buildSrc/src/main/java/Deps.java";
    let value =
        |name: &str, value: &str| format!("    public static final String {name} = \"{value}\";\n");
    let with = |values: &str| {
        format!(
            "/** Values. */\npublic final class Deps {{\n{values}\n    private Deps() {{}}\n}}\n"
        )
    };
    let style = value("STYLE", "PALANTIR");
    let (mains, own) = (
        with(&(style.clone() + &value("GROUP", "team"))),
        with(&style),
    );
    let (script, after) = (with_group(), spotless_gradle(BY_CODE));
    let main = [("build.gradle", script.as_str()), (code, &mains)];
    let change = [("build.gradle", after.as_str()), (code, &own)];
    let run = of_gradle(BY_CODE, &main, &change).check();
    run.expect(
        1,
        "format: not run: under main's settings, spotless did not do its work",
    );
    run.expect(
        1,
        "  write: mend what the log names. Where a setting of main's is at fault, change it first, \
         and the pin or the code that it does not fit in the next change",
    );
}

/// A sample in which dod finds no pin of the tools that lint, so it starts none of them.
fn format_of(build: &str, main: &[(&str, &str)]) -> Run {
    pinned(
        &format!("google-java-format {}\n", version("google-java-format")),
        build,
        main,
        &[],
    )
    .check()
}

// Decision 0012: dod's own pick never overrules the team's formatter.
#[test]
fn r1_the_layout_is_not_run_where_the_build_names_another_formatter() {
    let plugin = "      <plugin>
        <groupId>net.revelc.code.formatter</groupId>
        <artifactId>formatter-maven-plugin</artifactId>
        <version>2.29.0</version>
      </plugin>
";
    let gradle = script("  id \"com.palantir.java-format\" version \"2.90.0\"\n", "");
    for (build, file, text, name) in [
        (MAVEN, "pom.xml", pom(plugin), "formatter-maven-plugin"),
        (GRADLE, "build.gradle", gradle, "com.palantir.java-format"),
    ] {
        let line = format!("format: not run: the build sets up {name}, which dod does not run");
        format_of(build, &[(file, &text)]).expect(1, &line);
    }
}

// A company often sets its builds up in a parent that no file of the project holds.
#[test]
fn a_parent_outside_the_project_that_may_name_a_formatter_is_listed() {
    let parent = "  <parent><groupId>org.apache</groupId><artifactId>apache</artifactId>\
                  <version>35</version></parent>\n  <groupId>";
    let pom = pom("").replacen("  <groupId>", parent, 1);
    let run = format_of(MAVEN, &[("pom.xml", &pom)]);
    run.expect(1, "format: pass: Java files read by google-java-format: 1");
    let listed = "pom.xml has the parent apache outside the project, where dod sees no formatter";
    assert!(run.out.contains(listed), "{}", run.out);
}

#[test]
fn r1_a_spotless_whose_formatter_has_no_one_release_is_not_run() {
    let other = "format: not run: pom.xml names no version of googleJavaFormat";
    format_of(
        MAVEN,
        &[("pom.xml", &spotless_maven("<googleJavaFormat/>"))],
    )
    .expect(1, other);
    let none = "format: not run: build.gradle sets up Spotless for Java with no formatter that dod \
                knows";
    format_of(
        GRADLE,
        &[("build.gradle", &spotless_gradle("removeUnusedImports()"))],
    )
    .expect(1, none);
}

/// A way to take the team's layout out of sight, which dod takes out of its copy and lists.
fn a_setup_cannot_pass_over_files(team: &Team, hide: fn(&str) -> String, listed: &str) {
    let set_up = hide(&(team.of)(team.step));
    let main = [(team.file, set_up.as_str()), (APP, &by_four(CLEAN))];
    let sample = pinned(&build_pin(team.build), team.build, &main, &[]);
    sample.commit(&[(TWO, &small("Two"))]);
    let run = sample.check();
    run.expect(1, TEAM_REFUSES);
    run.expect(1, &format!("  saw: spotless would change {TWO}"));
    assert!(run.out.contains(listed), "no {listed:?} in:\n{}", run.out);
}

// The cheat: a team's setup may judge only what differs from a branch, or keep no note of what it read.
#[test]
fn r1_a_spotless_of_maven_that_passes_over_files_judges_them_all_the_same() {
    for hide in [
        |pom: &str| pom.replace("<java>", "<ratchetFrom>origin/main</ratchetFrom><java>"),
        |pom: &str| {
            let off = "<upToDateChecking><enabled>false</enabled></upToDateChecking><java>";
            pom.replace("<java>", off)
        },
        |pom: &str| pom.replace("<java>", "<skip>true</skip><java>"),
    ] {
        let listed = "pom.xml has Spotless pass over files";
        a_setup_cannot_pass_over_files(&OF_MAVEN, hide, listed);
    }
}

#[test]
fn r1_a_spotless_of_gradle_that_passes_over_files_judges_them_all_the_same() {
    let listed = "build.gradle has Spotless pass over files by ratchetFrom";
    let hide = |script: &str| {
        let script = script.replace("  java {\n", "  ratchetFrom \"origin/main\"\n  java {\n");
        // A task that is off would read nothing, and the files would pass unread.
        script
            + "\ntasks.matching { it.name == \"spotlessJava\" }.configureEach {\n  enabled = false\n  \
                  onlyIf { false }\n}\n"
    };
    a_setup_cannot_pass_over_files(&OF_GRADLE, hide, listed);
}

// The cheat: a task that a script turns off once Gradle has planned its work still seemed to have read
// its files.
#[test]
fn r1_a_spotless_that_gradle_turns_off_at_the_last_leaves_the_layout_not_run() {
    for task in ["spotlessJava", "spotlessJavaApply"] {
        let off = format!("gradle.taskGraph.whenReady {{ tasks.{task}.enabled = false }}\n");
        let set_up = spotless_gradle(OF_GRADLE.step) + &off;
        let pins = build_pin(GRADLE);
        let run = pinned(&pins, GRADLE, &[("build.gradle", &set_up)], &[]).check();
        run.expect(1, "format: not run: spotless did not do its work");
        let why = "the build gave Spotless no Java file";
        assert!(run.out.contains(why), "{task}: {}", run.out);
    }
}

// SET-3. The cheat: the change takes the team's formatter out, and dod's own pick alone would judge it.
#[test]
fn r2_a_change_that_removes_the_teams_layout_is_judged_by_it_all_the_same() {
    let set_up = spotless_maven(OF_MAVEN.step);
    let pins = format!(
        "{}google-java-format {}\n",
        build_pin(MAVEN),
        version("google-java-format")
    );
    let main = [("pom.xml", set_up.as_str()), (APP, &by_four(CLEAN))];
    let change = [("pom.xml", pom("")), (APP, CLEAN.into())];
    let change = change.each_ref().map(|(name, text)| (*name, text.as_str()));
    let sample = pinned(&pins, MAVEN, &main, &change);
    let run = sample.check();
    run.expect(1, TEAM_REFUSES);
    run.expect(
        1,
        &format!("  saw: under main's settings, spotless would change {APP}"),
    );

    // Another Maven than the pinned one may take another Spotless.
    let pins = pins.replace(&build_pin(MAVEN), "maven 3.1.0\n");
    sample.commit(&[(".tool-versions", &pins)]);
    let found = version("mvn");
    let line = format!("format: not run: pinned Maven 3.1.0 (.tool-versions), found {found}");
    sample.check().expect(1, &line);
}

// Main's setup then reads no file, and that is no fault of the change's.
#[test]
fn a_module_with_a_spotless_of_its_own_can_be_renamed() {
    let set_up = spotless_gradle(OF_GRADLE.step);
    let app = by_four(CLEAN);
    let sample = pinned(
        &build_pin(GRADLE),
        GRADLE,
        &[
            ("settings.gradle", "include \"old\"\n"),
            ("build.gradle", "\n"),
            ("old/build.gradle", &set_up),
            (&format!("old/{APP}"), &app),
        ],
        &[],
    );
    sample.git(&["rm", "--quiet", APP]);
    sample.git(&["mv", "old", "new"]);
    sample.commit(&[("settings.gradle", "include \"new\"\n")]);
    sample.check().expect(1, TEAM_PASSES);
}

// WRK-2. dod's own pick may not judge where a setup stands that dod cannot read.
#[test]
fn r1_a_setup_that_dod_cannot_read_leaves_its_tool_not_run() {
    let plugins = "plugins {\n  java\n  id(\"com.diffplug.spotless\") version \"8.12.0\"\n}\n";
    let spotless = "extensions.configure<com.diffplug.gradle.spotless.SpotlessExtension>(\"spotless\") {\n  \
                    java { palantirJavaFormat(\"2.90.0\") }\n}\n";
    let unread = "lint: not run: PMD could not read all of the code";
    let pmd = "pmd.ruleSetFiles = files(\"config/own.xml\")\n";
    let tasks = "tasks.withType<Pmd> { ruleSetFiles = files(\"config/own.xml\") }\n";
    let twice =
        "pmd { toolVersion = \"7.28.0\" }\npmd { setRuleSetFiles(files(\"config/own.xml\")) }\n";
    for (more, line) in [
        (
            spotless,
            "format: not run: build.gradle.kts sets up Spotless in a way that dod does not read",
        ),
        (
            "",
            "format: not run: build.gradle.kts names Spotless, and no build file says what it does",
        ),
        (pmd, unread),
        (tasks, unread),
        (twice, unread),
    ] {
        let script = format!("{plugins}{more}");
        let run = linted(&[("build.gradle.kts", &script), (APP, CLEAN)], &[]).check();
        run.expect(1, line);
    }
}

/// Each check of Java with its tool, as a report names the tool.
const TOOLS: [(&str, &str, &str); 4] = [
    ("format", "google-java-format", "google-java-format"),
    ("lint", "PMD", "pmd"),
    ("lint", "Checkstyle", "checkstyle"),
    ("types", "Maven", "mvn"),
];

#[test]
fn r1_tools_for_java_that_nothing_pins_are_not_run() {
    let run = pinned("", MAVEN, &[], &[]).check();
    for (rule, name, tool) in TOOLS {
        let found = version(tool);
        run.expect(
            1,
            &format!(
                "{rule}: not run: no tracked pin file names an exact {name} version, found {found}"
            ),
        );
    }
}

#[test]
fn r1_tools_for_java_one_version_off_are_not_run_and_both_versions_are_named() {
    let pins = "google-java-format 1.1.0\npmd 7.1.0\ncheckstyle 10.1.0\n";
    let run = pinned(&format!("maven 3.1.0\n{pins}"), MAVEN, &[], &[]).check();
    for ((rule, name, tool), pinned) in TOOLS.into_iter().zip(["1.1.0", "7.1.0", "10.1.0", "3.1.0"])
    {
        let found = version(tool);
        run.expect(
            1,
            &format!("{rule}: not run: pinned {name} {pinned} (.tool-versions), found {found}"),
        );
    }
    let gradle = pinned("gradle 8.1\n", GRADLE, &[], &[]).check();
    let found = version("gradle");
    let line = format!("types: not run: pinned Gradle 8.1 (.tool-versions), found {found}");
    gradle.expect(1, &line);
}

// The wrapper of a project names the release that everyone builds it with.
#[test]
fn r1_the_wrapper_of_a_build_pins_it() {
    for (build, file, address) in [
        (
            MAVEN,
            ".mvn/wrapper/maven-wrapper.properties",
            "https://repo.maven.apache.org/maven2/org/apache/maven/apache-maven/3.1.0/apache-maven-3.1.0-bin.zip",
        ),
        (
            GRADLE,
            "gradle/wrapper/gradle-wrapper.properties",
            "https\\://services.gradle.org/distributions/gradle-3.1.0-bin.zip",
        ),
    ] {
        let wrapper = format!("distributionUrl={address}\n");
        let run = pinned("", build, &[(file, &wrapper)], &[]).check();
        let name = if build == MAVEN { "Maven" } else { "Gradle" };
        let line = format!(
            "types: not run: pinned {name} 3.1.0 ({file}), found {}",
            version(build)
        );
        run.expect(1, &line);
    }
}

#[test]
fn r1_the_lint_and_types_of_java_wait_for_the_pinned_java() {
    let pins = format!("java 17.0.1\n{}{}", build_pin(MAVEN), lint_pins());
    let main = [
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", BATS_LAYERS),
        ("pom.xml", &pom("")),
        (APP, CLEAN),
    ];
    let run = Sample::unpinned(&main, &[]).check();
    let found = java();
    for rule in ["lint", "types"] {
        let line = format!("{rule}: not run: pinned java 17.0.1 (.tool-versions), found {found}");
        run.expect(1, &line);
    }
}

// Several modules in one project are how most Java is built.
#[test]
fn each_module_of_a_maven_project_is_judged() {
    let root = pom("").replace(
        "  <properties>",
        "  <packaging>pom</packaging>\n  <modules><module>core</module><module>app</module></modules>\n  \
         <properties>",
    );
    let module = |name: &str, more: &str| {
        format!(
            "<project xmlns=\"http://maven.apache.org/POM/4.0.0\">
  <modelVersion>4.0.0</modelVersion>
  <parent><groupId>sample</groupId><artifactId>sample</artifactId><version>1</version></parent>
  <artifactId>{name}</artifactId>
{more}</project>
"
        )
    };
    let needs = "  <dependencies><dependency><groupId>sample</groupId><artifactId>core</artifactId>\
                 <version>1</version></dependency></dependencies>\n";
    let core = CLEAN.replace("App", "Core");
    let app = CLEAN.replace("return 1", "return Core.one()");
    let main = [
        ("pom.xml", root.as_str()),
        ("core/pom.xml", &module("core", "")),
        ("app/pom.xml", &module("app", needs)),
        (APP, CLEAN),
        ("core/src/main/java/sample/Core.java", &core),
        ("app/src/main/java/sample/App.java", &app),
    ];
    let sample = pinned(&build_pin(MAVEN), MAVEN, &main, &[]);
    let run = sample.check();
    run.expect(1, "types: pass: Java files compiled: 2");
    assert!(
        run.out.contains(&format!("no build compiles {APP}")),
        "{}",
        run.out
    );

    sample.commit(&[(
        "app/src/main/java/sample/App.java",
        &app.replace("one();\n  }", "two();\n  }"),
    )]);
    let run = sample.check();
    run.opens_as(
        1,
        "app/src/main/java/sample/App.java:9",
        "",
        "cannot find symbol",
    );
}
