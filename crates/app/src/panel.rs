//! The panel's two lists: Steps with their files, and the user's comments.

use crate::app::{App, Focus, Tab};
use crate::text::{files, fit, when, width, wrap};
use buildframe_core::{CommentState, Mark, Place};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    /// How many Steps are cleared. Choosing it brings them back.
    Cleared,
    Step(usize),
    Folder(usize, String),
    File(usize, usize),
    Comment(Place),
}

impl Item {
    /// The Step this row is, or is part of.
    pub fn step(&self) -> Option<usize> {
        match self {
            Item::Step(step) | Item::Folder(step, _) | Item::File(step, _) => Some(*step),
            Item::Cleared | Item::Comment(_) => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Plain,
    Soft,
    /// Soft, with its sizes in colour.
    Facts,
    /// The sign of something reviewed.
    Done,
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
    match app.session.mark(step, file) {
        Mark::Reviewed => "✓",
        Mark::Reopened => "↻",
        Mark::Open => "○",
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
        CommentState::Failed | CommentState::Stopped | CommentState::Unknown => (0, "Needs a look"),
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
    // Filtering keeps the same shape and the same names; it only leaves things out.
    let words = app.filter.to_lowercase();
    let filtered = !words.is_empty();
    // By file name first. Folders count only when no name matches, or when the user types a slash.
    let holds = |text: &str| words.split(' ').all(|w| text.to_lowercase().contains(w));
    let by_name = !words.contains('/') && app.session.steps.iter().flat_map(|s| &s.files).any(|f| holds(f.name()));
    let mut out = Vec::new();
    if app.session.cleared > 0 && !filtered {
        out.push(Item::Cleared);
    }
    for (step, s) in app.session.steps.iter().enumerate() {
        let fits = |f: &usize| holds(if by_name { s.files[*f].name() } else { &s.files[*f].path });
        if filtered && !(0..s.files.len()).any(|f| fits(&f)) {
            continue;
        }
        out.push(Item::Step(step));
        if step != app.cursor.step && !filtered {
            continue;
        }
        if !s.by_folder() {
            out.extend((0..s.files.len()).filter(fits).map(|f| Item::File(step, f)));
            continue;
        }
        for (name, mut list) in s.folders() {
            let here = step == app.cursor.step && list.contains(&app.cursor.file);
            let open = filtered || here || app.opened.contains(&(step, name.clone()));
            list.retain(fits);
            if !list.is_empty() {
                out.push(Item::Folder(step, name));
            }
            if open {
                out.extend(list.into_iter().map(|f| Item::File(step, f)));
            }
        }
    }
    out
}

/// How a file is named in every list: its name, then its folder in quiet, cut from the left.
pub fn named(path: &str, room: u16) -> (String, String) {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let name = fit(name, room, false);
    let left = room.saturating_sub(width(&name) + 2);
    let folder = if left < 6 || folder.is_empty() { String::new() } else { format!("  {}", fit(folder, left, true)) };
    (name, folder)
}

/// The item for where the reader is.
pub fn current(app: &App, items: &[Item]) -> usize {
    let Place { step, file, .. } = app.cursor;
    let find = |wanted: Item| items.iter().position(|i| *i == wanted);
    find(Item::Comment(app.cursor))
        .or_else(|| find(Item::File(step, file)))
        .or_else(|| find(Item::Step(step)))
        .unwrap_or(0)
}

pub fn open(app: &mut App, tab: Tab) {
    app.tab = tab;
    app.filter.clear();
    app.filtering = false;
    app.focus = Focus::Panel;
    app.panel_open = app.geometry().panel.is_none();
    app.panel_at = current(app, &items(app));
}

pub fn choose(app: &mut App, item: Item) {
    let place = match item {
        Item::Cleared => return crate::clear::bring_back(app),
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
            let list =
                app.session.steps[*step].folders().into_iter().find(|(n, _)| n == name).map_or(vec![], |(_, l)| l);
            app.mark_files(*step, &list);
        }
        Item::Comment(_) | Item::Cleared => {}
    }
}

pub fn lines(app: &App, items: &[Item], room: u16, timetable: bool, roomy: bool) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let blank = |out: &mut Vec<Line>| out.push(Line { item: None, left: vec![], right: String::new() });
    let mut heading = "";
    for (at, item) in items.iter().enumerate() {
        let add = |out: &mut Vec<Line>, left: Vec<(String, Role)>, right: String| {
            out.push(Line { item: Some(at), left, right })
        };
        match item {
            Item::Cleared => {
                let words = format!("   {} cleared", app.session.cleared);
                add(&mut out, vec![(words, Role::Soft)], "bring back".into());
            }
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
                        (0, true) => vec![(format!(" {} ", when(s.started)), Role::Soft), (glyph, Role::Ink)],
                        (0, false) => vec![(format!(" {glyph}"), Role::Ink)],
                        _ => vec![(indent.into(), Role::Soft)],
                    };
                    add(&mut out, lead.into_iter().chain([(name, Role::Plain)]).collect(), String::new());
                }
                let meta = if timetable { meta } else { format!("{}  {meta}", when(s.started)) };
                add(&mut out, vec![(format!("{indent}{meta}"), Role::Facts)], String::new());
            }
            Item::Folder(step, name) => {
                let list =
                    app.session.steps[*step].folders().into_iter().find(|(n, _)| n == name).map_or(vec![], |(_, l)| l);
                let open = matches!(items.get(at + 1), Some(Item::File(..)));
                let indent = if timetable { "         " } else { "   " };
                let count = left_words(app, *step, &list);
                let name = fit(name, room.saturating_sub(width(indent) + width(&count) + 4), true);
                add(
                    &mut out,
                    vec![(format!("{indent}{} ", if open { "▾" } else { "▸" }), Role::Soft), (name, Role::Plain)],
                    count,
                );
            }
            Item::File(step, file) => {
                let s = &app.session.steps[*step];
                let f = &s.files[*file];
                let who =
                    if matches!(f.author.short(), "shell" | "shared" | "unknown") { f.author.short() } else { "" };
                let right = if who.is_empty() { f.size_words() } else { format!("{who}  {}", f.size_words()) };
                let mark = if app.session.is_reviewed(*step, *file) { Role::Done } else { Role::Soft };
                let indent = " ".repeat(if timetable { 9 } else { 3 } + if s.by_folder() { 2 } else { 0 });
                let space = room.saturating_sub(width(&indent) + 3 + width(&right) + 2);
                let (name, folder) = named(&f.path, space);
                // Under a folder's own row the folder is already said.
                let folder = if s.by_folder() { String::new() } else { folder };
                add(
                    &mut out,
                    vec![
                        (format!("{indent}{} ", file_glyph(app, *step, *file)), mark),
                        (name, Role::Plain),
                        (folder, Role::Soft),
                    ],
                    right,
                );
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
                let where_to = format!("Step {}", place.step + 1);
                let (name, folder) = named(&f.path, room.saturating_sub(9 + width(&where_to)));
                add(&mut out, vec![(format!("   {name}:{number}{folder}"), Role::Soft)], where_to);
            }
        }
    }
    out
}
