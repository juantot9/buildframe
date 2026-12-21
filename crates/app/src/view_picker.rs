//! The commit picker: find a commit by any of its columns, and see a range before choosing it.

use crate::app::{App, Picking};
use crate::looks::Theme;
use crate::menu::{self, Entry};
use crate::text::{day, fit, width};
use crate::view::{Hit, Hits, Span, put};
use crate::view_windows::window;
use buildframe_core::Commit;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// The rows from the oldest end to the newest, as they appear in the list (newest first).
pub fn range(app: &App) -> Option<(usize, usize)> {
    let Picking::Commits(_, Some(from)) = &app.picking else { return None };
    let here = match menu::entries(app).get(app.menu_at) {
        Some(Entry::Commit(at)) => *at,
        _ => *from,
    };
    Some((here.min(*from), here.max(*from)))
}

/// What to say above the list: what can be searched, what matched, or what the range holds.
fn summary(app: &App, list: &[Commit], shown: usize) -> String {
    if let Some((newest, oldest)) = range(app) {
        let count = oldest - newest + 1;
        let (from, to) = (list[oldest].short(), list[newest].short());
        return if count == 1 {
            "A range of one commit. Move up or down to make it longer.".into()
        } else {
            format!("A range of {count} commits, from {from} to {to}. Move up or down to change its end.")
        };
    }
    match (app.query.is_empty(), shown) {
        (true, _) => "Find a commit by words in its message, its author, or its number.".into(),
        (false, 0) => "No commit has that in its message, author or number.".into(),
        (false, 1) => format!("1 of {} commits matches.", list.len()),
        (false, _) => format!("{shown} of {} commits match.", list.len()),
    }
}

/// Characters of `text` that a word of the search found, so the person sees why a row is here.
fn found(text: &str, query: &str) -> Vec<bool> {
    let lower: Vec<char> = text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
    let mut marked = vec![false; lower.len()];
    for word in query.to_lowercase().split_whitespace() {
        let word: Vec<char> = word.chars().collect();
        if let Some(at) = lower.windows(word.len()).position(|w| w == word.as_slice()) {
            marked[at..at + word.len()].iter_mut().for_each(|m| *m = true);
        }
    }
    marked
}

/// One cell of the table, its found characters underlined and bold.
fn cell(text: &str, room: u16, query: &str, style: Style) -> Vec<Span> {
    let text = fit(text, room, false);
    let marked = found(&text, query);
    let mut out: Vec<Span> = Vec::new();
    for (c, hit) in text.chars().zip(marked) {
        let style = if hit { style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED) } else { style };
        match out.last_mut() {
            Some((last, s)) if *s == style => last.push(c),
            _ => out.push((c.to_string(), style)),
        }
    }
    let used = width(&text);
    out.push((" ".repeat(room.saturating_sub(used) as usize), style));
    out
}

pub fn draw(app: &App, t: &Theme, buf: &mut Buffer, hits: &mut Hits) {
    let Picking::Commits(list, _) = &app.picking else { return };
    let height = app.size.1.saturating_sub(4).min(list.len() as u16 + 9).max(12);
    let area = window(app, t, "Review commits", (104, height), true, buf);
    let end = area.right();
    let typed = format!("{}▏", app.query);
    put(buf, area.x, area.y, end, &[("Find  ".into(), t.quiet()), (typed, t.bold())]);
    let entries = menu::entries(app);
    put(buf, area.x, area.y + 1, end, &[(summary(app, list, entries.len()), t.quiet())]);

    // One author for every commit says nothing on each row.
    let authors = list.iter().map(|c| c.author.as_str()).collect::<std::collections::HashSet<_>>().len();
    let who = if authors > 1 && area.width >= 70 { 18 } else { 0 };
    let (rail, number, when) = (2, 10, 13);
    let message = area.width.saturating_sub(rail + number + when + who + 4);
    let mut head = vec![("  ".into(), t.quiet()), (format!("{:<10}", "Number"), t.quiet())];
    head.extend([(format!("{:<w$}", "Message", w = message as usize + 3), t.quiet())]);
    if who > 0 {
        head.push((format!("{:<18}", "Author"), t.quiet()));
    }
    head.push(("When".into(), t.quiet()));
    put(buf, area.x, area.y + 3, end, &head);

    let rows = area.height.saturating_sub(5) as usize;
    let first = (app.menu_at + 1).saturating_sub(rows);
    let span = range(app);
    for (row, (at, entry)) in entries.iter().enumerate().skip(first).take(rows).enumerate() {
        let Entry::Commit(index) = entry else { continue };
        let commit = &list[*index];
        let y = area.y + 4 + row as u16;
        let line = Rect::new(area.x, y, area.width, 1);
        let chosen = at == app.menu_at;
        let inside = span.is_some_and(|(newest, oldest)| (newest..=oldest).contains(index));
        let (plain, soft) = match (chosen, inside) {
            (true, _) => (t.mark(), t.mark()),
            (false, true) => (t.text().patch(t.here()), t.quiet().patch(t.here())),
            _ => (t.text(), t.quiet()),
        };
        if chosen || inside {
            buf.set_style(line, plain);
        }
        // The rail: where the range starts, runs and ends, readable without colour.
        let mark = match span {
            Some((newest, oldest)) if newest == oldest && *index == newest => "● ",
            Some((newest, _)) if *index == newest => "┬ ",
            Some((_, oldest)) if *index == oldest => "┴ ",
            _ if inside => "│ ",
            _ => "  ",
        };
        let mut spans: Vec<Span> = vec![(mark.into(), if chosen { t.mark() } else { t.ink() })];
        spans.extend(cell(commit.short(), number, &app.query, soft));
        spans.extend(cell(&commit.title, message, &app.query, plain));
        spans.push(("   ".into(), plain));
        if who > 0 {
            spans.extend(cell(&commit.author, who, &app.query, soft));
        }
        spans.push((day(commit.at), soft));
        put(buf, area.x, y, end, &spans);
        hits.push((line, Hit::Entry(at)));
    }
}
