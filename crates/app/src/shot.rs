//! For tests: frames without a terminal. `SHOT='out.html 130x40 ]c' cargo test shot -- --ignored` writes one as a page.

use crate::app::App;
use crate::{colours, input, view};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use std::fmt::Write;

/// Single characters, or names in angle brackets: `<tab>`, `<right>`, `<arrive>`.
pub fn press(app: &mut App, keys: &str) {
    press_with(app, keys, input::key);
}

/// The same keys, each handed to `send`: the event loop's `on_key`, say.
pub fn press_with(app: &mut App, keys: &str, mut send: impl FnMut(&mut App, KeyEvent)) {
    let mut rest = keys;
    while let Some(c) = rest.chars().next() {
        let named = rest.strip_prefix('<').and_then(|r| r.split_once('>'));
        let code = if let Some((name, after)) = named {
            rest = after;
            match name {
                "tab" => KeyCode::Tab,
                "esc" => KeyCode::Esc,
                "enter" => KeyCode::Enter,
                "up" => KeyCode::Up,
                "down" => KeyCode::Down,
                "left" => KeyCode::Left,
                "right" => KeyCode::Right,
                "pgdn" => KeyCode::PageDown,
                "end" => KeyCode::End,
                "light" => continue,
                "back" => {
                    send(app, KeyEvent::new(KeyCode::Char(' '), KeyModifiers::SHIFT));
                    continue;
                }
                "pgup" => KeyCode::PageUp,
                other => panic!("unknown key {other}"),
            }
        } else {
            rest = &rest[c.len_utf8()..];
            KeyCode::Char(c)
        };
        send(app, KeyEvent::new(code, KeyModifiers::NONE));
    }
}

pub fn frame(app: &App) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, app.size.0, app.size.1));
    view::draw(app, &mut buffer);
    buffer
}

fn css(color: Color, reset: &str) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        Color::Green => "#3fa65a".into(),
        Color::Red => "#d2544c".into(),
        Color::Yellow => "#b58a1a".into(),
        Color::DarkGray => "#7a7a7a".into(),
        _ => reset.into(),
    }
}

#[test]
#[ignore = "writes a page to look at"]
fn shot() {
    let wanted = std::env::var("SHOT").unwrap();
    let args: Vec<&str> = wanted.splitn(3, ' ').collect();
    let (w, h) = args[1].split_once('x').expect("size like 100x40");
    let mut app = sample((w.parse().unwrap(), h.parse().unwrap()));
    let keys = args.get(2).copied().unwrap_or_default();
    app.terminal = Some(if keys.starts_with("<light>") { colours::SAMPLE_LIGHT } else { colours::SAMPLE_DARK });
    press(&mut app, keys);
    let buffer = frame(&app);
    let own = app.terminal.unwrap();
    let web = |c: colours::Rgb| format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2);
    let (ground, text) = (web(own.ground), web(own.text));
    let mut html = format!(
        "<meta charset=utf-8><style>body{{margin:0;background:{ground}}}pre{{margin:0;font:14px/20px Menlo,monospace}}i{{font-style:normal;display:inline-block;height:20px;vertical-align:top;white-space:pre;overflow:hidden}}</style><pre>"
    );
    for y in 0..buffer.area.height {
        let mut x = 0;
        while x < buffer.area.width {
            let cell = &buffer[(x, y)];
            let wide = crate::text::width(cell.symbol()).max(1);
            let (mut fg, mut bg) = (css(cell.fg, &text), css(cell.bg, &ground));
            if cell.modifier.contains(Modifier::REVERSED) {
                std::mem::swap(&mut fg, &mut bg);
            }
            let has = |m| cell.modifier.contains(m);
            let extra = format!(
                "{}{}{}",
                if has(Modifier::BOLD) { "font-weight:700;" } else { "" },
                if has(Modifier::UNDERLINED) { "text-decoration:underline;" } else { "" },
                if has(Modifier::DIM) { "opacity:.65;" } else { "" }
            );
            let symbol = cell.symbol().replace('&', "&amp;").replace('<', "&lt;");
            write!(html, "<i style='width:{}px;color:{fg};background:{bg};{extra}'>{symbol}</i>", wide as f32 * 8.43)
                .unwrap();
            x += wide;
        }
        html.push('\n');
    }
    std::fs::write(args[0], html).unwrap();
}

/// The screen on the made-up session.
pub fn sample(size: (u16, u16)) -> App {
    let mut app = App::new(size);
    app.open(crate::samples::session());
    app
}
