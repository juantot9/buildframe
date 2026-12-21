//! The panel's two lists: Steps with their files, and the user's comments.

use crate::app::{App, Focus, Tab};
use crate::model::{CommentState, Place};
use crate::text::{files, fit, width, wrap};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    Step(usize),
    Folder(usize, String),
    File(usize, usize),
    Comment(Place),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Plain,
    Soft,
    Ink,
    Note,
}

/// One row on screen. `item` is what a click or the cursor means there.
pub struct Line {
    pub item: Option<usize>,
    pub left: Vec<(String, Role)>,
    pub right: String,
}

/// Filled when reviewed, half when some is left, open when none is reviewed.
pub fn stop_glyph(app: &App, step: usize) -> &'static str {
    let total = app.session.steps[step].files.len();
    match app.session.left_in(step) {
        0 if total == 0 => "·",
        0 => "●",
        left if left < total => "◐",
        _ => "○",
    }
}

pub fn file_glyph(app: &App, step: usize, file: usize) -> &'static str {
    if app.session.is_reviewed(step, file) {
        "✓"
    } else if app.session.reopened.contains(&(step, file)) {
        "↻"
    } else {
        "○"
    }
}

pub fn left_words(app: &App, step: usize, list: &[usize]) -> String {
    match list.iter().filter(|f| !app.session.is_reviewed(step, **f)).count() {
        0 => "✓".into(),
        left if left == list.len() => format!("{left}"),
        left => format!("{left} of {}", list.len()),
    }
}

/// Comments that need the user first, then the ones on their way, then the finished ones.
fn group(state: CommentState) -> (usize, &'static str) {
    match state {
        CommentState::Failed | CommentState::Unknown => (0, "Needs a look"),
        CommentState::NotSent => (1, "Not sent"),
        CommentState::Waiting | CommentState::Working => (2, "With the agent"),
        CommentState::Done => (3, "Answered"),
    }
}

pub fn comments(app: &App) -> Vec<Place> {
    let mut all: Vec<Place> = app.session.comments.keys().copied().collect();
    all.sort_by_key(|p| (group(app.session.comments[p].state).0, *p));
    all
}

pub fn items(app: &App) -> Vec<Item> {
    if app.tab == Tab::Comments {
        return comments(app).into_iter().map(Item::Comment).collect();
    }
    let words = app.filter.to_lowercase();
    let mut out = Vec::new();
    for (step, s) in app.session.steps.iter().enumerate() {
        if !words.is_empty() {
            let found: Vec<usize> = (0..s.files.len()).filter(|f| words.split(' ').all(|w| s.files[*f].path.to_lowercase().contains(w))).collect();
            if !found.is_empty() {
                out.push(Item::Step(step));
                out.extend(found.into_iter().map(|f| Item::File(step, f)));
            }
            continue;
        }
        out.push(Item::Step(step));
        if step != app.cursor.step {
            continue;
        }
        if !s.by_folder() {
            out.extend((0..s.files.len()).map(|f| Item::File(step, f)));
            continue;
        }
        for (name, list) in s.folders() {
            let open = list.contains(&app.cursor.file) || app.opened.contains(&(step, name.clone()));
            out.push(Item::Folder(step, name));
            if open {
                out.extend(list.into_iter().map(|f| Item::File(step, f)));
            }
        }
    }
    out
}

/// The item for where the reader is.
pub fn current(app: &App, items: &[Item]) -> usize {
    let Place { step, file, .. } = app.cursor;
    let find = |wanted: Item| items.iter().position(|i| *i == wanted);
    find(Item::Comment(app.cursor)).or_else(|| find(Item::File(step, file))).or_else(|| find(Item::Step(step))).unwrap_or(0)
}

pub fn open(app: &mut App, tab: Tab) {
    app.tab = tab;
    app.filter.clear();
    app.focus = Focus::Panel;
    app.panel_open = app.geometry().panel.is_none();
    app.panel_at = current(app, &items(app));
}

pub fn choose(app: &mut App, item: Item) {
    let place = match item {
        Item::Step(step) => app.first_left(step),
        Item::File(step, file) => Place::start(step, file),
        Item::Comment(place) => place,
        Item::Folder(step, name) => {
            let key = (step, name);
            if !app.opened.remove(&key) {
                app.opened.insert(key);
            }
            return;
        }
    };
    app.follow = false;
    app.leave_panel();
    app.go(place);
    if app.session.comments.contains_key(&place) {
        app.show_note();
    }
}

/// Space in the panel: mark a file, a folder or a whole Step at once.
pub fn mark(app: &mut App, item: &Item) {
    match item {
        Item::File(step, file) => app.mark_files(*step, &[*file]),
        Item::Step(step) => app.mark_files(*step, &(0..app.session.steps[*step].files.len()).collect::<Vec<_>>()),
        Item::Folder(step, name) => {
            let list = app.session.steps[*step].folders().into_iter().find(|(n, _)| n == name).map_or(vec![], |(_, l)| l);
            app.mark_files(*step, &list);
        }
        Item::Comment(_) => {}
    }
}

pub fn lines(app: &App, items: &[Item], room: u16, timetable: bool, roomy: bool) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let blank = |out: &mut Vec<Line>| out.push(Line { item: None, left: vec![], right: String::new() });
    let mut heading = "";
    for (at, item) in items.iter().enumerate() {
        let add = |out: &mut Vec<Line>, left: Vec<(String, Role)>, right: String| out.push(Line { item: Some(at), left, right });
        match item {
            Item::Step(step) => {
                if at > 0 && roomy {
                    blank(&mut out);
                }
                let s = &app.session.steps[*step];
                let indent = if timetable { "         " } else { "   " };
                let mut names = wrap(&s.title, (room as usize).saturating_sub(indent.len() + 1));
                if names.len() > 2 {
                    names.truncate(2);
                    names[1] = fit(&format!("{} …", names[1]), room.saturating_sub(width(indent) + 1), false);
                }
                let (added, removed) = s.size();
                let mut meta = match s.files.len() {
                    0 if s.working => "working".into(),
                    0 => "no code changed".to_string(),
                    n => format!("{}  +{added} −{removed}", files(n)),
                };
                if s.working && !s.files.is_empty() {
                    meta = format!("working  {meta}");
                }
                for (row, name) in names.into_iter().enumerate() {
                    let glyph = format!("{} ", stop_glyph(app, *step));
                    let lead = match (row, timetable) {
                        (0, true) => vec![(format!(" {} ", s.time), Role::Soft), (glyph, Role::Ink)],
                        (0, false) => vec![(format!(" {glyph}"), Role::Ink)],
                        _ => vec![(indent.into(), Role::Soft)],
                    };
                    add(&mut out, lead.into_iter().chain([(name, Role::Plain)]).collect(), String::new());
                }
                let meta = if timetable { meta } else { format!("{}  {meta}", s.time) };
                add(&mut out, vec![(format!("{indent}{meta}"), Role::Soft)], String::new());
            }
            Item::Folder(step, name) => {
                let list = app.session.steps[*step].folders().into_iter().find(|(n, _)| n == name).map_or(vec![], |(_, l)| l);
                let open = matches!(items.get(at + 1), Some(Item::File(..)));
                let indent = if timetable { "         " } else { "   " };
                add(&mut out, vec![(format!("{indent}{} ", if open { "▾" } else { "▸" }), Role::Soft), (name.clone(), Role::Plain)], left_words(app, *step, &list));
            }
            Item::File(step, file) => {
                let s = &app.session.steps[*step];
                let f = &s.files[*file];
                let who = if matches!(f.author.short(), "shell" | "unknown") { f.author.short() } else { "" };
                let deeper = if s.by_folder() && app.filter.is_empty() { 2 } else { 0 };
                let indent = " ".repeat(if timetable { 9 } else { 3 } + deeper);
                let name = if app.filter.is_empty() { f.name().to_string() } else { fit(&f.path, room.saturating_sub(width(&indent) + 3), true) };
                add(&mut out, vec![(format!("{indent}{} ", file_glyph(app, *step, *file)), Role::Soft), (name, Role::Plain)], who.into());
            }
            Item::Comment(place) => {
                let comment = &app.session.comments[place];
                let title = group(comment.state).1;
                if title != heading {
                    if at > 0 {
                        blank(&mut out);
                    }
                    out.push(Line { item: None, left: vec![(format!(" {title}"), Role::Note)], right: String::new() });
                    heading = title;
                } else if roomy {
                    blank(&mut out);
                }
                let mut text = wrap(&comment.text.replace('\n', " "), room.saturating_sub(5) as usize);
                if text.len() > 2 {
                    text.truncate(2);
                    text[1] += " …";
                }
                for (row, part) in text.into_iter().enumerate() {
                    let lead = if row == 0 { format!(" {} ", comment.state.glyph()) } else { "   ".into() };
                    add(&mut out, vec![(lead, Role::Note), (part, Role::Plain)], String::new());
                }
                let f = &app.session.steps[place.step].files[place.file];
                let number = f.changes.get(place.change).and_then(|c| c.lines.get(place.line)).map_or(0, |l| l.number);
                add(&mut out, vec![(format!("   {}:{number} · Step {}", f.name(), place.step + 1), Role::Soft)], String::new());
            }
        }
    }
    out
}
