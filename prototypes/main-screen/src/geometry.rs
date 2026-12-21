//! Where things go at each width. Nothing here depends on focus or content, so nothing jumps.

use crate::app::{App, Layout};
use crate::looks::Look;
use ratatui::layout::Rect;

pub struct Geometry {
    pub header: Rect,
    /// A short line of Steps, when a side list does not fit.
    pub stops: Option<Rect>,
    pub side: Option<Rect>,
    pub reader: Rect,
    pub margin: Option<Rect>,
    pub footer: Rect,
    pub strip: Option<Rect>,
}

pub fn geometry(app: &App) -> Geometry {
    let (w, h) = (app.size.0.max(20), app.size.1.max(8));
    let strip_rows = app.strip as u16;
    let footer = Rect::new(0, h - 1 - strip_rows, w, 1);
    let strip = app.strip.then(|| Rect::new(0, h - 1, w, 1));
    let header_rows = if app.layout == Layout::Code { 1 } else { 2 };
    let header = Rect::new(0, 0, w, header_rows);

    let side_width = match (app.layout, w) {
        (Layout::Steps, 150..) => 44,
        (Layout::Steps, 110..) => 36,
        (Layout::Steps, 92..) => 30,
        (Layout::Overview, 150..) => 66,
        _ => 0,
    };
    let mut y = header_rows + 1;
    let stops = (app.layout == Layout::Steps && side_width == 0).then(|| {
        y += 2;
        Rect::new(0, header_rows + 1, w, 1)
    });
    let body = (footer.y - 1).saturating_sub(y).max(1);
    let side = (side_width > 0).then(|| Rect::new(0, y, side_width, body));

    let gap = if w >= 92 { 2 } else { 0 };
    let x = side_width + gap;
    let room = w - x - gap.max(1);
    let margin_width = if app.look == Look::Edition && room >= 104 { 36 } else { 0 };
    let code = (room - margin_width).min(116);
    // Extra width becomes even space on both sides, never longer lines.
    let start = x + if side_width == 0 { (room - margin_width - code) / 2 } else { 0 };
    let reader = Rect::new(start, y, code, body);
    let margin = (margin_width > 0).then(|| Rect::new(start + code + 2, y, margin_width - 3, body));
    Geometry { header, stops, side, reader, margin, footer, strip }
}
