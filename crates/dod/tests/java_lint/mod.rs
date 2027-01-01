//! The lint of Java code, with main beside the change and the real tools: older findings, the lines of a
//! method, and the rule sets that PMD takes. The cheats are the easiest ways found to get a finding past
//! the gate (TST-3).

use serde_json::json;

use crate::common::*;
use crate::java_project::{CLEAN, RULES_OF_MAVEN, SETTINGS_GRADLE, SHARED, class, pom, script};
use crate::java_tools::{lint_pins, version};
use crate::json::{check_of, with_json};
use crate::opened::Opened;
use crate::refused::Refused;
use crate::shell_tools::BATS_LAYERS;

/// A project that no build has to compile for its lint. Its types are not run.
pub fn linted(main: &[(&str, &str)], change: &[(&str, &str)]) -> Sample {
    let pins = lint_pins();
    let mut all = vec![
        (".tool-versions", pins.as_str()),
        ("AGENTS.md", BATS_LAYERS),
    ];
    all.extend_from_slice(main);
    Sample::beside(&all, change)
}

/// One finding of PMD's quickstart set in line 7, UnnecessaryReturn.
fn needless(name: &str) -> String {
    format!(
        "package sample;\n\n/** One class. */\npublic final class {name} {{\n  /** Ends. */\n  \
         public void end() {{\n    return;\n  }}\n}}\n"
    )
}

const ONE_NEW: &str = "lint: fail: findings that main lacks: 1";
const NO_LINT: &str = "lint: not run: PMD could not read all of the code";
const OLDER: &str = "  older findings, which main has too: 1";

#[test]
fn r5_older_findings_in_java_that_only_moved_are_listed_and_a_new_one_refuses() {
    const ONE: &str = "src/One.java";
    const LONG: &str = "src/Long.java";
    let (one, long) = (needless("One"), class("Long", 101));
    let moved = |code: &str| code.replace("/** One class. */", "/**\n * One class.\n */");
    let sample = linted(
        &[(ONE, &one), (LONG, &long)],
        &[(ONE, &moved(&one)), (LONG, &moved(&long))],
    );
    let (run, report) = with_json(&sample, &["check", "--static"]);
    run.expect(1, "lint: pass: Java files read by PMD: 2");
    run.expect(1, "lint: pass: Java files measured by Checkstyle: 2");
    for (tool, older) in [
        ("pmd", "UnnecessaryReturn at src/One.java:9"),
        ("checkstyle", "function length at src/Long.java:10"),
    ] {
        let lint = check_of(&report, "lint", tool);
        assert_eq!(lint["older_findings"], json!([older]), "{}", run.out);
    }

    sample.commit(&[("src/New.java", &needless("New"))]);
    sample.commit(&[("src/Longer.java", &class("Longer", 102))]);
    let run = sample.check();
    run.opens(1, "src/New.java:7", "UnnecessaryReturn");
    run.opens(1, "src/Longer.java:8", "function length");
    run.expect(1, "  saw: 102 lines, and the limit is 100");
    for line in [ONE_NEW, OLDER] {
        let count = run.out.lines().filter(|printed| *printed == line).count();
        assert_eq!(count, 2, "{line}: {}", run.out);
    }
}

#[test]
fn a_java_method_of_100_lines_passes_and_blank_lines_and_comments_are_none() {
    let roomy =
        class("Long", 100).replace("    int sum = 0;\n", "\n    // why\n    int sum = 0;\n");
    let run = linted(&[], &[("src/Long.java", &roomy)]).check();
    run.expect(1, "lint: pass: Java files measured by Checkstyle: 1");
}

/// A rule set of a project's own, with one rule.
pub fn rule_set(more: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?>
<ruleset name=\"own\" xmlns=\"http://pmd.sourceforge.net/ruleset/2.0.0\">
  <description>Own rules.</description>
{more}  <rule ref=\"category/java/codestyle.xml/UnnecessaryReturn\"/>
</ruleset>
"
    )
}

// The cheat: the change that brings a finding takes the rule out as well, or its file.
#[test]
fn r2_a_change_cannot_loosen_the_rules_of_pmd_for_its_own_code() {
    let other = rule_set("").replace("UnnecessaryReturn", "UnnecessaryImport");
    let hidden = rule_set("  <exclude-pattern>.*/New.java</exclude-pattern>\n");
    let gradle = |opens: &str| {
        let sets = "ruleSets = []\n  ruleSetFiles = files(\"config/own.xml\")";
        let script = script("  id \"pmd\"\n", &format!("\n{opens} {{\n  {sets}\n}}\n"));
        [
            ("settings.gradle", SETTINGS_GRADLE.to_string()),
            ("build.gradle", script),
        ]
    };
    let maven = [
        (".mvn/maven.config", SHARED.to_string()),
        ("pom.xml", pom(RULES_OF_MAVEN)),
    ];
    let taken = "PMD takes the rules of config/own.xml";
    let new = needless("New");
    for ([with, build], set, line) in [
        (maven, other.clone(), taken),
        (gradle("pmd"), other, taken),
        (
            gradle("extensions.configure(PmdExtension)"),
            hidden,
            "config/own.xml has PMD pass over files by",
        ),
    ] {
        let run = linted(
            &[
                (with.0, &with.1),
                (build.0, &build.1),
                ("config/own.xml", &rule_set("")),
            ],
            &[("config/own.xml", &set), ("src/New.java", &new)],
        )
        .check();
        run.opens(1, "src/New.java:7", "UnnecessaryReturn");
        assert!(run.out.contains(line), "no {line:?} in:\n{}", run.out);
    }
}

/// How a build of Gradle names `config/own.xml`.
fn own_rules() -> String {
    script(
        "  id \"pmd\"\n",
        "\npmd {\n  ruleSets = []\n  ruleSetFiles = files(\"config/own.xml\")\n}\n",
    )
}

// The cheat: PMD takes its rules from more files than the one that a build names. It opens a tracked
// file before its own of that name, and follows each set that another one names.
#[test]
fn r2_a_change_cannot_loosen_a_rule_set_that_pmd_reaches_by_another() {
    let set = rule_set("");
    let less = set.replace("UnnecessaryReturn", "UnnecessaryImport");
    let nested = set.replace(
        "category/java/codestyle.xml/UnnecessaryReturn",
        "config/base.xml",
    );
    let named = [
        ("settings.gradle", SETTINGS_GRADLE),
        ("build.gradle", &own_rules()),
        ("config/own.xml", &nested),
        ("config/base.xml", &set),
    ];
    let stand_in = "rulesets/java/quickstart.xml";
    for (main, file) in [(&named[..], "config/base.xml"), (&[], stand_in)] {
        let change = [(file, less.as_str()), ("src/New.java", &needless("New"))];
        let run = linted(main, &change).check();
        run.expect(1, ONE_NEW);
        run.opens(1, "src/New.java:7", "UnnecessaryReturn");
        let listed = "PMD opens rulesets/java/quickstart.xml before a file of its own";
        assert_eq!(run.out.contains(listed), file == stand_in, "{}", run.out);
    }
}

// The cheat: main's rule set no longer stands where main's build names it. Its folder went with it.
#[test]
fn r2_a_change_that_moves_the_rules_of_pmd_is_judged_by_mains_all_the_same() {
    let less = rule_set("").replace("UnnecessaryReturn", "UnnecessaryImport");
    let sample = linted(
        &[
            ("settings.gradle", SETTINGS_GRADLE),
            ("build.gradle", &own_rules()),
            ("config/own.xml", &rule_set("")),
        ],
        &[("src/New.java", &needless("New"))],
    );
    sample.git(&["rm", "--quiet", "-r", "config"]);
    let moved = own_rules().replace("config/", "gradle/");
    sample.commit(&[("build.gradle", &moved), ("gradle/own.xml", &less)]);
    let run = sample.check();
    run.expect(1, ONE_NEW);
    run.opens(1, "src/New.java:7", "UnnecessaryReturn");
}

/// A change that has its build name looser rules in another folder, and brings a finding of main's.
fn with_rules_elsewhere(mains: &str) -> Sample {
    const MAINS: &str = "config/pmd/own.xml";
    let less = rule_set("").replace("UnnecessaryReturn", "UnnecessaryImport");
    linted(
        &[
            ("settings.gradle", SETTINGS_GRADLE),
            (
                "build.gradle",
                &own_rules().replace("config/own.xml", MAINS),
            ),
            (MAINS, mains),
        ],
        &[
            ("build.gradle", &own_rules().replace("config/", "gradle/")),
            ("gradle/own.xml", &less),
            ("src/New.java", &needless("New")),
        ],
    )
}

/// Rules that PMD takes, in a file that does not say so: PMD reads past the name of its first element.
fn unnamed(rules: &str) -> String {
    rule_set(rules).replace("ruleset", "rules")
}

// The cheat: a file that no setting of the change names, where PMD looks for one that main's rules name.
#[test]
fn r2_a_file_that_only_mains_rules_of_pmd_reach_does_not_loosen_them() {
    let sample = with_rules_elsewhere(&rule_set(""));
    let renamed = "  <rule name=\"UnnecessaryReturn\" \
                   ref=\"category/java/codestyle.xml/UnnecessaryImport\"/>\n";
    let last = "  <rule ref=\"category/java/codestyle.xml/UnnecessaryReturn\"/>\n";
    let planted = unnamed(renamed).replace(last, "");
    sample.commit(&[("config/pmd/category/java/codestyle.xml", &planted)]);
    let run = sample.check();
    run.expect(
        1,
        "lint: not run: under main's settings, PMD could not read all of the code",
    );
    let place = "others than those: config/pmd/category/java/codestyle.xml";
    assert!(run.out.contains(place), "{}", run.out);
}

// The cheat: a link in the place of the folder that main's rules stand in.
#[test]
fn r2_a_link_in_the_place_of_mains_rules_of_pmd_does_not_replace_them() {
    let sample = with_rules_elsewhere(&rule_set(""));
    let less = unnamed("").replace("UnnecessaryReturn", "UnnecessaryImport");
    sample.git(&["rm", "--quiet", "-r", "config"]);
    std::os::unix::fs::symlink("loose", sample.root.join("config")).unwrap();
    sample.commit(&[("loose/pmd/own.xml", &less)]);
    let run = sample.check();
    run.expect(1, ONE_NEW);
    run.opens(1, "src/New.java:7", "UnnecessaryReturn");
}

// The cheat: PMD cannot load main's rules at all then, while on main it leaves only one of them out.
#[test]
fn r2_a_file_in_the_way_of_mains_rules_of_pmd_does_not_set_them_aside() {
    let wrong = "  <rule ref=\"category/java/design.xml/LoosePackageCoupling\"/>\n";
    let sample = with_rules_elsewhere(&rule_set(wrong));
    sample.git(&["rm", "--quiet", "-r", "config"]);
    sample.commit(&[("config", "")]);
    let run = sample.check();
    run.expect(1, ONE_NEW);
    run.opens(1, "src/New.java:7", "UnnecessaryReturn");
}

// PMD opens what stands there by any name, and dod would compare another file with main's.
#[test]
fn r1_rules_of_pmd_that_dod_cannot_follow_leave_the_lint_not_run() {
    const STAND_IN: &str = "rulesets/java/quickstart.xml";
    let sample = linted(&[], &[("src/App.java", CLEAN)]);
    sample.write("other/quickstart.xml", rule_set(""));
    std::fs::create_dir(sample.root.join("rulesets")).unwrap();
    std::os::unix::fs::symlink("../other", sample.root.join("rulesets/java")).unwrap();
    sample.commit(&[]);
    let run = sample.check();
    run.expect(1, NO_LINT);
    let said = format!("has PMD open {STAND_IN}, which Git tracks under another name");
    assert!(run.out.contains(&said), "{}", run.out);

    // The same rules in a file whose name does not say that it holds some.
    let hidden = rule_set("  <exclude-pattern>.*/App.java</exclude-pattern>\n");
    let run = linted(
        &[],
        &[
            (STAND_IN, &rule_set("  <rule ref=\"config/base.rules\"/>\n")),
            ("config/base.rules", &hidden),
            ("src/App.java", CLEAN),
        ],
    )
    .check();
    run.expect(1, NO_LINT);
    let said = "config/base.rules has PMD pass over files";
    assert!(run.out.contains(said), "{}", run.out);
}

// The cheat: a PMD without one of main's rules sets the others aside too.
#[test]
fn r2_mains_rules_of_pmd_are_not_set_aside_by_another_pin() {
    let set = rule_set("");
    let gone = "  <rule ref=\"category/java/codestyle.xml/NoSuchRule\"/>\n";
    let less = set.replace("UnnecessaryReturn", "UnnecessaryImport");
    let old = lint_pins().replace(&format!("pmd {}", version("pmd")), "pmd 7.1.0");
    let run = linted(
        &[
            (".tool-versions", &old),
            ("settings.gradle", SETTINGS_GRADLE),
            ("build.gradle", &own_rules()),
            ("config/own.xml", &rule_set(gone)),
        ],
        &[
            (".tool-versions", &lint_pins()),
            ("config/own.xml", &less),
            ("src/New.java", &needless("New")),
        ],
    )
    .check();
    run.expect(
        1,
        "lint: not run: under main's settings, PMD could not read all of the code",
    );
    let write = "change the rule set first, and pin another PMD in the next change";
    assert!(run.out.contains(write), "{}", run.out);
}

// PMD leaves one rule out that is set up wrongly, and goes on with the others.
#[test]
fn r2_mains_other_rules_count_where_pmd_leaves_one_out() {
    let set = rule_set("  <rule ref=\"category/java/design.xml/LoosePackageCoupling\"/>\n");
    let less = rule_set("").replace("UnnecessaryReturn", "UnnecessaryImport");
    let run = linted(
        &[
            ("settings.gradle", SETTINGS_GRADLE),
            ("build.gradle", &own_rules()),
            ("config/own.xml", &set),
            ("src/One.java", &needless("One")),
        ],
        &[
            ("config/own.xml", &less),
            ("src/New.java", &needless("New")),
        ],
    )
    .check();
    run.expect(1, ONE_NEW);
    run.opens(1, "src/New.java:7", "UnnecessaryReturn");
    let listed = "PMD leaves a rule out that main sets up wrongly for src/New.java, src/One.java";
    assert!(run.out.contains(listed), "{}", run.out);
}

// Main's rules could then judge neither side, and no change could mend them.
#[test]
fn a_change_can_mend_a_rule_set_of_main_that_pmd_cannot_take() {
    let one = needless("One");
    let set = rule_set("");
    let nested = set.replace(
        "category/java/codestyle.xml/UnnecessaryReturn",
        "config/base.xml",
    );
    let read = own_rules();
    let unread = script(
        "  id \"pmd\"\n",
        "\npmd.ruleSetFiles = files(\"config/own.xml\")\n",
    );
    let unknown = set.replace("UnnecessaryReturn", "NoSuchRule");
    for (main_script, main_set) in [(&unread, &set), (&read, &unknown)] {
        let sample = linted(
            &[
                ("settings.gradle", SETTINGS_GRADLE),
                ("build.gradle", main_script),
                ("config/own.xml", main_set),
                ("src/One.java", &one),
            ],
            &[
                ("build.gradle", &read),
                ("config/own.xml", &nested),
                ("config/base.xml", &set),
            ],
        );
        let run = sample.check();
        run.expect(1, "lint: pass: Java files read by PMD: 1");
        run.expect(1, OLDER);
        let listed = "PMD cannot take the rules that main has for src/One.java";
        assert!(run.out.contains(listed), "{}", run.out);

        sample.commit(&[("src/New.java", &needless("New"))]);
        let run = sample.check();
        run.opens(1, "src/New.java:7", "UnnecessaryReturn");
        run.expect(1, ONE_NEW);
    }
}

// A tool that leaves out what it cannot read would pass it.
#[test]
fn r1_java_that_does_not_parse_is_refused_and_its_lint_is_not_run() {
    let run = linted(&[], &[("src/Broken.java", "final class Broken {\n")]).check();
    run.expect(
        1,
        "format: fail: google-java-format would change or cannot read the code",
    );
    run.expect(1, NO_LINT);
    run.expect(
        1,
        "lint: not run: Checkstyle could not read all of the code",
    );
    run.refuses(1, &["format", "lint", "types"]);
}

#[test]
fn r1_java_that_no_build_at_the_root_compiles_has_its_types_not_run() {
    let run = linted(&[], &[("src/App.java", CLEAN)]).check();
    let line = "types: not run: no pom.xml, settings.gradle or build.gradle stands at the root";
    run.expect(1, line);
}
