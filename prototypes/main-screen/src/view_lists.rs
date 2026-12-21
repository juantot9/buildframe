//! Steps and files: as a side list, as a line of stops, and as the overview map.

use crate::app::{App, Focus, Item};
use crate::doc::files;
use crate::looks::{Look, Theme};
use crate::view::{Hit, Hits, Span, fit, put, put_right, width};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// Filled when reviewed, half when some is left, open when none is reviewed.
fn stop_glyph(app: &App, step: usize) -> &'static str {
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

fn floor(app: &App, t: &Theme) -> Style {
    if app.list_open && !t.bare() { Style::new().bg(t.p.panel) } else { Style::new() }
}

pub fn items(app: &App, t: &Theme, area: Rect, buf: &mut Buffer, hits: &mut Hits) {
    let list = app.items();
    let line = t.look == Look::Timetable;
    // Each Step takes a title of up to two rows, a quiet line and a gap; each file takes one row.
    let title = |step: usize| {
        let room = area.width.saturating_sub(if line { 10 } else { 4 });
        let mut rows = crate::doc::wrap(&app.session.steps[step].title, room as usize);
        if rows.len() > 2 {
            rows.truncate(2);
            rows[1] = fit(&format!("{} …", rows[1]), room, false);
        }
        rows
    };
    let tall = |i: &Item| if let Item::Step(step) = i { title(*step).len() as i32 + 2 } else { 1 };
    let mut starts = Vec::new();
    let mut total = 0;
    for (at, item) in list.iter().enumerate() {
        let after_files = matches!(item, Item::Step(_)) && at > 0 && matches!(list[at - 1], Item::File(..));
        total += after_files as i32;
        starts.push(total);
        total += tall(item);
    }
    let focused = app.focus == Focus::List;
    let here = Item::File(app.cursor.step, app.cursor.file);
    let step_here = Item::Step(app.cursor.step);
    let current = list.iter().position(|i| *i == here).or_else(|| list.iter().position(|i| *i == step_here)).unwrap_or(0);
    let shown = if focused { app.list_at } else { current };
    let height = area.height as i32;
    let from = (starts.get(shown).copied().unwrap_or(0) - height / 2).clamp(0, (total - height).max(0));
    if line {
        for y in area.y..area.bottom().min(area.y + (total - from).max(0) as u16) {
            put(buf, area.x + 7, y, area.right(), &[("│".into(), t.rule())]);
        }
    }
    let end = area.right();
    for (at, item) in list.iter().enumerate() {
        let y = starts[at] - from;
        if y < 0 || y >= height {
            continue;
        }
        let y = area.y + y as u16;
        let row = Rect::new(area.x, y, area.width, 1);
        let chosen = focused && at == app.list_at;
        let is_here = at == current || *item == step_here;
        let plain = if chosen { t.mark() } else if is_here { t.bold() } else { t.text() };
        let soft = if chosen { t.mark() } else { t.quiet() };
        if chosen {
            buf.set_style(row, t.mark());
        } else if at == current && !t.bare() {
            buf.set_style(row, t.here());
        } else {
            buf.set_style(row, floor(app, t));
        }
        hits.push((row, Hit::Item(*item)));
        match item {
            Item::Step(step) => {
                let s = &app.session.steps[*step];
                let (added, removed) = s.size();
                let glyph = stop_glyph(app, *step);
                let meta = if s.files.is_empty() {
                    if s.working { "working".into() } else { "no code changed".to_string() }
                } else {
                    format!("{}  +{added} −{removed}{}", files(s.files.len()), if s.working { "  working" } else { "" })
                };
                let text_x = if line {
                    put(buf, area.x, y, end, &[(format!(" {}", s.time), soft)]);
                    put(buf, area.x + 7, y, end, &[(glyph.into(), if chosen { t.mark() } else { t.ink() })]);
                    area.x + 9
                } else {
                    put(buf, area.x + 1, y, end, &[(glyph.into(), if chosen { t.mark() } else { t.ink() })]);
                    area.x + 3
                };
                let names = title(*step);
                let meta_y = y + names.len() as u16;
                for (at, name) in names.into_iter().enumerate().filter(|(at, _)| y + (*at as u16) < area.bottom()) {
                    let row = Rect::new(area.x, y + at as u16, area.width, 1);
                    if chosen {
                        buf.set_style(row, t.mark());
                    }
                    put(buf, text_x, row.y, end, &[(name, plain)]);
                    hits.push((row, Hit::Item(*item)));
                }
                if meta_y < area.bottom() {
                    let meta = if line { meta } else { format!("{}  {meta}", s.time) };
                    put(buf, text_x, meta_y, end, &[(fit(&meta, end - text_x - 1, false), t.quiet())]);
                    hits.push((Rect::new(area.x, meta_y, area.width, 1), Hit::Item(*item)));
                }
            }
            Item::File(step, file) => {
                let f = &app.session.steps[*step].files[*file];
                let x = if line { area.x + 9 } else { area.x + 3 };
                let who = if f.author.words().is_some() && f.author.short() != "you" { f.author.short() } else { "" };
                let stop = put_right(buf, end - 1, y, &[(who.into(), soft)]);
                let name = fit(f.name(), stop.saturating_sub(x + 3), false);
                put(buf, x, y, stop, &[(format!("{} ", file_glyph(app, *step, *file)), soft), (name, plain)]);
            }
        }
    }
}

/// The narrow version of the list: one stop per Step.
pub fn stops(app: &App, t: &Theme, area: Rect, buf: &mut Buffer) {
    let joint = if t.look == Look::Timetable { "──" } else { "  " };
    let mut spans: Vec<Span> = Vec::new();
    for step in 0..app.session.steps.len() {
        if step > 0 {
            spans.push((joint.into(), t.rule()));
        }
        let glyph = stop_glyph(app, step);
        if step == app.cursor.step {
            spans.push((format!(" {glyph} {} ", app.session.steps[step].time), t.mark()));
        } else {
            spans.push((glyph.into(), t.text()));
        }
    }
    let end = area.right() - 1;
    let total: u16 = spans.iter().map(|s| width(&s.0)).sum();
    if total > end - 2 {
        let from = spans.len().saturating_sub((end as usize - 12) / 3);
        spans.drain(..from);
    }
    put(buf, area.x + 2, area.y, end, &spans);
}

pub fn map(app: &App, t: &Theme, area: Rect, buf: &mut Buffer, hits: &mut Hits) {
    let step = app.cursor.step;
    let s = &app.session.steps[step];
    if s.files.is_empty() {
        let text = s.answer.as_deref().unwrap_or("No code changed in this Step.");
        for (at, part) in crate::doc::wrap(text, area.width.min(76) as usize).into_iter().enumerate() {
            put(buf, area.x, area.y + at as u16, area.right(), &[(part, t.text())]);
        }
        return;
    }
    let count = |who: &str| s.files.iter().filter(|f| f.author.short() == who).count();
    let mut facts = vec![format!("{} left to review", files(app.session.left_in(step)))];
    for (who, words) in [("shell", "changed by shell commands"), ("unknown", "by an unknown author")] {
        if count(who) > 0 {
            facts.push(format!("{} {words}", count(who)));
        }
    }
    let mut y = area.y;
    for part in crate::doc::wrap(&facts.join(" · "), area.width as usize) {
        put(buf, area.x, y, area.right(), &[(part, t.text())]);
        y += 1;
    }
    y += 1;
    let rows = area.bottom().saturating_sub(y) as usize;
    let focused = app.map && app.focus == Focus::Reader;
    let at = if app.map { app.list_at } else { app.cursor.file };
    let from = (at + 1).saturating_sub(rows.saturating_sub(1));
    let most = s.files.iter().map(|f| f.size().0 + f.size().1).max().unwrap_or(1).max(1);
    let bar = if area.width >= 90 { 24 } else if area.width >= 58 { 12 } else { 0 };
    let who = if area.width >= 58 { 9 } else { 0 };
    let end = area.right();
    for (row, (file, f)) in s.files.iter().enumerate().skip(from).take(rows).enumerate() {
        let y = y + row as u16;
        let line = Rect::new(area.x, y, area.width, 1);
        let chosen = focused && file == at;
        if chosen {
            buf.set_style(line, t.mark());
        } else if file == at && !t.bare() {
            buf.set_style(line, t.here());
        }
        hits.push((line, Hit::MapFile(file)));
        let (added, removed) = f.size();
        let (plain, soft) = if chosen { (t.mark(), t.mark()) } else { (t.text(), t.quiet()) };
        let mut x = end - 1;
        if bar > 0 {
            let cells = |n: usize| if n == 0 { 0 } else { (n * bar / most).max(1) };
            let (a, r) = (cells(added), cells(removed));
            let left = x - bar as u16;
            // Added is solid and removed is shaded, so the bar reads without colour.
            let paint = |c| if chosen { t.mark() } else { Style::new().fg(c) };
            put(buf, left, y, x, &[("█".repeat(a), paint(t.p.plus)), ("▒".repeat(r.min(bar - a.min(bar))), paint(t.p.minus))]);
            x = left - 2;
        }
        let size = if f.changes.is_empty() { format!("{:>11}", f.status) } else { format!("{:>5} {:>5}", format!("+{added}"), format!("−{removed}")) };
        x = put_right(buf, x, y, &[(size, soft)]) - 1;
        if who > 0 {
            let words = if f.author.words().is_some() { f.author.short() } else { "" };
            put(buf, x - who, y, x, &[(words.into(), soft)]);
            x -= who + 1;
        }
        let glyph = file_glyph(app, step, file);
        put(buf, area.x + 1, y, x, &[(format!("{glyph} "), soft), (fit(&f.path, x.saturating_sub(area.x + 4), true), plain)]);
    }
}
