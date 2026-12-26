//! Keys and mouse.

use crate::app::{App, Focus, Picking, Tab};
use crate::config::SETTINGS;
use crate::menu::{self, Command};
use crate::view::{Hit, Hits};
use crate::writing::Writing;
use crate::{overview, panel, search};
use buildframe_core::{Comment, CommentState, Place};
use opentui::input::{KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseEventKind};

pub fn key(app: &mut App, event: KeyEvent) {
    app.selection = None;
    if event.modifiers.contains(Modifiers::CTRL) && event.code == KeyCode::Char('c') {
        app.save_typed();
        app.quit = true;
        return;
    }
    let find = event.modifiers.contains(Modifiers::CTRL) && event.code == KeyCode::Char('f');
    if find && matches!(app.focus, Focus::Reader | Focus::Panel | Focus::Overview) {
        return menu::run(app, Command::Search);
    }
    match app.focus {
        Focus::Writing => writing(app, event),
        Focus::Menu => in_menu(app, event),
        Focus::Panel => in_panel(app, event),
        Focus::Settings => in_settings(app, event.code),
        Focus::Overview => in_overview(app, event.code),
        Focus::Reader => reading(app, event),
    }
}

fn reading(app: &mut App, event: KeyEvent) {
    let control = event.modifiers.contains(Modifiers::CTRL);
    let command = match event.code {
        KeyCode::Char('d') if control => return app.page_by(true, 2),
        KeyCode::Char('u') if control => return app.page_by(false, 2),
        KeyCode::Char(' ') if event.modifiers.contains(Modifiers::SHIFT) => Command::ReadBack,
        KeyCode::Char('b') | KeyCode::Backspace => Command::ReadBack,
        KeyCode::Char('/') => Command::Find,
        KeyCode::Char(' ') => Command::ReadOn,
        KeyCode::Char('n') if app.search.is_some() => return search::go(app, true),
        KeyCode::Char('p') if app.search.is_some() => return search::go(app, false),
        KeyCode::Char('n') => Command::NextChange,
        KeyCode::Char('p') => Command::PreviousChange,
        KeyCode::Char('w') => Command::Fresh,
        KeyCode::Char(']') => Command::NextFile,
        KeyCode::Char('[') => Command::PreviousFile,
        KeyCode::Right | KeyCode::Char('l') => Command::NextStep,
        KeyCode::Left | KeyCode::Char('h') => Command::PreviousStep,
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
        KeyCode::Char('e') => Command::Edit,
        KeyCode::Char('r') => Command::Commits,
        KeyCode::Char('q') => Command::Quit,
        KeyCode::Tab => Command::Files,
        code => return moving(app, code),
    };
    menu::run(app, command);
}

fn moving(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Char('?' | ':') => {
            menu::open(app, Picking::Everything);
            return;
        }
        KeyCode::Down | KeyCode::Char('j') => app.line(1),
        KeyCode::Up | KeyCode::Char('k') => app.line(-1),
        KeyCode::PageDown => app.page_by(true, 1),
        KeyCode::PageUp => app.page_by(false, 1),
        KeyCode::Home | KeyCode::Char('g') => app.line(-100_000),
        KeyCode::End | KeyCode::Char('G') => app.line(100_000),
        KeyCode::Escape if app.search.is_some() => app.search = None,
        KeyCode::Escape => app.notice = None,
        _ => return,
    }
    app.follow = false;
}

fn step_by(at: usize, code: KeyCode, count: usize) -> Option<usize> {
    let last = count.saturating_sub(1);
    Some(match code {
        KeyCode::Down | KeyCode::Char('j') => (at + 1).min(last),
        KeyCode::Up | KeyCode::Char('k') => at.saturating_sub(1),
        KeyCode::PageDown => (at + 10).min(last),
        KeyCode::PageUp => at.saturating_sub(10),
        KeyCode::Home | KeyCode::Char('g') => 0,
        KeyCode::End | KeyCode::Char('G') => last,
        _ => return None,
    })
}

fn in_panel(app: &mut App, event: KeyEvent) {
    let code = event.code;
    let items = panel::items(app);
    let typed = app.filtering && matches!(code, KeyCode::Char(_));
    if let Some(at) = step_by(app.panel_at, code, items.len()).filter(|_| !typed) {
        app.panel_at = at;
        return;
    }
    let item = items.get(app.panel_at);
    match code {
        KeyCode::Char(c) if typed => {
            app.filter.push(c);
            app.panel_at = first_file(app);
        }
        KeyCode::Backspace if app.filtering => {
            app.filter.pop();
            app.panel_at = first_file(app);
        }
        KeyCode::Escape | KeyCode::Tab if app.filtering => panel::open(app, Tab::Files),
        KeyCode::Enter => {
            if let Some(item) = item {
                panel::choose(app, item.clone());
            }
        }
        KeyCode::Char(' ' | 'm') => {
            if let Some(item) = item {
                panel::mark(app, item);
            }
        }
        KeyCode::Left | KeyCode::Char('h') if !app.filtering => panel::open(app, Tab::Files),
        KeyCode::Right | KeyCode::Char('l') if !app.filtering => panel::open(app, Tab::Comments),
        KeyCode::Tab | KeyCode::Escape => app.leave_panel(),
        KeyCode::Char('v') if app.tab == Tab::Comments => app.leave_panel(),
        // Commands that make sense from here work without going back first.
        KeyCode::Char('/' | 'v' | 'o' | 's' | 'u' | 'd' | ',' | '?' | 'q') => {
            let stay = matches!(code, KeyCode::Char('s' | 'u' | 'd'));
            let at = app.panel_at;
            reading(app, event);
            if stay {
                app.focus = Focus::Panel;
                app.panel_at = at.min(panel::items(app).len().saturating_sub(1));
            } else if app.focus != Focus::Panel {
                app.panel_open = false;
            }
        }
        _ => {}
    }
}

fn first_file(app: &App) -> usize {
    let items = panel::items(app);
    if app.filter.is_empty() {
        panel::current(app, &items)
    } else {
        items.iter().position(|i| matches!(i, panel::Item::File(..))).unwrap_or(0)
    }
}

fn in_overview(app: &mut App, code: KeyCode) {
    let rows = overview::rows(app);
    if let Some(at) = step_by(app.over_row, code, rows.len()) {
        app.over_row = at;
        return;
    }
    match code {
        KeyCode::Right | KeyCode::Char('l') => app.over_step = (app.over_step + 1).min(app.session.steps.len() - 1),
        KeyCode::Left | KeyCode::Char('h') => app.over_step = app.over_step.saturating_sub(1),
        KeyCode::Enter | KeyCode::Char(' ') => overview::choose(app),
        KeyCode::Escape | KeyCode::Char('o' | 'q') | KeyCode::Tab => app.focus = Focus::Reader,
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
        KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ' | 'l') => app.config.turn(setting, 1),
        KeyCode::Left | KeyCode::Char('h') => app.config.turn(setting, -1),
        KeyCode::Char('r') => app.config = Default::default(),
        KeyCode::Escape | KeyCode::Char(',' | 'q') => return app.focus = Focus::Reader,
        _ => return,
    }
    app.keep_settings();
}

fn in_menu(app: &mut App, event: KeyEvent) {
    // Letters search here, so Ctrl+N and Ctrl+P move without leaving them.
    let control = event.modifiers.contains(Modifiers::CTRL);
    let code = match event.code {
        KeyCode::Char('n') if control && app.picking != Picking::Sessions => KeyCode::Down,
        KeyCode::Char('p') if control && app.picking != Picking::Sessions => KeyCode::Up,
        code => code,
    };
    match code {
        KeyCode::Escape => {
            app.focus = Focus::Reader;
            app.picking = Picking::Everything;
            app.search = None;
        }
        KeyCode::Enter => menu::choose(app),
        KeyCode::Tab if matches!(app.picking, Picking::Commits(..)) => menu::start_range(app),
        KeyCode::Char('p') if control && app.picking == Picking::Sessions => menu::pin(app),
        KeyCode::Char('d') if control && app.picking == Picking::Sessions => menu::delete(app),
        KeyCode::Char(_) if control => {}
        KeyCode::Down | KeyCode::Tab => app.menu_at = (app.menu_at + 1).min(menu::entries(app).len().saturating_sub(1)),
        KeyCode::Up => app.menu_at = app.menu_at.saturating_sub(1),
        KeyCode::Backspace => {
            app.query.pop();
            asked(app);
        }
        KeyCode::Char(c) => {
            app.query.push(c);
            asked(app);
        }
        _ => {}
    }
}

/// What is looked for in the menu is another thing now.
fn asked(app: &mut App) {
    app.menu_at = 0;
    if app.picking == Picking::Lines {
        search::typed(app);
    }
}

pub fn start_writing(app: &mut App) {
    let Place { step, file, change, .. } = app.cursor;
    let code =
        app.session.steps.get(step).and_then(|s| s.files.get(file)).is_some_and(|f| f.changes.get(change).is_some());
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
    let text = comment.text.clone();
    app.notice = None;
    app.writing = Some(Writing::start(app, &text));
    app.focus = Focus::Writing;
    app.show_note();
}

pub fn delete_comment(app: &mut App) {
    let unsent = app.session.comments.get(&app.cursor).is_some_and(|c| c.state == CommentState::NotSent);
    app.notice = Some(if unsent { "Comment deleted." } else { "There is no unsent comment on this line." }.into());
    if unsent {
        app.session.comments.remove(&app.cursor);
        keep_comment(app);
    }
}

pub fn paste(app: &mut App, text: &str) {
    if app.focus == Focus::Writing
        && let Some(writing) = &app.writing
    {
        writing.paste(text);
        written(app);
    } else if app.focus == Focus::Menu {
        app.query += text.lines().next().unwrap_or_default().trim();
        asked(app);
    }
}

/// Takes over what is in the comment box now.
fn written(app: &mut App) {
    let Some(text) = app.writing.as_ref().map(|w| w.area.text()) else { return };
    if let Some(comment) = app.session.comments.get_mut(&app.cursor)
        && comment.text != text
    {
        comment.text = text;
        app.typed();
        app.show_note();
    }
}

/// Saves the comment under the cursor as it is now. While it is typed, `typing.rs` decides when.
pub fn keep_comment(app: &mut App) {
    let place = app.cursor;
    let (Some(anchor), Some(line)) = (app.session.anchor(place), app.session.line(place)) else { return };
    let quote = line.text.clone();
    let text = app.session.comments.get(&place).map(|c| c.text.clone()).unwrap_or_default();
    app.save(|project, session| project.write_comment(session, &anchor, &quote, &text));
}

fn writing(app: &mut App, event: KeyEvent) {
    let done = event.matches("enter") || event.code == KeyCode::Escape;
    if !done {
        if app.writing.as_ref().is_some_and(|w| w.key(&event)) {
            written(app);
        }
        return;
    }
    let place = app.cursor;
    if app.session.comments.get(&place).is_some_and(|c| c.text.trim().is_empty()) {
        app.session.comments.remove(&place);
        app.typed();
    }
    // Left, so saved now: Send can only come after this.
    app.save_typed();
    app.writing = None;
    app.focus = Focus::Reader;
}

pub fn mouse(app: &mut App, event: MouseEvent, hits: &Hits) {
    match event.kind {
        MouseEventKind::Drag(MouseButton::Left) => return app.drag_code(event.x, event.y),
        MouseEventKind::Up(MouseButton::Left) => return app.release_code(event.x, event.y),
        MouseEventKind::Down(MouseButton::Left) if app.on_page() => app.press_code(event.x, event.y),
        _ => {}
    }
    let over = hits.iter().rev().find(|(r, _)| r.contains(event.x, event.y)).map(|(_, h)| h.clone());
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
            app.drag_code(event.x, event.y);
        }
        _ => key(app, KeyEvent::new(code, Modifiers::NONE)),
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
