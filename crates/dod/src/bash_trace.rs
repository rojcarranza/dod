//! Has every Bash that the tests start note each command that it runs, and reads from those notes
//! which lines ran.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What Bash reads before each script. It adds to a file of its own process, since a record that
/// two processes write to one pipe at once may come out mixed. Bash 4.1 is the first that can write
/// its trace apart from what a script prints, and 4.3 the first that keeps more than 99 characters
/// of `PS4`, which the path of a script alone may fill.
///
/// A record holds more `+` the deeper Bash is in text that it reads as commands, and then: the
/// line, the file, the process that wrote the record before, this process, the lines of the calls
/// around it, the function and the folder. The command follows.
const SCRIPT: &str = r#"unset -v dod_from
if ((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 403)) &&
	{ exec {dod_trace}>>FOLDER/"$BASHPID"; } 2>/dev/null; then
	printf '\035%s\037%s\037%s\n' "$PWD" "${BATS_TEST_SOURCE-}" "${BATS_TEST_FILENAME-}" >&"$dod_trace"
	BASH_XTRACEFD=$dod_trace
	PS4=$'+\037${LINENO-}\037${BASH_SOURCE-}\037${dod_from-}\037$((dod_from = BASHPID))\037${BASH_LINENO[@]-}\037${FUNCNAME-}\037${PWD-}\037'
	set -x
fi
"#;
/// The oldest Bash whose trace dod can read apart.
pub const OLDEST: (u32, u32) = (4, 3);
/// What the first line of a process starts with, and what stands between two values.
const START: u8 = 0o35;
const BETWEEN: u8 = 0o37;

/// The lines that ran of each file.
pub type Ran = BTreeMap<String, BTreeSet<usize>>;

pub struct BashTrace {
    /// Holds a file for each process of Bash.
    notes: PathBuf,
    script: PathBuf,
}

impl BashTrace {
    /// `folder` is one that nothing else writes in.
    pub fn new(folder: &Path) -> Result<Self, String> {
        let notes = folder.join("notes");
        let script = folder.join("trace.bash");
        let quoted = notes.display().to_string().replace('\'', r"'\''");
        std::fs::create_dir_all(&notes)
            .and_then(|()| {
                let text = SCRIPT.replace("FOLDER", &format!("'{quoted}'"));
                std::fs::write(&script, text)
            })
            .map_err(|why| format!("no temporary folder: {why}"))?;
        Ok(Self { notes, script })
    }

    /// Has a program note what every Bash runs that it starts, itself or through others.
    pub fn follow(&self, command: &mut Command) {
        command.env("BASH_ENV", &self.script);
    }

    /// The lines that ran of each file in the project, by its name from `root`.
    pub fn read(&self, root: &Path) -> Result<Ran, String> {
        let unread = |why: std::io::Error| format!("what Bash noted cannot be read: {why}");
        let mut told = Told::default();
        for file in std::fs::read_dir(&self.notes).map_err(unread)? {
            let file = file.and_then(|file| File::open(file.path()));
            told.read(BufReader::new(file.map_err(unread)?))
                .map_err(unread)?;
        }
        let mut ran = Ran::new();
        for (path, lines) in told.ran {
            let path = told.sources.get(&path).unwrap_or(&path);
            let path = Path::new(path).canonicalize().ok();
            let name = path.as_ref().and_then(|path| path.strip_prefix(root).ok());
            if let Some(name) = name.and_then(Path::to_str) {
                ran.entry(name.into()).or_default().extend(lines);
            }
        }
        Ok(ran)
    }
}

/// What the files of the processes say together.
#[derive(Default)]
struct Told {
    /// The lines that ran, by the path that a script had while it ran.
    ran: HashMap<String, BTreeSet<usize>>,
    /// The file of tests that bats made each script from, whose lines stand at the same numbers.
    sources: HashMap<String, String>,
}

/// One process, as it stands after a record. Another that Bash forks from it starts as its copy.
#[derive(Clone, Default)]
struct Process {
    /// Where it started, which is what the name of a script on a command line starts from.
    folder: String,
    /// The folder that each file was read from which the process named by a relative path.
    read_from: HashMap<String, String>,
    /// The calls around the command: how many there were, and the depth at which each began.
    calls: Vec<(usize, usize)>,
    depth: usize,
}

struct Record<'r> {
    depth: usize,
    line: &'r str,
    source: &'r str,
    before: &'r str,
    process: &'r str,
    calls: usize,
    function: &'r str,
    folder: &'r str,
    command: &'r str,
}

impl Told {
    fn read(&mut self, mut file: impl BufRead) -> std::io::Result<()> {
        let mut processes: HashMap<String, Process> = HashMap::new();
        let mut started = Process::default();
        let mut line = Vec::new();
        while file.read_until(b'\n', &mut line)? > 0 {
            let text = String::from_utf8_lossy(&line);
            if let Some(start) = text.strip_prefix(char::from(START)) {
                started = self.start(start.trim_end_matches('\n'));
            } else if let Some(record) = record(&text) {
                self.note(&record, &mut processes, &started);
            }
            line.clear();
        }
        Ok(())
    }

    fn start(&mut self, line: &str) -> Process {
        let mut values = line.split(char::from(BETWEEN)).map(String::from);
        let folder = values.next().unwrap_or_default();
        // What bats starts before it reads a file names the script alone.
        if let (Some(made), Some(from)) = (values.next(), values.next())
            && !made.is_empty()
            && !from.is_empty()
        {
            self.sources.insert(made, from);
        }
        Process {
            folder,
            calls: vec![(0, 1)],
            depth: 1,
            ..Process::default()
        }
    }

    fn note(
        &mut self,
        record: &Record,
        processes: &mut HashMap<String, Process>,
        started: &Process,
    ) {
        if record.before != record.process {
            let copied = processes.get(record.before).unwrap_or(started).clone();
            processes.insert(record.process.into(), copied);
        }
        let Some(process) = processes.get_mut(record.process) else {
            return;
        };
        let is_named = !process.enter(record);
        if let Some(file) = read_by(record.command) {
            let folder = record.folder.to_string();
            process.read_from.insert(file, folder);
        }
        if is_named
            && !record.source.is_empty()
            && let Ok(line) = record.line.parse()
        {
            let folder = process.read_from.get(record.source);
            let path = Path::new(folder.unwrap_or(&process.folder)).join(record.source);
            let path = path.to_string_lossy().into_owned();
            self.ran.entry(path).or_default().insert(line);
        }
    }
}

impl Process {
    /// Whether Bash read the command from a text of its own, such as that of `$(...)` or `eval`.
    /// It counts the lines of such a text by itself, so the number is no line of the file.
    fn enter(&mut self, record: &Record) -> bool {
        self.calls.retain(|(calls, _)| *calls <= record.calls);
        if self
            .calls
            .last()
            .is_none_or(|(calls, _)| *calls < record.calls)
        {
            // A file is read one level deeper than the command that names it, and a function runs
            // at the level of its call.
            let is_file = match record.function {
                "" => record.calls > 1,
                name => name == "source",
            };
            self.calls
                .push((record.calls, self.depth + usize::from(is_file)));
        }
        self.depth = record.depth;
        self.calls
            .last()
            .is_some_and(|(_, depth)| record.depth > *depth)
    }
}

/// The record that starts on a line. Text of another one may stand before it, where two processes
/// wrote at once.
fn record(line: &str) -> Option<Record<'_>> {
    let (before, values) = line.split_once(char::from(BETWEEN))?;
    let depth = before.len() - before.trim_end_matches('+').len();
    let mut values = values.splitn(8, char::from(BETWEEN));
    let mut next = || values.next();
    let record = Record {
        depth,
        line: next()?,
        source: next()?,
        before: next()?,
        process: next()?,
        calls: next()?.split_whitespace().count(),
        function: next()?,
        folder: next()?,
        command: next()?.trim_end_matches('\n'),
    };
    (depth > 0).then_some(record)
}

/// The file that a command has this Bash read, as it names it.
fn read_by(command: &str) -> Option<String> {
    let command = ["builtin ", "command "]
        .iter()
        .find_map(|word| command.strip_prefix(word))
        .unwrap_or(command);
    let rest = [". ", "source "]
        .iter()
        .find_map(|word| command.strip_prefix(word))?;
    let Some(quoted) = rest.strip_prefix('\'') else {
        return rest.split(' ').next().map(String::from);
    };
    // Bash writes a quote within quotes as `'\''`.
    let mut name = String::new();
    let mut parts = quoted.split('\'');
    name.push_str(parts.next()?);
    while let (Some("\\"), Some(more)) = (parts.next(), parts.next()) {
        name.push('\'');
        name.push_str(more);
    }
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Bash 5.2.15 wrote of a script with these three lines: `both=$(printf 'one\ntwo')`,
    /// `echo "$both"` and `echo done`. Bash 5.3 writes `$'one\ntwo'`, so its records take one line each.
    const TRACE: &str = "\
\x1d/sample\x1f\x1f
++\x1f1\x1fthree.bash\x1f\x1f561989\x1f0\x1f\x1f/sample\x1fprintf 'one\\ntwo'
+\x1f1\x1fthree.bash\x1f\x1f561984\x1f0\x1f\x1f/sample\x1fboth='one
two'
+\x1f2\x1fthree.bash\x1f561984\x1f561984\x1f0\x1f\x1f/sample\x1fecho 'one
two'
+\x1f3\x1fthree.bash\x1f561984\x1f561984\x1f0\x1f\x1f/sample\x1fecho done
";

    // RUN-3: whichever Bash a computer has, the commands after a value with a line break count too.
    #[test]
    fn run_3_a_value_over_several_lines_hides_no_command_after_it() {
        let mut told = Told::default();
        told.read(TRACE.as_bytes()).unwrap();
        assert_eq!(told.ran["/sample/three.bash"], BTreeSet::from([1, 2, 3]));
    }
}
