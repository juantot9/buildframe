//! The panel's lists as rows of text.

use crate::app::App;
use crate::panel::{Item, behind, file_glyph, group, is_earlier, left_words, main_file, named, stop_glyph};
use crate::text::{files, fit, when, width, wrap};
use crate::tree;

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
                let old: Vec<i64> = behind(app).into_iter().map(|s| app.session.steps[s].started).collect();
                let words = if app.earlier_open { "fewer".into() } else { format!("{} more", old.len()) };
                let fresh = !app.earlier_open && behind(app).into_iter().any(|s| app.fresh_in(s) > 0);
                let words = if fresh { format!("{words}, some new") } else { words };
                let (from, to) = (when(old[0]), when(old[old.len() - 1]));
                let span = if from == to { from } else { format!("{from}–{to}") };
                let span = if width(&words) + width(&span) + 6 > room { String::new() } else { span };
                let sign = if app.earlier_open { "▾" } else { "▸" };
                add(&mut out, vec![(format!(" {sign} {words}"), Role::Soft)], span);
            }
            // One line each: they are here to be found again, not read.
            Item::Step(step) if app.filter.is_empty() && is_earlier(app, *step) => {
                let s = &app.session.steps[*step];
                let (added, removed) = s.size();
                let size = if s.files.is_empty() { String::new() } else { format!("+{added} −{removed}") };
                let size = if app.fresh_in(*step) > 0 { format!("new  {size}") } else { size };
                let lead = format!("   {} ", stop_glyph(app, *step));
                let title = s.title.split_whitespace().collect::<Vec<_>>().join(" ");
                let space = room.saturating_sub(width(&lead) + width(&size) + 2);
                let title = fit(&title, space, false);
                let left = space.saturating_sub(width(&title) + 3);
                let file = main_file(s).filter(|_| left >= 6).map(|f| format!(" · {}", fit(f, left, false)));
                add(
                    &mut out,
                    vec![(lead, Role::Ink), (title, Role::Plain), (file.unwrap_or_default(), Role::Soft)],
                    size,
                );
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
                let fresh = app.fresh_in(*step);
                if fresh > 0 {
                    meta += &format!("  {fresh} new");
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
                inside.retain(|f| tree::holds_folder(f, name));
                let indent = " ".repeat(start + inside.len() * 2);
                let short = inside.last().map_or(name.as_str(), |f| &name[f.len() + 1..]);
                let open = match items.get(at + 1) {
                    Some(Item::File(_, f)) => tree::is_under(&s.files[*f].path, name),
                    Some(Item::Folder(_, next)) => tree::holds_folder(name, next),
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
                let fresh = app.fresh().any(|p| (p.step, p.file) == (*step, *file));
                let words = [if fresh { "new" } else { "" }, who, &f.size_words()];
                let right = words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("  ");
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
