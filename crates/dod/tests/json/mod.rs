//! Reads the report that dod writes for a machine.

use serde_json::Value;

use crate::common::{Run, Sample, run};

/// The report's entry for one tool's check of a rule.
pub fn check_of<'a>(report: &'a Value, rule: &str, tool: &str) -> &'a Value {
    let mut checks = report["checks"].as_array().unwrap().iter();
    checks
        .find(|check| check["rule"] == rule && check["tool"] == tool)
        .unwrap()
}

/// Runs a command and reads back the JSON it wrote outside the sample.
pub fn with_json(sample: &Sample, command: &[&str]) -> (Run, Value) {
    with_json_in(sample, command, &[])
}

/// The same, with these variables set.
pub fn with_json_in(sample: &Sample, command: &[&str], env: &[(&str, &str)]) -> (Run, Value) {
    let folder = Sample::new(&[]);
    let file = folder.root.join("report.json");
    let args = [command, &["--json", file.to_str().unwrap()]].concat();
    let run = run(&sample.root, &args, env);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|why| panic!("{why}: {}", run.out));
    (run, serde_json::from_str(&text).unwrap())
}
