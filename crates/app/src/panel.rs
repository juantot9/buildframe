//! The panel's two lists: Steps with their files, and the user's comments.

use crate::app::{App, Focus, Tab};
use crate::text::{fit, width};
use crate::tree::{self, Node};
use buildframe_core::{CommentState, FileChange, Mark, Place, Step, StepKind};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    /// The older Steps, but for the last few, behind one row.
    Earlier,
    Step(usize),
    Folder(usize, String),
    File(usize, usize),
    /// The folders of a big Step that did not fit, or did once this was opened.
    More(usize, usize),
    Comment(Place),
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
pub fn group(state: CommentState) -> (usize, &'static str) {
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

/// Older than the latest and not being read: it takes one line, or waits behind the Earlier row. Commits are read from
/// the first one on, so none of them is old.
pub fn is_earlier(app: &App, step: usize) -> bool {
    !app.is_loose() && step < latest(app) && step != app.cursor.step
}

/// This many earlier Steps are listed without opening anything.
const RECENT: usize = 3;

/// The Steps behind the Earlier row. Never only one: it would take the same room as the row.
pub fn behind(app: &App) -> Vec<usize> {
    let mut old: Vec<usize> = (0..app.session.steps.len()).filter(|s| is_earlier(app, *s)).collect();
    let hidden = old.len().saturating_sub(RECENT);
    old.truncate(if hidden > 1 { hidden } else { 0 });
    old
}

/// "yes do it" says little by itself, so a short message is listed with the file it changed most.
pub fn main_file(step: &Step) -> Option<&str> {
    let short = step.title.split_whitespace().count() <= 3;
    let said = matches!(step.kind, StepKind::Message | StepKind::FromHere);
    // The first of the biggest, as `max_by_key` alone would give the last.
    let size = |f: &&FileChange| f.size().0 + f.size().1;
    step.files.iter().rev().max_by_key(size).filter(|_| short && said).map(|f| f.name())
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
    let behind = if filtered { vec![] } else { behind(app) };
    if !behind.is_empty() {
        out.push(Item::Earlier);
    }
    for (step, s) in app.session.steps.iter().enumerate() {
        if !app.earlier_open && behind.contains(&step) {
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
