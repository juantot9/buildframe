//! Where things go at each width. It depends on size and settings only, never on focus or content.

use crate::config::{Config, Setting};
use ratatui::layout::Rect;

pub struct Geometry {
    pub header: Rect,
    /// A short line of Steps, when the panel does not fit.
    pub stops: Option<Rect>,
    pub panel: Option<Rect>,
    pub reader: Rect,
    pub margin: Option<Rect>,
    pub split: bool,
    pub footer: Rect,
    pub strip: Option<Rect>,
}

/// Narrower than this on each side, side by side is worse than inline.
const HALF: u16 = 62;

pub fn geometry(config: &Config, size: (u16, u16), strip: bool) -> Geometry {
    let (w, h) = (size.0.max(20), size.1.max(8));
    let footer = Rect::new(0, h - 1 - strip as u16, w, 1);
    let strip = strip.then(|| Rect::new(0, h - 1, w, 1));
    let header = Rect::new(0, 0, w, 2);
    let hidden = config.is(Setting::Panel, "hidden");
    let panel_width = match w {
        _ if hidden => 0,
        170.. => 46,
        120.. => 38,
        96.. => 32,
        _ => 0,
    };
    let mut y = 3;
    let stops = (panel_width == 0 && !hidden).then(|| Rect::new(0, y, w, 1));
    if stops.is_some() {
        y += 2;
    }
    let body = (footer.y - 1).saturating_sub(y).max(1);
    let right = config.is(Setting::Panel, "right");
    let panel = (panel_width > 0).then(|| Rect::new(if right { w - panel_width } else { 0 }, y, panel_width, body));

    let gap = if w >= 96 { 2 } else { 0 };
    let room = w - panel_width - gap - 1;
    let start = if right { gap } else { panel_width + gap };
    let side = config.is(Setting::Diff, "side by side");
    let split = side && room >= 60 || config.is(Setting::Diff, "automatic") && room >= HALF * 2;
    // Side by side needs the width for code, so comments go below unless there is plenty.
    let needed = if split { HALF * 2 + 36 } else { 104 };
    let margin_width = if config.is(Setting::Comments, "beside when they fit") && room >= needed { 36 } else { 0 };
    let code = (room - margin_width).min(if split { 200 } else { 116 });
    let spare = if panel_width == 0 { (room - margin_width - code) / 2 } else { 0 };
    let reader = Rect::new(start + spare, y, code, body);
    let margin = (margin_width > 0).then(|| Rect::new(reader.right() + 2, y, margin_width - 3, body));
    Geometry { header, stops, panel, reader, margin, split, footer, strip }
}
