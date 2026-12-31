//! Reads the syntax tree that shfmt gives of a script.

use std::collections::HashSet;
use std::fs::File;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::shell::Shell;
use crate::shell_settings::Tool;
use crate::toolchain::text;
use crate::under_main::named;

/// What `ask` finds in the tree of a script, or why there is no tree.
pub fn read<T: Send>(
    shell: &Shell,
    root: &Path,
    name: &str,
    ask: impl FnOnce(&Value) -> Option<T> + Send,
) -> Result<T, String> {
    let script = File::open(root.join(name)).map_err(|why| why.to_string())?;
    // It writes the tree of what it reads from its input alone. An option that names the dialect
    // keeps `.editorconfig` from naming another.
    let out = shell
        .command(Tool::Shfmt, root)?
        .args(["--to-json", "-ln=auto", "--filename", &named(name)])
        .stdin(script)
        .output()
        .map_err(|why| format!("shfmt did not start: {why}"))?;
    if !out.status.success() {
        return Err(text(&out));
    }
    // A chain of a hundred commands nests the tree that deep, and reading it takes stack.
    const STACK: usize = 256 << 20;
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || {
                let mut json = serde_json::Deserializer::from_slice(&out.stdout);
                json.disable_recursion_limit();
                let tree = Value::deserialize(&mut json).map_err(|why| why.to_string())?;
                let unread = "shfmt's syntax tree is not one that dod can read";
                ask(&tree).ok_or_else(|| unread.into())
            })
            .map_err(|why| why.to_string())?
            .join()
            .unwrap_or_else(|_| Err("the syntax tree could not be read".into()))
    })
}

/// Where a position is in the script, in bytes.
pub fn offset(position: &Value) -> Option<usize> {
    position.get("Offset")?.as_u64()?.try_into().ok()
}

/// The line of a position, counted from 1.
pub fn line(position: &Value) -> Option<usize> {
    position.get("Line")?.as_u64()?.try_into().ok()
}

/// Where each comment starts. A `#` in a here-document is text, which only the tree can tell.
pub fn comments(tree: &Value) -> HashSet<usize> {
    let mut comments = HashSet::new();
    note_comments(tree, &mut comments);
    comments
}

fn note_comments(node: &Value, comments: &mut HashSet<usize>) {
    match node {
        Value::Object(fields) => {
            comments.extend(fields.get("Hash").and_then(offset));
            fields.values().for_each(|f| note_comments(f, comments));
        }
        Value::Array(nodes) => nodes.iter().for_each(|n| note_comments(n, comments)),
        _ => {}
    }
}
