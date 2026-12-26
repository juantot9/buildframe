//! The page of code, and comments beside or below it.

use crate::app::{App, Focus};
use crate::canvas::{Buffer, Rect};
use crate::doc::{Body, Code, GUTTER, Piece, Row, Tone};
use crate::geometry::Geometry;
use crate::looks::{Look, Theme};
use crate::panel::{file_glyph, left_words, named};
use crate::text::{fit, width};
use crate::tint::sizes;
use crate::view::{Hit, Hits, Span, bar, put, put_right};
use buildframe_core::{LineKind, Place};
use opentui::style::Style;

pub fn draw(app: &App, t: &Theme, g: &Geometry, buf: &mut Buffer, hits: &mut Hits) {
    let page = app.page();
    let rows = app.rows();
    let top = app.first_shown(&rows);
    let area = g.reader;
    let seen = || rows.iter().enumerate().skip(top).take(area.height as usize);
    let mut start = 0;
    for (at, row) in seen() {
        let y = area.y + (at - top) as u16;
        let line = Rect::new(area.x, y, area.width, 1);
        draw_row(app, t, row, line, buf);
        // The rows of a change follow its label.
        let next = rows.get(at + 1).and_then(|r| r.place).filter(|p| app.is_fresh(*p));
        if matches!(row.body, Body::Label(_)) && next.is_some() {
            put_right(buf, area.right().saturating_sub(1), y, &[(" new".into(), t.ink())]);
        }
        if row.starts {
            start = at as i32 - top as i32;
        }
        if let Some(place) = row.place {
            hits.push((line, Hit::Line(place, start)));
        }
        if let Body::Note(_, Tone::Box(at)) = row.body {
            let x = area.x + GUTTER as u16 + 2;
            hits.push((Rect::new(x, y, crate::doc::note_width(page.width) as u16, 1), Hit::Box(at)));
        }
        if let Some(other) = row.other {
            hits.push((Rect::new(area.x, y, area.width / 2, 1), Hit::Line(other, start)));
        }
    }
    let below = rows.len().saturating_sub(top + area.height as usize);
    if below > 0 {
        put_right(buf, area.right(), area.bottom(), &[(format!("{below} more lines ↓"), t.quiet())]);
    }
    let Some(margin) = g.margin else { return };
    let mut free = margin.y;
    for (at, row) in seen().filter(|(_, r)| r.starts) {
        for place in row.other.into_iter().chain(row.place) {
            let notes = page.note(place, margin.width as usize - 2);
            if notes.is_empty() {
                continue;
            }
            let line = area.y + (at - top) as u16;
            put(buf, area.right(), line, margin.x + 1, &[("──".into(), t.note())]);
            let mut y = line.max(free);
            for (text, tone) in notes.into_iter().take_while(|_| y < margin.bottom()).collect::<Vec<_>>() {
                if y < margin.bottom() {
                    if let Tone::Box(at) = tone {
                        hits.push((Rect::new(margin.x + 1, y, margin.width - 2, 1), Hit::Box(at)));
                    }
                    put(buf, margin.x + 1, y, margin.right(), &[(text, tone_style(t, tone))]);
                }
                y += 1;
            }
            free = y + 1;
        }
    }
}

fn tone_style(t: &Theme, tone: Tone) -> Style {
    match tone {
        Tone::Title => t.bold(),
        Tone::Text | Tone::Box(_) => t.text(),
        Tone::Quiet | Tone::Facts => t.quiet(),
        Tone::Note => t.note().bold(),
    }
}

fn draw_row(app: &App, t: &Theme, row: &Row, area: Rect, buf: &mut Buffer) {
    let (x, y, end) = (area.x, area.y, area.right());
    let code = x + GUTTER as u16;
    let step = &app.session.steps[app.cursor.step];
    let on_line = row.holds(&app.cursor);
    let active = matches!(app.focus, Focus::Reader | Focus::Writing);
    match &row.body {
        Body::Blank => {}
        Body::Say(text, tone) => {
            if on_line {
                put(buf, x, y, end, &[("▌".into(), t.ink())]);
            }
            if *tone == Tone::Facts {
                put(buf, x + 2, y, end, &sizes(t, t.quiet(), text));
            } else {
                put(buf, x + 2, y, end, &[(text.clone(), tone_style(t, *tone))]);
            }
        }
        Body::Label(text) => {
            let next = put(
                buf,
                code,
                y,
                end,
                &[(fit(text, end.saturating_sub(code), false), t.quiet().bold()), (" ".into(), t.quiet())],
            );
            if t.look == Look::Timetable && next < end {
                put(buf, next, y, end, &[("─".repeat((end - next) as usize), t.rule())]);
            }
        }
        Body::FileHead(file) => {
            let f = &step.files[*file];
            if !t.bare() {
                buf.set_style(Rect::new(x, y, area.width, 1), Style::new().bg(t.p.panel));
            }
            let size = put_right(buf, end.saturating_sub(1), y, &sizes(t, t.quiet(), &f.size_words()));
            let about = f.author.words().map(|w| format!("   {w}")).unwrap_or_default();
            let done = if app.session.is_reviewed(app.cursor.step, *file) { "✓ " } else { "" };
            let path = fit(&f.path, size.saturating_sub(x + 6), true);
            let room = size.saturating_sub(x + 6 + width(&path));
            let style = if t.look == Look::Edition { t.bold().underline() } else { t.bold() };
            put(
                buf,
                x + 2,
                y,
                size,
                &[(done.into(), Style::new().fg(t.p.plus)), (path, style), (fit(&about, room, false), t.quiet())],
            );
        }
        Body::Share(name, list, folder) => {
            let folder = *folder;
            let size = list.iter().map(|f| step.files[*f].size()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            let shares = |f: &usize| step.files[*f].size().0 + step.files[*f].size().1;
            let most = if step.by_folder() {
                step.folders().iter().map(|(_, l)| l.iter().map(shares).sum()).max()
            } else {
                (0..step.files.len()).map(|f| shares(&f)).max()
            };
            let cells = if area.width >= 90 {
                20
            } else if area.width >= 64 {
                10
            } else {
                0
            };
            let bar_x = end.min(x + 116).saturating_sub(cells as u16);
            put(buf, bar_x, y, end, &bar(t, size, most.unwrap_or(1), cells, false));
            let words = if folder { format!("+{} −{}", size.0, size.1) } else { step.files[list[0]].size_words() };
            let stop = put_right(buf, bar_x.saturating_sub(2), y, &sizes(t, t.quiet(), &words));
            let (glyph, more) = if folder {
                ("▸", format!("   {} left", left_words(app, app.cursor.step, list)))
            } else {
                (file_glyph(app, app.cursor.step, list[0]), String::new())
            };
            let who = if folder {
                String::new()
            } else {
                step.files[list[0]]
                    .author
                    .words()
                    .map(|_| format!("   {}", step.files[list[0]].author.short()))
                    .unwrap_or_default()
            };
            let room = stop.saturating_sub(x + 6 + width(&more) + width(&who));
            let (name, dir) = if folder { (fit(name, room, true), String::new()) } else { named(name, room) };
            put(
                buf,
                x + 2,
                y,
                stop,
                &[
                    (format!("{glyph} "), t.quiet()),
                    (name, t.text()),
                    (dir, t.quiet()),
                    (more, t.quiet()),
                    (who, t.quiet()),
                ],
            );
        }
        Body::Note(text, tone) => {
            if !t.bare() && code < end {
                buf.set_style(Rect::new(code, y, end - code, 1), Style::new().bg(t.p.panel));
            }
            put(
                buf,
                code,
                y,
                end,
                &[(if t.bare() { "│ " } else { "  " }.into(), t.note()), (text.clone(), tone_style(t, *tone))],
            );
        }
        Body::Code(line) => {
            draw_code(t, line, area, (on_line, active), buf);
            draw_found(app, t, row.place, line, area, buf);
            draw_selection(t, app.selected_cells(row.place, line, None), area, buf);
        }
        Body::Split(old, new) => {
            let half = area.width / 2;
            let left = Rect::new(x, y, half, 1);
            let right = Rect::new(x + half, y, area.width - half, 1);
            let old_side = row.other == Some(app.cursor) || new.is_none();
            let (before, after) = (row.other.or(row.place), row.place);
            let halves = [(old, left, on_line && old_side, before), (new, right, on_line && !old_side, after)];
            for (at, (line, area, here, place)) in halves.into_iter().enumerate() {
                if let Some(line) = line {
                    draw_code(t, line, area, (here, active), buf);
                    draw_found(app, t, place, line, area, buf);
                    draw_selection(t, app.selected_cells(place, line, Some(at == 1)), area, buf);
                }
            }
        }
    }
}

/// Marks the words of a search.
fn draw_found(app: &App, t: &Theme, place: Option<Place>, code: &Code, area: Rect, buf: &mut Buffer) {
    let Some(search) = &app.search else { return };
    let Some(line) = place.and_then(|p| app.session.line(p)) else { return };
    for (from, to) in crate::search::matches(&line.text, &search.words) {
        let Some((from, to)) = crate::selecting::cells(code, from, to) else { continue };
        let x = area.x + GUTTER as u16;
        let (from, to) = (x + from, (x + to).min(area.right()));
        buf.set_style(Rect::new(from, area.y, to.saturating_sub(from), 1), t.found());
    }
}

fn draw_selection(t: &Theme, cells: Option<(u16, u16)>, area: Rect, buf: &mut Buffer) {
    let Some((from, to)) = cells else { return };
    let code = area.x + GUTTER as u16;
    let (from, to) = (code + from, (code + to).min(area.right()));
    buf.set_style(Rect::new(from, area.y, to.saturating_sub(from), 1), t.selected());
}

fn draw_code(t: &Theme, line: &Code, area: Rect, (on_line, active): (bool, bool), buf: &mut Buffer) {
    let (x, y, end) = (area.x, area.y, area.right());
    let rest = area.width.saturating_sub(6);
    if on_line && line.kind == LineKind::Context {
        buf.set_style(Rect::new(x + 6, y, rest, 1), t.here());
    }
    let fill = match line.kind {
        LineKind::Added => Some(t.p.added),
        LineKind::Removed => Some(t.p.removed),
        LineKind::Context => None,
    };
    if let Some(fill) = fill {
        buf.set_style(Rect::new(x + 6, y, rest, 1), Style::new().bg(fill));
    }
    // Only one place on screen wears the filled mark: where the keys go.
    let number_style = match (on_line, active) {
        (true, true) => t.mark(),
        (true, false) => t.bold().patch(t.here()),
        _ => match line.kind {
            LineKind::Added => Style::new().fg(t.p.plus),
            LineKind::Removed => Style::new().fg(t.p.minus),
            LineKind::Context => t.quiet(),
        },
    };
    let number = line.number.map(|n| format!("{n:>5} ")).unwrap_or_else(|| "      ".into());
    put(buf, x, y, end, &[(number, number_style)]);
    let sign = match line.kind {
        LineKind::Added => ("+", Style::new().fg(t.p.plus)),
        LineKind::Removed => ("−", Style::new().fg(t.p.minus)),
        LineKind::Context => (" ", t.quiet()),
    };
    put(buf, x + 7, y, end, &[(sign.0.into(), sign.1.bold())]);
    let spans: Vec<Span> = line.pieces.iter().map(|p| (p.text.clone(), piece_style(t, line.kind, p))).collect();
    put(buf, x + GUTTER as u16, y, end, &spans);
}

fn piece_style(t: &Theme, kind: LineKind, piece: &Piece) -> Style {
    let mut style = t.token(piece.token);
    if t.bare() && kind != LineKind::Context {
        style = Style::new().fg(if kind == LineKind::Added { t.p.plus } else { t.p.minus });
    }
    if !piece.changed {
        return style;
    }
    let word = if kind == LineKind::Added { t.p.added_word } else { t.p.removed_word };
    // Changed words drop their syntax colour: plain text stays readable on the stronger fill.
    let style = if t.bare() { style.underline() } else { t.text().bg(word) };
    style.bold()
}
