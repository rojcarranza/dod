//! A terminal of a set size that dod runs in: it reads what dod draws and presses keys.

use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use rustix::process::{ioctl_tiocsctty, setsid};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};

/// Past the slowest answer of dod by far, so that only a drawing that never comes ends here.
const PATIENCE: Duration = Duration::from_secs(60);

pub struct Window {
    child: Child,
    keys: File,
    drawn: Receiver<Vec<u8>>,
    /// All that dod wrote so far.
    pub raw: String,
    bytes: Vec<u8>,
}

impl Window {
    pub fn open(mut dod: Command, columns: u16, rows: u16) -> Self {
        let ours = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&ours).unwrap();
        unlockpt(&ours).unwrap();
        let name = ptsname(&ours, Vec::new()).unwrap();
        // macOS has no size to set before the other side is open.
        let theirs = File::options()
            .read(true)
            .write(true)
            .open(name.to_str().unwrap())
            .unwrap();
        let size = Winsize {
            ws_row: rows,
            ws_col: columns,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        tcsetwinsize(&theirs, size).unwrap();
        let end = || Stdio::from(theirs.try_clone().unwrap());
        dod.stdin(end()).stdout(end()).stderr(end());
        // SAFETY: both are system calls alone, which may stand between a fork and an exec.
        unsafe {
            // Without this dod would ask the terminal that the tests were started from.
            dod.pre_exec(|| {
                setsid()?;
                Ok(ioctl_tiocsctty(std::io::stdin())?)
            });
        }
        let child = dod.spawn().unwrap();
        // Each copy of the other side that stays open would keep the reader from its end.
        drop((dod, theirs));

        let keys = File::from(ours);
        let mut reader = keys.try_clone().unwrap();
        let (send, drawn) = channel();
        std::thread::spawn(move || {
            let mut some = [0; 4096];
            // Linux ends with an error once dod is gone, and macOS with nothing read. Whether the
            // window closes first is chance, and no line may run for that alone (RUN-3).
            while let Ok(count @ 1..) = reader.read(&mut some)
                && send.send(some[..count].to_vec()).is_ok()
            {}
        });
        Self {
            child,
            keys,
            drawn,
            raw: String::new(),
            bytes: Vec::new(),
        }
    }

    pub fn press(&mut self, key: &str) {
        self.keys.write_all(key.as_bytes()).unwrap();
    }

    /// The window once it shows these words. dod draws from the top, so only words of the last row
    /// say that the rows above them are new too.
    pub fn until(&mut self, words: &str) -> String {
        self.wait(words, |shown| shown.contains(words))
    }

    /// Waits for the window to show this and nothing else.
    pub fn becomes(&mut self, whole: &str) {
        self.wait(whole, |shown| shown == whole);
    }

    /// The window once this holds for it. `wanted` says what that is, for whoever reads a failure.
    pub fn wait(&mut self, wanted: &str, is_there: impl Fn(&str) -> bool) -> String {
        let since = Instant::now();
        loop {
            let shown = screen(&self.raw);
            if is_there(&shown) {
                return shown;
            }
            let left = PATIENCE.saturating_sub(since.elapsed());
            let Ok(more) = self.drawn.recv_timeout(left) else {
                panic!("the window never shows\n{wanted}\nand stays at\n{shown}");
            };
            self.take(&more);
        }
    }

    /// The exit code, and what stays in the window when dod is gone.
    pub fn end(&mut self) -> (i32, String) {
        loop {
            match self.drawn.recv_timeout(PATIENCE) {
                Ok(more) => self.take(&more),
                Err(RecvTimeoutError::Disconnected) => break,
                // dod may wait for a key that the test never presses, and `Child::wait` has no limit.
                Err(RecvTimeoutError::Timeout) => {
                    panic!(
                        "dod never ends, and the window stays at\n{}",
                        screen(&self.raw)
                    )
                }
            }
        }
        let code = self.child.wait().unwrap().code().unwrap();
        (code, screen(&self.raw))
    }

    fn take(&mut self, more: &[u8]) {
        self.bytes.extend_from_slice(more);
        // The last letter may have come in part.
        let whole = std::str::from_utf8(&self.bytes);
        let whole = whole.map_or_else(|why| why.valid_up_to(), str::len);
        let whole: Vec<u8> = self.bytes.drain(..whole).collect();
        self.raw.push_str(&String::from_utf8(whole).unwrap());
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

/// What a person sees after all of this was written, without the blanks at the ends. It knows the
/// few orders that dod gives, and refuses any other.
fn screen(raw: &str) -> String {
    let (mut usual, mut own) = (Page::default(), None::<Page>);
    let mut rest = raw.chars();
    while let Some(letter) = rest.next() {
        let page = own.as_mut().unwrap_or(&mut usual);
        match letter {
            '\r' => page.column = 0,
            '\n' => page.row += 1,
            '\u{1b}' => {
                let mut order = String::new();
                for letter in rest.by_ref() {
                    order.push(letter);
                    if letter != '[' && ('@'..='~').contains(&letter) {
                        break;
                    }
                }
                match order.as_str() {
                    "[?1049h" => own = Some(Page::default()),
                    "[?1049l" => own = None,
                    "[K" => {
                        let column = page.column;
                        page.line().truncate(column);
                    }
                    "[2K" => page.line().clear(),
                    "[?25h" | "[?25l" | "[?7h" | "[?7l" => {}
                    _ if order.ends_with('m') => {}
                    // The rest has not come yet.
                    _ if !order.ends_with(|end| ('@'..='~').contains(&end)) || order == "[" => {}
                    _ => {
                        let at = order.strip_prefix('[').and_then(|at| at.strip_suffix('H'));
                        let at = at.and_then(|at| at.split_once(';'));
                        let Some((row, column)) = at else {
                            panic!("dod gave the terminal the order {order:?}")
                        };
                        page.row = row.parse::<usize>().unwrap() - 1;
                        page.column = column.parse::<usize>().unwrap() - 1;
                    }
                }
            }
            letter => page.put(letter),
        }
    }
    own.unwrap_or(usual).text()
}

#[derive(Default)]
struct Page {
    lines: Vec<Vec<char>>,
    row: usize,
    column: usize,
}

impl Page {
    fn line(&mut self) -> &mut Vec<char> {
        if self.lines.len() <= self.row {
            self.lines.resize(self.row + 1, Vec::new());
        }
        &mut self.lines[self.row]
    }

    fn put(&mut self, letter: char) {
        let column = self.column;
        let line = self.line();
        if line.len() <= column {
            line.resize(column + 1, ' ');
        }
        line[column] = letter;
        self.column += 1;
    }

    fn text(&self) -> String {
        let lines = self.lines.iter();
        let lines = lines.map(|line| line.iter().collect::<String>().trim_end().to_string());
        lines.collect::<Vec<_>>().join("\n").trim_end().to_string()
    }
}
