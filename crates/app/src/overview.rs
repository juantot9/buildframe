//! Everything the session changed: one row per file or folder, one column per Step.

use crate::app::{App, Focus};
use crate::panel::file_glyph;
use buildframe_core::{MANY, Place};

pub struct Row {
    /// The folder's path, or the file's.
    pub path: String,
    pub count: usize,
    pub folder: bool,
    pub open: bool,
    /// Every (Step, file) behind this row.
    pub parts: Vec<(usize, usize)>,
}

/// Opened folders are kept under a Step number no Step has.
const SESSION: usize = usize::MAX;

pub fn rows(app: &App) -> Vec<Row> {
    type Changed = (String, String, Vec<(usize, usize)>);
    let mut paths: Vec<Changed> = Vec::new();
    for (step, s) in app.session.steps.iter().enumerate() {
        for (file, f) in s.files.iter().enumerate() {
            match paths.iter_mut().find(|(p, ..)| *p == f.path) {
                Some((.., parts)) => parts.push((step, file)),
                None => paths.push((f.path.clone(), f.folder(), vec![(step, file)])),
            }
        }
    }
    paths.sort();
    let mut folders: Vec<(String, usize)> = Vec::new();
    for (_, folder, _) in &paths {
        match folders.iter_mut().find(|(n, _)| n == folder) {
            Some((_, count)) => *count += 1,
            None => folders.push((folder.clone(), 1)),
        }
    }
    let grouped = paths.len() > MANY * 2;
    let mut out = Vec::new();
    for (folder, count) in folders {
        let inside = paths.iter().filter(|(_, f, _)| *f == folder);
        let group = grouped && count > 3;
        let open = app.opened.contains(&(SESSION, folder.clone()));
        if group {
            let parts = inside.clone().flat_map(|(.., parts)| parts.clone()).collect();
            out.push(Row { path: folder.clone(), count, folder: true, open, parts });
        }
        if !group || open {
            out.extend(inside.map(|(path, _, parts)| Row {
                path: path.clone(),
                count: 1,
                folder: false,
                open: group,
                parts: parts.clone(),
            }));
        }
    }
    out
}

/// One cell: this row in this Step.
pub fn cell(app: &App, row: &Row, step: usize) -> &'static str {
    let glyphs: Vec<&str> =
        row.parts.iter().filter(|(s, _)| *s == step).map(|(s, f)| file_glyph(app, *s, *f)).collect();
    match glyphs[..] {
        [] => "·",
        _ if glyphs.contains(&"↻") => "↻",
        _ if glyphs.iter().all(|g| *g == "✓") => "✓",
        _ if glyphs.contains(&"✓") => "◐",
        _ => "○",
    }
}

pub fn size(app: &App, row: &Row) -> (usize, usize) {
    row.parts.iter().map(|(s, f)| app.session.steps[*s].files[*f].size()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}

pub fn open(app: &mut App) {
    if app.session.steps.is_empty() {
        return;
    }
    app.focus = Focus::Overview;
    app.over_step = app.cursor.step;
    let here = (app.cursor.step, app.cursor.file);
    let rows = rows(app);
    let find = |folder: bool| rows.iter().position(|r| r.folder == folder && r.parts.contains(&here));
    app.over_row = find(false).or_else(|| find(true)).unwrap_or(0);
}

/// Opens a folder, or reads a file in the chosen Step, or in the latest Step that changed it.
pub fn choose(app: &mut App) {
    let rows = rows(app);
    let Some(row) = rows.get(app.over_row) else { return };
    if row.folder {
        let key = (SESSION, row.path.clone());
        if !app.opened.remove(&key) {
            app.opened.insert(key);
        }
        return;
    }
    let part = row.parts.iter().find(|(s, _)| *s == app.over_step).or(row.parts.last()).copied();
    if let Some((step, file)) = part {
        app.focus = Focus::Reader;
        app.follow = false;
        app.go(Place::start(step, file));
    }
}
