//! The issues in a window of their own, moved through with the keys. It opens once everything is
//! judged, and leaves the window as it was.

use std::io::{Write, stdout};
use std::process::Command;

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{
    self, Clear, ClearType, DisableLineWrap, EnableLineWrap, EnterAlternateScreen,
    LeaveAlternateScreen,
};
use crossterm::{execute, queue};

use crate::issues::Issue;
use crate::report::Report;
use crate::terminal::{Line, Look, clip, length};
use crate::view::{View, one_line};

/// What the keys changed so far.
#[derive(Default)]
struct State {
    /// Which issue is picked, counted from 0.
    picked: usize,
    /// The first line shown of the picked one, when it is opened whole.
    whole: Option<usize>,
    /// What came of the last key, in place of the names of the keys.
    says: Option<String>,
}

/// What a key asks for that changes more than the state.
#[derive(Debug, PartialEq, Eq)]
enum Asks {
    Quit,
    Editor,
}

/// The window while dod draws over it. Dropping it gives the window back.
struct Window;

impl Window {
    fn open() -> std::io::Result<Self> {
        terminal::enable_raw_mode()?;
        let window = Self;
        execute!(stdout(), EnterAlternateScreen, DisableLineWrap, Hide)?;
        Ok(window)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        execute!(stdout(), Show, EnableLineWrap, LeaveAlternateScreen).ok();
        terminal::disable_raw_mode().ok();
    }
}

/// Shows the issues until a key closes them.
///
/// `changed` is what the report is no longer true of.
pub fn open(
    report: &Report,
    changed: Option<&str>,
    root: &std::path::Path,
    color: bool,
) -> std::io::Result<()> {
    let mut window = Some(Window::open()?);
    // What was typed while dod worked was not typed at this list.
    while event::poll(std::time::Duration::ZERO)? {
        event::read()?;
    }
    let mut state = State::default();
    loop {
        let (width, height) = terminal::size()?;
        let (width, height) = (usize::from(width), usize::from(height));
        let view = View {
            report,
            width: Some(width),
        };
        draw(
            &frame(&view, changed, &mut state, width, height),
            width,
            color,
        )?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        let is_control = key.modifiers.contains(KeyModifiers::CONTROL);
        match press(
            key.code,
            is_control,
            &mut state,
            report.issues.len(),
            height,
        ) {
            None => {}
            Some(Asks::Quit) => return Ok(()),
            Some(Asks::Editor) => {
                // An editor may want the whole window for itself.
                drop(window.take());
                state.says = Some(edit(&report.issues[state.picked], root));
                window = Some(Window::open()?);
            }
        }
    }
}

fn draw(lines: &[Line], width: usize, color: bool) -> std::io::Result<()> {
    let mut out = stdout().lock();
    for (row, line) in lines.iter().enumerate() {
        let row = u16::try_from(row).unwrap_or(u16::MAX);
        queue!(out, MoveTo(0, row), Clear(ClearType::CurrentLine))?;
        out.write_all(line.shown(width).text(color).as_bytes())?;
    }
    out.flush()
}

fn press(
    key: KeyCode,
    is_control: bool,
    state: &mut State,
    issues: usize,
    height: usize,
) -> Option<Asks> {
    state.says = None;
    let page = (height / 2).max(1);
    let (back, on) = match key {
        KeyCode::Char('c') if is_control => return Some(Asks::Quit),
        KeyCode::Char('q') => return Some(Asks::Quit),
        KeyCode::Esc => match state.whole.take() {
            Some(_) => return None,
            None => return Some(Asks::Quit),
        },
        KeyCode::Char('o') if issues > 0 => return Some(Asks::Editor),
        KeyCode::Enter if issues > 0 => {
            state.whole = state.whole.or(Some(0));
            return None;
        }
        KeyCode::Up | KeyCode::Char('k') => (1, 0),
        KeyCode::Down | KeyCode::Char('j') => (0, 1),
        KeyCode::PageUp => (page, 0),
        KeyCode::PageDown => (0, page),
        _ => return None,
    };
    match &mut state.whole {
        // `frame` knows how many lines there are, and keeps it to them.
        Some(first) => *first = first.saturating_sub(back) + on,
        None => {
            state.picked = (state.picked.saturating_sub(back) + on).min(issues.saturating_sub(1));
        }
    }
    None
}

/// Every row of the window, from the first to the last.
fn frame(
    view: &View,
    changed: Option<&str>,
    state: &mut State,
    width: usize,
    height: usize,
) -> Vec<Line> {
    let issues = &view.report.issues;
    let changed = Line::new(changed.unwrap_or_default(), Look::Yellow);
    let mut out = vec![header(view.report), changed];
    // A narrow window cuts the end off, and how to leave has to be seen.
    let mut keys = "up and down move   Enter opens it whole   q quits   o opens your editor there";
    // The last row is for the keys.
    let last = height.saturating_sub(1);
    if let Some(issue) = issues.get(state.picked) {
        if let Some(first) = &mut state.whole {
            keys = "up and down move   Esc goes back   q quits   o opens your editor there";
            let lines = folded(&view.opened(issue), width);
            let room = last.saturating_sub(out.len());
            *first = (*first).min(lines.len().saturating_sub(room));
            out.extend(lines.into_iter().skip(*first).take(room));
        } else {
            let room = (last.saturating_sub(3) / 2).clamp(1, issues.len());
            out.extend(rows(issues, state.picked, room, width));
            out.push(Line::new("─".repeat(width), Look::Dim));
            let mut lines = view.excerpt(issue, "  ");
            if !lines.is_empty() {
                lines.push(Line::default());
            }
            lines.extend(view.reasons(issue));
            let mut lines = folded(&lines, width);
            let room = last.saturating_sub(out.len());
            if lines.len() > room {
                let more = lines.len() - room.saturating_sub(1);
                lines.truncate(room.saturating_sub(1));
                let more = format!("  {more} more lines: Enter opens it whole");
                lines.push(Line::new(more, Look::Yellow));
            }
            out.extend(lines);
        }
    } else {
        keys = "q quits";
        out.push(Line::new("nothing to fix", Look::Green));
        let waiting = view.report.waiting.iter();
        out.extend(waiting.map(|wait| Line::new(format!("waiting: {wait}"), Look::Yellow)));
        out.extend(view.unread());
        out.extend(view.unknown_main());
    }
    out.resize_with(last, Line::default);
    out.push(Line::new(state.says.as_deref().unwrap_or(keys), Look::Dim));
    out
}

fn header(report: &Report) -> Line {
    let (left, look) = match report.issues.len() {
        0 if report.verdict == "done" => ("done".into(), Look::Green),
        0 => ("not done".into(), Look::Yellow),
        left => (format!("{left} to fix"), Look::Red),
    };
    let noted: usize = report.checks.iter().map(|check| check.listed.len()).sum();
    let facts = match &report.tag {
        Some(tag) => format!(" in the release {tag}"),
        None => format!(
            ", {} of {} rules met, {noted} noted",
            report.score.met, report.score.of
        ),
    };
    Line::new("dod  ", Look::Bold)
        .and(left, look)
        .and(facts, Look::Dim)
}

/// The issues around the picked one, `room` of them.
fn rows(issues: &[Issue], picked: usize, room: usize, width: usize) -> Vec<Line> {
    let first = picked.saturating_sub(room / 2).min(issues.len() - room);
    let widest = |of: fn(&Issue) -> usize| issues.iter().map(of).max().unwrap_or_default();
    let rule = widest(|issue| length(&issue.rules[0]));
    let place = widest(|issue| length(&issue.place())).min(width / 2);
    let shown = issues.iter().enumerate().skip(first).take(room);
    shown
        .map(|(at, issue)| {
            let mark = if at == picked { ">" } else { " " };
            let row = format!(
                "{mark} {:>2}  {:<rule$}  {:<place$}  {}",
                issue.number,
                issue.rules[0],
                issue.place(),
                one_line(&issue.words)
            );
            let row = clip(&row, width);
            match at == picked {
                true => Line::new(format!("{row:<width$}"), Look::Picked),
                false => Line::plain(row),
            }
        })
        .collect()
}

fn folded(lines: &[Line], width: usize) -> Vec<Line> {
    lines.iter().flat_map(|line| line.folded(width)).collect()
}

/// Opens the person's editor where the issue is, and says what came of it.
fn edit(issue: &Issue, root: &std::path::Path) -> String {
    let Some(file) = &issue.file else {
        return "this one stands in no file".into();
    };
    let set = |name: &str| {
        std::env::var(name)
            .ok()
            .filter(|set| !set.trim().is_empty())
    };
    let Some(editor) = set("VISUAL").or_else(|| set("EDITOR")) else {
        return "no editor is set: put its command in EDITOR".into();
    };
    // It is a command line, such as `code --wait`, and a shell reads it as other programs do.
    let mut command = Command::new("sh");
    command
        .args(["-c", &format!("{editor} \"$@\""), "sh"])
        .args(place_for(&editor, file, issue.line, issue.column))
        .current_dir(root);
    match command.status() {
        Ok(status) if status.success() => format!("opened {} in your editor", issue.place()),
        Ok(status) => format!("your editor ended with {status}"),
        Err(why) => format!("your editor did not start: {why}"),
    }
}

/// How each editor is told of a line. None of them reads another's way.
fn place_for(editor: &str, file: &str, line: Option<usize>, column: Option<usize>) -> Vec<String> {
    let program = program_of(editor);
    // A name that starts as an option does would be read as one.
    let file = format!("./{file}");
    let Some(line) = line else {
        return vec![file];
    };
    let with_column = match column {
        Some(column) => format!("{file}:{line}:{column}"),
        None => format!("{file}:{line}"),
    };
    match program.as_str() {
        "code" | "code-insiders" | "codium" | "cursor" | "windsurf" => {
            vec!["--goto".into(), with_column]
        }
        "zed" | "subl" | "hx" => vec![with_column],
        "vi" | "vim" | "nvim" | "nano" | "emacs" | "emacsclient" | "kak" | "micro" => {
            vec![format!("+{line}"), file]
        }
        // One that dod does not know would take the line for a part of the name.
        _ => vec![file],
    }
}

/// The name of the program that a command line starts, without its folder. Its path stands in quotes
/// or behind backslashes when a letter of it, such as a space, means something to a shell.
fn program_of(command: &str) -> String {
    let mut path = String::new();
    let mut quote = None;
    let mut letters = command.trim_start().chars();
    while let Some(letter) = letters.next() {
        match (quote, letter) {
            (Some(open), _) if letter == open => quote = None,
            // Between single quotes a backslash is a letter like any other.
            (None | Some('"'), '\\') => path.extend(letters.next()),
            (None, '\'' | '"') => quote = Some(letter),
            (None, _) if letter.is_whitespace() => break,
            _ => path.push(letter),
        }
    }
    path.rsplit('/').next().unwrap_or_default().into()
}
