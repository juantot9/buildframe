//! Keys and mouse.

use crate::app::{App, Focus, Sample, Tab};
use crate::config::SETTINGS;
use crate::menu::{self, Command};
use crate::model::{Comment, CommentState, Place};
use crate::view::{Hit, Hits};
use crate::{overview, panel};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

pub fn key(app: &mut App, event: KeyEvent) {
    if event.modifiers.contains(KeyModifiers::CONTROL) && event.code == KeyCode::Char('c') {
        app.quit = true;
        return;
    }
    match app.focus {
        Focus::Writing => writing(app, event),
        Focus::Menu => in_menu(app, event.code),
        Focus::Panel => in_panel(app, event.code),
        Focus::Settings => in_settings(app, event.code),
        Focus::Overview => in_overview(app, event.code),
        Focus::Reader => reading(app, event.code),
    }
}

fn reading(app: &mut App, code: KeyCode) {
    let command = match code {
        KeyCode::Char(' ') => Command::ReadOn,
        KeyCode::Char('n') => Command::NextChange,
        KeyCode::Char('p') => Command::PreviousChange,
        KeyCode::Char(']') => Command::NextFile,
        KeyCode::Char('[') => Command::PreviousFile,
        KeyCode::Right => Command::NextStep,
        KeyCode::Left => Command::PreviousStep,
        KeyCode::Char('c') | KeyCode::Enter => Command::Comment,
        KeyCode::Char('x') => Command::DeleteComment,
        KeyCode::Char('m') => Command::Mark,
        KeyCode::Char('u') => Command::UndoMark,
        KeyCode::Char('s') => Command::Send,
        KeyCode::Char('f') => Command::Follow,
        KeyCode::Char('v') => Command::Comments,
        KeyCode::Char('o') => Command::Overview,
        KeyCode::Char('d') => Command::SideBySide,
        KeyCode::Char(',') => Command::Settings,
        KeyCode::Char('q') => Command::Quit,
        KeyCode::Tab => Command::Files,
        code => return moving(app, code),
    };
    menu::run(app, command);
}

fn moving(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Char('?' | '/' | ':') => {
            app.focus = Focus::Menu;
            app.query.clear();
            app.menu_at = 0;
            return;
        }
        // These three only exist in the prototype.
        KeyCode::Char('=') => {
            return app.load(match app.sample {
                Sample::Finished => Sample::Working,
                Sample::Working => Sample::Closed,
                Sample::Closed => Sample::Empty,
                Sample::Empty => Sample::Finished,
            });
        }
        KeyCode::Char('-') => return app.colour = !app.colour,
        KeyCode::Char('`') => return app.strip = !app.strip,
        KeyCode::Down | KeyCode::Char('j') => app.line(1),
        KeyCode::Up | KeyCode::Char('k') => app.line(-1),
        KeyCode::PageDown => app.page_by(true),
        KeyCode::PageUp => app.page_by(false),
        KeyCode::Home | KeyCode::Char('g') => app.line(-100_000),
        KeyCode::End | KeyCode::Char('G') => app.line(100_000),
        KeyCode::Esc => app.notice = None,
        _ => return,
    }
    app.follow = false;
}

fn step_by(at: usize, code: KeyCode, count: usize) -> Option<usize> {
    let last = count.saturating_sub(1);
    Some(match code {
        KeyCode::Down => (at + 1).min(last),
        KeyCode::Up => at.saturating_sub(1),
        KeyCode::PageDown => (at + 10).min(last),
        KeyCode::PageUp => at.saturating_sub(10),
        KeyCode::Home => 0,
        KeyCode::End => last,
        _ => return None,
    })
}

fn in_panel(app: &mut App, code: KeyCode) {
    let items = panel::items(app);
    if let Some(at) = step_by(app.panel_at, code, items.len()) {
        app.panel_at = at;
        return;
    }
    match code {
        KeyCode::Enter => {
            if let Some(item) = items.get(app.panel_at) {
                panel::choose(app, item.clone());
            }
        }
        KeyCode::Char(' ') if app.filter.is_empty() => {
            if let Some(item) = items.get(app.panel_at) {
                panel::mark(app, item);
            }
        }
        KeyCode::Left | KeyCode::Right | KeyCode::BackTab => panel::open(app, if app.tab == Tab::Files { Tab::Comments } else { Tab::Files }),
        KeyCode::Esc if !app.filter.is_empty() => panel::open(app, Tab::Files),
        KeyCode::Tab | KeyCode::Esc => app.leave_panel(),
        KeyCode::Backspace => {
            app.filter.pop();
            app.panel_at = first_file(app);
        }
        KeyCode::Char(c) if app.tab == Tab::Files => {
            app.filter.push(c);
            app.panel_at = first_file(app);
        }
        _ => {}
    }
}

fn first_file(app: &App) -> usize {
    let items = panel::items(app);
    if app.filter.is_empty() { panel::current(app, &items) } else { items.iter().position(|i| matches!(i, panel::Item::File(..))).unwrap_or(0) }
}

fn in_overview(app: &mut App, code: KeyCode) {
    let rows = overview::rows(app);
    if let Some(at) = step_by(app.over_row, code, rows.len()) {
        app.over_row = at;
        return;
    }
    match code {
        KeyCode::Right => app.over_step = (app.over_step + 1).min(app.session.steps.len() - 1),
        KeyCode::Left => app.over_step = app.over_step.saturating_sub(1),
        KeyCode::Enter | KeyCode::Char(' ') => overview::choose(app),
        KeyCode::Esc | KeyCode::Char('o' | 'q') | KeyCode::Tab => app.focus = Focus::Reader,
        KeyCode::Char('?') => moving(app, code),
        _ => {}
    }
}

fn in_settings(app: &mut App, code: KeyCode) {
    if let Some(at) = step_by(app.settings_at, code, SETTINGS.len()) {
        app.settings_at = at;
        return;
    }
    let setting = SETTINGS[app.settings_at].setting;
    match code {
        KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ') => app.config.turn(setting, 1),
        KeyCode::Left => app.config.turn(setting, -1),
        KeyCode::Char('r') => app.config = Default::default(),
        KeyCode::Esc | KeyCode::Char(',' | 'q') => return app.focus = Focus::Reader,
        _ => return,
    }
    app.settle();
}

fn in_menu(app: &mut App, code: KeyCode) {
    match code {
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
    let Place { step, file, change, .. } = app.cursor;
    let code = app.session.steps.get(step).and_then(|s| s.files.get(file)).is_some_and(|f| f.changes.get(change).is_some());
    if !code {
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
    let over = hits.iter().rev().find(|(r, _)| r.contains((event.column, event.row).into())).map(|(_, h)| h.clone());
    let code = match event.kind {
        MouseEventKind::ScrollDown => KeyCode::Down,
        MouseEventKind::ScrollUp => KeyCode::Up,
        MouseEventKind::Down(MouseButton::Left) => return click(app, over),
        _ => return,
    };
    match app.focus {
        Focus::Writing => {}
        Focus::Reader => {
            app.follow = false;
            app.scroll(if code == KeyCode::Down { 3 } else { -3 });
        }
        _ => key(app, KeyEvent::new(code, KeyModifiers::NONE)),
    }
}

fn click(app: &mut App, over: Option<Hit>) {
    if app.focus == Focus::Writing {
        return;
    }
    let floating = app.panel_open || matches!(app.focus, Focus::Menu | Focus::Settings);
    match over {
        Some(Hit::Line(place, row)) if !floating => {
            app.leave_panel();
            app.follow = false;
            app.cursor = place;
            app.screen_row = row;
        }
        Some(Hit::Panel(item)) => panel::choose(app, item),
        Some(Hit::Tab(tab)) => panel::open(app, tab),
        Some(Hit::Entry(at)) => {
            app.menu_at = at;
            menu::choose(app);
        }
        Some(Hit::Setting(at)) => {
            app.settings_at = at;
            in_settings(app, KeyCode::Right);
        }
        Some(Hit::Cell(row, step)) => {
            app.over_row = row;
            app.over_step = step.unwrap_or(app.over_step);
            overview::choose(app);
        }
        _ if floating => app.leave_panel(),
        _ => {}
    }
}
