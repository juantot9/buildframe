//! The page of code, and comments beside or below it.

use crate::app::App;
use crate::doc::{Body, GUTTER, Piece, Row, Tone};
use crate::geometry::Geometry;
use crate::looks::{Look, Theme};
use crate::model::LineKind;
use crate::view::{Hit, Hits, Span, fit, put, put_right};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

pub fn draw(app: &App, t: &Theme, g: &Geometry, buf: &mut Buffer, hits: &mut Hits) {
    let page = app.page();
    let rows = page.rows();
    let top = app.top(&rows) as usize;
    let area = g.reader;
    for (at, row) in rows.iter().enumerate().skip(top).take(area.height as usize) {
        let y = area.y + (at - top) as u16;
        let line = Rect::new(area.x, y, area.width, 1);
        draw_row(app, t, row, line, buf);
        if let Some(place) = row.place {
            let start = App::row_of(&rows, place) as i32 - top as i32;
            hits.push((line, Hit::Line(place, start)));
        }
    }
    more_below(t, area, rows.len().saturating_sub(top + area.height as usize), buf);
    if let Some(margin) = g.margin {
        let mut free = margin.y;
        for (at, row) in rows.iter().enumerate().skip(top).take(area.height as usize) {
            let Some(place) = row.place.filter(|_| row.starts) else { continue };
            let notes = page.note(place, margin.width as usize - 2);
            if notes.is_empty() {
                continue;
            }
            let mut y = (area.y + (at - top) as u16).max(free);
            put(buf, area.right(), area.y + (at - top) as u16, margin.x + 1, &[("──".into(), t.note())]);
            for (text, tone) in notes {
                if y >= margin.bottom() {
                    break;
                }
                put(buf, margin.x + 1, y, margin.right(), &[(text, tone_style(t, tone))]);
                y += 1;
            }
            free = y + 1;
        }
    }
}

fn more_below(t: &Theme, area: Rect, hidden: usize, buf: &mut Buffer) {
    if hidden > 0 && area.bottom() < buf.area.height {
        put_right(buf, area.right(), area.bottom(), &[(format!("{hidden} more lines ↓"), t.quiet())]);
    }
}

fn tone_style(t: &Theme, tone: Tone) -> Style {
    match tone {
        Tone::Title => t.bold(),
        Tone::Text => t.text(),
        Tone::Quiet => t.quiet(),
        Tone::Note => t.note().add_modifier(Modifier::BOLD),
    }
}

fn draw_row(app: &App, t: &Theme, row: &Row, area: Rect, buf: &mut Buffer) {
    let (x, y, end) = (area.x, area.y, area.right());
    let code = x + GUTTER as u16;
    let step = &app.session.steps[app.cursor.step];
    let on_line = row.place == Some(app.cursor);
    match &row.body {
        Body::Blank => {}
        Body::Say(text, tone) => {
            if on_line {
                put(buf, x, y, end, &[("▌".into(), t.ink())]);
            }
            put(buf, x + 2, y, end, &[(text.clone(), tone_style(t, *tone))]);
        }
        Body::Label(text) => {
            let next = put(buf, code, y, end, &[(fit(text, end - code, false), t.quiet().add_modifier(Modifier::BOLD)), (" ".into(), t.quiet())]);
            if t.look == Look::Timetable && next < end {
                put(buf, next, y, end, &[("─".repeat((end - next) as usize), t.rule())]);
            }
        }
        Body::FileHead(file) => {
            let f = &step.files[*file];
            let size = put_right(buf, end, y, &[(f.size_words(), t.quiet())]);
            let about = f.author.words().map(|w| format!("   {w}")).unwrap_or_default();
            let path = fit(&f.path, size.saturating_sub(x + 4), true);
            let room = size.saturating_sub(x + 4 + crate::view::width(&path));
            let style = if t.look == Look::Edition { t.bold().add_modifier(Modifier::UNDERLINED) } else { t.bold() };
            put(buf, x + 2, y, size, &[(path, style), (fit(&about, room, false), t.quiet())]);
        }
        Body::Contents(file) | Body::Folded(file) => {
            let f = &step.files[*file];
            let size = put_right(buf, end, y, &[(f.size_words(), t.quiet())]);
            let mark = format!("{} ", crate::view_lists::file_glyph(app, app.cursor.step, *file));
            put(buf, x + 2, y, size, &[(mark, t.quiet()), (fit(&f.path, size.saturating_sub(x + 6), true), t.quiet())]);
        }
        Body::Note(text, tone) => {
            if !t.bare() {
                buf.set_style(Rect::new(code, y, end - code, 1), Style::new().bg(t.p.panel));
            }
            put(buf, code, y, end, &[(if t.bare() { "│ " } else { "  " }.into(), t.note()), (text.clone(), tone_style(t, *tone))]);
        }
        Body::Code { kind, number, pieces, alone } => {
            let fill = match kind {
                LineKind::Added => Style::new().bg(t.p.added),
                LineKind::Removed => Style::new().bg(t.p.removed),
                LineKind::Context if on_line => t.here(),
                LineKind::Context => Style::new(),
            };
            let filled = if *alone { 3 } else { end - x - 6 };
            if *alone && on_line {
                buf.set_style(Rect::new(x + 6, y, end - x - 6, 1), t.here());
            }
            buf.set_style(Rect::new(x + 6, y, filled, 1), fill);
            let number = number.map(|n| format!("{n:>5} ")).unwrap_or_else(|| "      ".into());
            put(buf, x, y, end, &[(number, if on_line { t.mark() } else { t.quiet() })]);
            let sign = match kind {
                LineKind::Added => ("+", Style::new().fg(t.p.plus).add_modifier(Modifier::BOLD)),
                LineKind::Removed => ("−", Style::new().fg(t.p.minus).add_modifier(Modifier::BOLD)),
                LineKind::Context => (" ", t.quiet()),
            };
            put(buf, x + 7, y, end, &[(sign.0.into(), sign.1)]);
            let spans: Vec<Span> = pieces.iter().map(|p| (p.text.clone(), piece_style(t, *kind, p))).collect();
            put(buf, code, y, end, &spans);
        }
    }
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
    let style = if t.bare() { style.add_modifier(Modifier::UNDERLINED) } else { t.text().bg(word) };
    style.add_modifier(Modifier::BOLD)
}
