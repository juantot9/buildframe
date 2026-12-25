//! The panel's two lists: Steps with their files, and the user's comments.

use crate::app::{App, Focus, Tab};
use crate::text::{files, fit, when, width, wrap};
use crate::tree::{self, Node};
use buildframe_core::{CommentState, Mark, Place, Step, StepKind};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    /// The Steps before the latest, behind one row.
    Earlier,
    Step(usize),
    Folder(usize, String),
    File(usize, usize),
    /// The folders of a big Step that did not fit, or did once this was opened.
    More(usize, usize),
    Comment(Place),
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

/// The Step with the agent's latest changes. It and what came after it are always listed.
fn latest(app: &App) -> usize {
    let steps = &app.session.steps;
    let agents = |s: &Step| !matches!(s.kind, StepKind::Yours | StepKind::Outside);
    steps.iter().rposition(agents).unwrap_or(steps.len().saturating_sub(1))
}

/// Older than the latest and not being read: it waits behind the Earlier row. Commits are read from
/// the first one on, so none of them is old.
pub fn is_earlier(app: &App, step: usize) -> bool {
    !app.is_loose() && step < latest(app) && step != app.cursor.step
}

pub fn items(app: &App) -> Vec<Item> {
    if app.tab == Tab::Comments {
        return comments(app).into_iter().map(Item::Comment).collect();
    }
    // Filtering looks in every Step and opens every folder; the names stay the same.
    let words = app.filter.to_lowercase();
    let filtered = !words.is_empty();
    // By file name first. Folders count only when no name matches, or when the user types a slash.
    let holds = |text: &str| words.split(' ').all(|w| text.to_lowercase().contains(w));
    let by_name = !words.contains('/') && app.session.steps.iter().flat_map(|s| &s.files).any(|f| holds(f.name()));
    let mut out = Vec::new();
    if !filtered && (0..app.session.steps.len()).any(|s| is_earlier(app, s)) {
        out.push(Item::Earlier);
    }
    for (step, s) in app.session.steps.iter().enumerate() {
        if !filtered && !app.earlier_open && is_earlier(app, step) {
            continue;
        }
        let fits = |f: &usize| holds(if by_name { s.files[*f].name() } else { &s.files[*f].path });
        let files: Vec<usize> = (0..s.files.len()).filter(fits).collect();
        if filtered && files.is_empty() {
            continue;
        }
        out.push(Item::Step(step));
        if step != app.cursor.step && !filtered {
            continue;
        }
        if !s.by_folder() {
            out.extend(files.into_iter().map(|f| Item::File(step, f)));
            continue;
        }
        let open = |name: &str| app.opened.contains(&(step, name.to_string()));
        out.extend(tree::rows(s, &files, &open, filtered).into_iter().map(|node| match node {
            Node::Folder(name) => Item::Folder(step, name),
            Node::File(file) => Item::File(step, file),
            Node::More(count) => Item::More(step, count),
        }));
    }
    out
}

/// After the session was read again, the list's cursor stays on what it was on.
pub fn stay_on(app: &mut App, chosen: Option<Item>) {
    let items = items(app);
    let same = chosen.and_then(|c| {
        let folded = matches!(c, Item::Step(s) if is_earlier(app, s));
        items.iter().position(|i| *i == c).or_else(|| folded.then_some(0))
    });
    app.panel_at = same.unwrap_or_else(|| current(app, &items));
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
    let path = app.session.steps.get(step).and_then(|s| s.files.get(file)).map_or("", |f| &f.path);
    let holds = |i: &Item| matches!(i, Item::Folder(s, name) if *s == step && tree::is_under(path, name));
    find(Item::Comment(app.cursor))
        .or_else(|| find(Item::File(step, file)))
        // Its folder is closed: the deepest one shown stands for it.
        .or_else(|| items.iter().rposition(holds))
        .or_else(|| items.iter().position(|i| matches!(i, Item::More(s, _) if *s == step)))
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
    let toggle = |app: &mut App, key: (usize, String)| {
        if !app.opened.remove(&key) {
            app.opened.insert(key);
        }
    };
    let place = match item {
        Item::Earlier => {
            app.earlier_open = !app.earlier_open;
            return stay_on(app, Some(Item::Earlier));
        }
        Item::Folder(step, ref name) => {
            toggle(app, (step, name.clone()));
            return stay_on(app, Some(item));
        }
        Item::More(step, _) => {
            toggle(app, (step, String::new()));
            return stay_on(app, Some(item));
        }
        Item::Step(step) => {
            // The one chosen gets its own place in the list, so the others can fold again.
            app.earlier_open &= !is_earlier(app, step);
            app.first_left(step)
        }
        Item::File(step, file) => Place::start(step, file),
        Item::Comment(place) => place,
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
            app.mark_files(*step, &tree::under(&app.session.steps[*step], name));
        }
        Item::Comment(_) | Item::Earlier | Item::More(..) => {}
    }
}

pub fn lines(app: &App, items: &[Item], room: u16, timetable: bool, roomy: bool) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let blank = |out: &mut Vec<Line>| out.push(Line { item: None, left: vec![], right: String::new() });
    let mut heading = "";
    // The open folders around a row, the outermost first.
    let mut inside: Vec<&str> = Vec::new();
    let start = if timetable { 9 } else { 3 };
    for (at, item) in items.iter().enumerate() {
        let add = |out: &mut Vec<Line>, left: Vec<(String, Role)>, right: String| {
            out.push(Line { item: Some(at), left, right })
        };
        match item {
            Item::Earlier => {
                let old: Vec<i64> = (app.session.steps.iter().enumerate())
                    .filter(|(s, _)| is_earlier(app, *s))
                    .map(|(_, s)| s.started)
                    .collect();
                let words =
                    if old.len() == 1 { "1 earlier Step".into() } else { format!("{} earlier Steps", old.len()) };
                let (from, to) = (when(old[0]), when(old[old.len() - 1]));
                let span = if from == to { from } else { format!("{from}–{to}") };
                let span = if width(&words) + width(&span) + 6 > room { String::new() } else { span };
                let sign = if app.earlier_open { "▾" } else { "▸" };
                add(&mut out, vec![(format!(" {sign} "), Role::Soft), (words, Role::Plain)], span);
            }
            // One line each: they are here to be found again, not read.
            Item::Step(step) if app.filter.is_empty() && is_earlier(app, *step) => {
                let s = &app.session.steps[*step];
                let (added, removed) = s.size();
                let size = if s.files.is_empty() { String::new() } else { format!("+{added} −{removed}") };
                let lead = format!("   {} ", stop_glyph(app, *step));
                let title = s.title.split_whitespace().collect::<Vec<_>>().join(" ");
                let title = fit(&title, room.saturating_sub(width(&lead) + width(&size) + 2), false);
                add(&mut out, vec![(lead, Role::Ink), (title, Role::Plain)], size);
            }
            Item::Step(step) => {
                inside.clear();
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
                let s = &app.session.steps[*step];
                let list = tree::under(s, name);
                inside.retain(|f| tree::is_under(name, f));
                let indent = " ".repeat(start + inside.len() * 2);
                let short = inside.last().map_or(name.as_str(), |f| &name[f.len() + 1..]);
                let open = match items.get(at + 1) {
                    Some(Item::File(_, f)) => tree::is_under(&s.files[*f].path, name),
                    Some(Item::Folder(_, next)) => tree::is_under(next, name),
                    _ => false,
                };
                let (added, removed) =
                    list.iter().map(|f| s.files[*f].size()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
                let count = left_words(app, *step, &list);
                let whole = format!("{count}  +{added} −{removed}");
                // The name matters more than the size where there is no room for both.
                let tight = width(short) + width(&whole) + width(&indent) + 5 > room;
                let right = if tight { count } else { whole };
                let short = fit(short, room.saturating_sub(width(&indent) + width(&right) + 4), true);
                add(
                    &mut out,
                    vec![(format!("{indent}{} ", if open { "▾" } else { "▸" }), Role::Soft), (short, Role::Plain)],
                    right,
                );
                if open {
                    inside.push(name);
                }
            }
            Item::More(step, count) => {
                inside.clear();
                let open = app.opened.contains(&(*step, String::new()));
                let words = if open { "▾ fewer folders".into() } else { format!("▸ {count} more folders") };
                add(&mut out, vec![(format!("{}{words}", " ".repeat(start)), Role::Soft)], String::new());
            }
            Item::File(step, file) => {
                let s = &app.session.steps[*step];
                let f = &s.files[*file];
                let who =
                    if matches!(f.author.short(), "shell" | "shared" | "unknown") { f.author.short() } else { "" };
                let right = if who.is_empty() { f.size_words() } else { format!("{who}  {}", f.size_words()) };
                let mark = if app.session.is_reviewed(*step, *file) { Role::Done } else { Role::Soft };
                inside.retain(|folder| tree::is_under(&f.path, folder));
                let indent = " ".repeat(start + inside.len() * 2);
                let space = room.saturating_sub(width(&indent) + 3 + width(&right) + 2);
                let (name, folder) = named(&f.path, space);
                // Under a folder's own row the folder is already said.
                let folder = if inside.is_empty() { folder } else { String::new() };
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
