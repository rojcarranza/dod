//! Reads what the report for a machine says of one rule.

use serde_json::Value;

/// What a report says under a rule that dod checks itself: how it ended, what there is to fix and
/// where, each way to mend that once, and what it lists.
pub fn under(report: &Value, rule: &str) -> Vec<String> {
    by(report, rule, "dod")
}

/// The same for a rule that this tool checks.
pub fn by(report: &Value, rule: &str, tool: &str) -> Vec<String> {
    let text = |value: &Value| value.as_str().unwrap().to_string();
    let mut checks = report["checks"].as_array().unwrap().iter();
    let check = checks.find(|check| check["rule"] == rule && check["tool"] == tool);
    let check = check.unwrap();
    let mut lines = vec![format!(
        "{}: {}",
        text(&check["result"]),
        text(&check["detail"])
    )];
    let all = report["issues"].as_array().unwrap().iter();
    let is_own = |issue: &&Value| issue["rules"].as_array().unwrap().iter().any(|r| r == rule);
    let mut mends = Vec::new();
    for issue in all.filter(is_own) {
        let line = issue["line"].as_u64().map(|line| format!(":{line}"));
        let line = line.unwrap_or_default();
        lines.push(format!(
            "{}{line} {}",
            text(&issue["file"]),
            text(&issue["saw"])
        ));
        let mend = format!("write: {}", text(&issue["fix"]));
        if !mends.contains(&mend) {
            mends.push(mend);
        }
    }
    let listed = check["listed"].as_array().unwrap().iter();
    let listed = listed.map(|listed| format!("listed: {}", text(&listed["saw"])));
    lines.into_iter().chain(mends).chain(listed).collect()
}
