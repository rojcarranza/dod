//! What the jobs of a gate on several systems kept. One computer stands in for each system: a sample's
//! code reads `SAMPLE_SYSTEM` where a project's would ask which system it is on.

use std::path::PathBuf;

use serde_json::Value;

use crate::common::{Run, Sample, github};
use crate::json::with_json_in;

/// A rule file's table of tests, below a line that names the systems.
pub fn on_systems(systems: &str, layers: &str) -> String {
    let heading = "## Test layers\n";
    layers.replace(heading, &format!("{heading}\nSystems: {systems}\n"))
}

/// The gate as the job of a system runs it, with the result file that it leaves.
pub fn gate_on(sample: &Sample, system: &str) -> (Run, Value) {
    let (run, report) = with_json_in(sample, &["check"], &[("SAMPLE_SYSTEM", system)]);
    (run, as_on(system, &report))
}

/// The result as a computer with this system writes it.
pub fn as_on(system: &str, report: &Value) -> Value {
    let mut report = report.clone();
    report["system"] = format!("{system}-aarch64").into();
    for check in report["checks"].as_array_mut().unwrap() {
        if let Some(whole) = check.pointer_mut("/lines/whole/0/system") {
            *whole = system.into();
        }
    }
    report
}

/// What the jobs of these systems kept, in a folder of this name.
pub fn kept(sample: &Sample, name: &str, results: &[&Value]) -> PathBuf {
    let files = results.iter().enumerate();
    let files = files.map(|(at, report)| (format!("gate-{at}/result.json"), report.to_string()));
    let files: Vec<(String, String)> = files.collect();
    let files: Vec<_> = files.iter().map(|(name, t)| (&**name, t.clone())).collect();
    unpacked(sample, name, &files)
}

/// Each file in a folder of its own, as GitHub's action unpacks what the jobs kept.
pub fn unpacked(sample: &Sample, name: &str, files: &[(&str, String)]) -> PathBuf {
    let folder = github(&sample.root).join(name);
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir(&folder).unwrap();
    for (name, text) in files {
        let file = folder.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    folder
}
