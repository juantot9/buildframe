//! Keys and mouse.

use crate::app::{App, Focus, Item, LAYOUTS, Layout, Sample};
use crate::looks::LOOKS;
use crate::menu::{self, Command};
use crate::model::{Comment, CommentState, Place};
use crate::view::{Hit, Hits};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

pub fn key(app: &mut App, event: KeyEvent) {
    if event.modifiers.contains(KeyModifiers::CONTROL) && event.code == KeyCode::Char('c') {
        app.quit = true;
        return;
    }
    match app.focus {
        Focus::Writing => writing(app, event),
        Focus::Menu => in_menu(app, event),
        Focus::List => in_list(app, event),
        Focus::Reader if app.layout == Layout::Overview && app.map => in_map(app, event),
        Focus::Reader => reading(app, event),
    }
}

/// Keys that only exist in this prototype.
fn prototype(app: &mut App, code: KeyCode) -> bool {
    let KeyCode::Char(c) = code else { return false };
    match c {
        '1'..='5' => {
            let at_start = app.cursor == Place::start(app.cursor.step, 0);
            app.layout = LAYOUTS[c as usize - '1' as usize];
            app.map = true;
            app.list_open = false;
            app.settle();
            if at_start {
                app.show_start();
            }
            if app.layout == Layout::Overview {
                app.list_at = app.cursor.file;
            }
        }
        '6'..='9' => app.look = LOOKS[c as usize - '6' as usize],
        '0' => app.dark = !app.dark,
        '-' => app.colour = !app.colour,
        '=' => app.load(match app.sample {
            Sample::Finished => Sample::Working,
            Sample::Working => Sample::Closed,
            Sample::Closed => Sample::Empty,
            Sample::Empty => Sample::Finished,
        }),
        '`' => app.strip = !app.strip,
        _ => return false,
    }
    true
}

fn shared(app: &mut App, code: KeyCode) -> bool {
    if prototype(app, code) {
        return true;
    }
    let command = match code {
        KeyCode::Char('?' | '/' | ':') => {
            app.focus = Focus::Menu;
            app.query.clear();
            app.menu_at = 0;
            return true;
        }
        KeyCode::Char('q') => Command::Quit,
        KeyCode::Char('s') => Command::Send,
        KeyCode::Char('f') => Command::Follow,
        KeyCode::Right => Command::NextStep,
        KeyCode::Left => Command::PreviousStep,
        _ => return false,
    };
    menu::run(app, command);
    true
}

fn reading(app: &mut App, event: KeyEvent) {
    if shared(app, event.code) {
        return;
    }
    let command = match event.code {
        KeyCode::Char(' ') => Command::ReadOn,
        KeyCode::Char('n') => Command::NextChange,
        KeyCode::Char('p') => Command::PreviousChange,
        KeyCode::Char(']') => Command::NextFile,
        KeyCode::Char('[') => Command::PreviousFile,
        KeyCode::Char('c') | KeyCode::Enter => Command::Comment,
        KeyCode::Char('x') => Command::DeleteComment,
        KeyCode::Char('m') => Command::Mark,
        KeyCode::Char('u') => Command::UndoMark,
        KeyCode::Tab => Command::List,
        KeyCode::Esc => {
            app.notice = None;
            if app.layout == Layout::Overview {
                app.map = true;
                app.list_at = app.cursor.file;
            }
            return;
        }
        code => {
            app.follow = false;
            match code {
                KeyCode::Down | KeyCode::Char('j') => app.line(1),
                KeyCode::Up | KeyCode::Char('k') => app.line(-1),
                KeyCode::PageDown => app.page_by(true),
                KeyCode::PageUp => app.page_by(false),
                KeyCode::Home | KeyCode::Char('g') => app.line(-100_000),
                KeyCode::End | KeyCode::Char('G') => app.line(100_000),
                _ => {}
            }
            return;
        }
    };
    menu::run(app, command);
}

fn in_map(app: &mut App, event: KeyEvent) {
    let files = app.session.steps.get(app.cursor.step).map_or(0, |s| s.files.len());
    match event.code {
        KeyCode::Down | KeyCode::Char('j') => app.list_at = (app.list_at + 1).min(files.saturating_sub(1)),
        KeyCode::Up | KeyCode::Char('k') => app.list_at = app.list_at.saturating_sub(1),
        KeyCode::Enter if files > 0 => app.pick(Item::File(app.cursor.step, app.list_at)),
        KeyCode::Char(' ') => menu::run(app, Command::ReadOn),
        KeyCode::Esc if app.geometry().side.is_some() => app.map = false,
        KeyCode::Tab => app.open_list(),
        code => {
            let step = app.cursor.step;
            shared(app, code);
            if app.cursor.step != step {
                app.list_at = app.cursor.file;
            }
        }
    }
}

fn in_list(app: &mut App, event: KeyEvent) {
    let items = app.items();
    let last = items.len().saturating_sub(1);
    match event.code {
        KeyCode::Down | KeyCode::Char('j') => app.list_at = (app.list_at + 1).min(last),
        KeyCode::Up | KeyCode::Char('k') => app.list_at = app.list_at.saturating_sub(1),
        KeyCode::PageDown => app.list_at = (app.list_at + 10).min(last),
        KeyCode::PageUp => app.list_at = app.list_at.saturating_sub(10),
        KeyCode::Enter | KeyCode::Char(' ') => {
            if let Some(item) = items.get(app.list_at) {
                app.follow = false;
                app.pick(*item);
            }
        }
        KeyCode::Tab | KeyCode::Esc => {
            app.focus = Focus::Reader;
            app.list_open = false;
        }
        code => {
            shared(app, code);
        }
    }
}

fn in_menu(app: &mut App, event: KeyEvent) {
    match event.code {
        KeyCode::Esc => app.focus = Focus::Reader,
        KeyCode::Enter => menu::choose(app),
        KeyCode::Down | KeyCode::Tab => app.menu_at = (app.menu_at + 1).min(menu::entries(app).len().saturating_sub(1)),
        KeyCode::Up => app.menu_at = app.menu_at.saturating_sub(1),
        KeyCode::Backspace => {
            app.query.pop();
            app.menu_at = 0;
        }
        KeyCode::Char(c) => {
            app.query.push(c);
            app.menu_at = 0;
        }
        _ => {}
    }
}

pub fn start_writing(app: &mut App) {
    let rows = app.page().rows();
    if !crate::app::has_code(&rows) {
        app.notice = Some("There is no code here to comment on.".into());
        return;
    }
    let empty = Comment { text: String::new(), state: CommentState::NotSent, answer: None, original: None };
    let comment = app.session.comments.entry(app.cursor).or_insert(empty);
    if comment.state != CommentState::NotSent {
        app.notice = Some("This comment was already sent.".into());
        return;
    }
    app.notice = None;
    app.focus = Focus::Writing;
    app.show_note();
}

pub fn delete_comment(app: &mut App) {
    let unsent = app.session.comments.get(&app.cursor).is_some_and(|c| c.state == CommentState::NotSent);
    app.notice = Some(if unsent { "Comment deleted." } else { "There is no unsent comment on this line." }.into());
    if unsent {
        app.session.comments.remove(&app.cursor);
    }
}

pub fn paste(app: &mut App, text: &str) {
    if app.focus == Focus::Writing {
        if let Some(comment) = app.session.comments.get_mut(&app.cursor) {
            comment.text.push_str(&text.replace('\r', "\n"));
        }
        app.show_note();
    }
}

fn writing(app: &mut App, event: KeyEvent) {
    let place: Place = app.cursor;
    let Some(comment) = app.session.comments.get_mut(&place) else { return };
    let newline = event.modifiers.intersects(KeyModifiers::ALT | KeyModifiers::SHIFT);
    match event.code {
        KeyCode::Enter if newline => comment.text.push('\n'),
        KeyCode::Enter | KeyCode::Esc => {
            if comment.text.trim().is_empty() {
                app.session.comments.remove(&place);
            }
            app.focus = Focus::Reader;
            return;
        }
        KeyCode::Backspace => {
            comment.text.pop();
        }
        KeyCode::Char(c) => comment.text.push(c),
        _ => {}
    }
    app.show_note();
}

pub fn mouse(app: &mut App, event: MouseEvent, hits: &Hits) {
    let over = hits.iter().rev().find(|(r, _)| r.contains((event.column, event.row).into())).map(|(_, h)| *h);
    let down = match event.kind {
        MouseEventKind::ScrollDown => 1,
        MouseEventKind::ScrollUp => -1,
        MouseEventKind::Down(MouseButton::Left) => return click(app, over),
        _ => return,
    };
    let listing = app.focus == Focus::Menu || app.list_open || matches!(over, Some(Hit::Item(_) | Hit::MapFile(_)));
    if !listing && app.focus != Focus::Writing {
        app.follow = false;
        app.scroll(down * 3);
    } else if app.focus == Focus::Menu {
        app.menu_at = app.menu_at.saturating_add_signed(down as isize).min(menu::entries(app).len().saturating_sub(1));
    } else if app.focus == Focus::List || app.map {
        app.list_at = app.list_at.saturating_add_signed(down as isize);
        let last = if app.focus == Focus::List { app.items().len() } else { app.session.steps.get(app.cursor.step).map_or(0, |s| s.files.len()) };
        app.list_at = app.list_at.min(last.saturating_sub(1));
    }
}

fn click(app: &mut App, over: Option<Hit>) {
    if app.focus == Focus::Writing {
        return;
    }
    app.follow = false;
    match over {
        Some(Hit::Line(place, row)) => {
            app.focus = Focus::Reader;
            app.cursor = place;
            app.screen_row = row;
        }
        Some(Hit::Item(item)) => app.pick(item),
        Some(Hit::MapFile(file)) => app.pick(Item::File(app.cursor.step, file)),
        Some(Hit::Entry(at)) => {
            app.menu_at = at;
            menu::choose(app);
        }
        None => {
            if matches!(app.focus, Focus::Menu | Focus::List) {
                app.focus = Focus::Reader;
                app.list_open = false;
            }
        }
    }
}
