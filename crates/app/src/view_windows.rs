//! Windows over the page: the menu and the settings.

use crate::app::{App, Picking};
use crate::config::{SETTINGS, Setting};
use crate::looks::Theme;
use crate::menu;
use crate::text::{day, fit, wrap};
use crate::view::{Hit, Hits, put, put_right};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Widget};

/// `fade` quiets the page, so cut-off code does not compete. Settings leave it, to show their effect.
pub fn window(app: &App, t: &Theme, title: &str, size: (u16, u16), fade: bool, buf: &mut Buffer) -> Rect {
    let (w, h) = app.size;
    let bottom = h.saturating_sub(1);
    let width = size.0.min(w.saturating_sub(4));
    let height = size.1.max(6).min(bottom.saturating_sub(1));
    let area = if fade {
        Rect::new((w - width) / 2, (bottom - height) / 3, width, height)
    } else {
        Rect::new(w - width - 2, bottom - height, width, height)
    };
    let style = if t.bare() { t.base() } else { t.text().bg(t.p.panel) };
    if fade {
        let faded = if t.bare() { Style::reset().patch(t.quiet()) } else { Style::reset().fg(t.p.rule).bg(t.p.ground) };
        for y in 0..bottom {
            for x in 0..w {
                buf[(x, y)].set_style(faded);
            }
        }
    }
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            buf[(x, y)].reset();
            buf[(x, y)].set_style(style);
        }
    }
    Block::bordered().border_style(if t.bare() { t.text() } else { t.rule().bg(t.p.panel) }).render(area, buf);
    if !title.is_empty() {
        put(buf, area.x + 2, area.y, area.right() - 2, &[(format!(" {title} "), t.bold())]);
    }
    Rect::new(area.x + 2, area.y + 2, width.saturating_sub(4), height.saturating_sub(3))
}

pub fn menu(app: &App, t: &Theme, buf: &mut Buffer, hits: &mut Hits) {
    let (title, prompt, wide) = match app.picking {
        Picking::Everything => ("Everything", "Type to find a command or a file", 68),
        Picking::Commits(..) => ("Review commits", "Type to find by words, author or number", 100),
        Picking::Target => ("Send to which session?", "Type to find a session", 68),
    };
    let (list, range) = match &app.picking {
        Picking::Commits(list, range) => (list.as_slice(), *range),
        _ => (&[][..], None),
    };
    let commit = |at: usize| list.get(at);
    let area = window(app, t, title, (wide, menu::COMMANDS.len() as u16 + 6), true, buf);
    let typed = if app.query.is_empty() {
        vec![("▏".into(), t.bold()), (prompt.into(), t.quiet())]
    } else {
        vec![(format!("{}▏", app.query), t.bold())]
    };
    put(buf, area.x, area.y, area.right(), &typed);
    let entries = menu::entries(app);
    let rows = area.height.saturating_sub(2) as usize;
    let from = (app.menu_at + 1).saturating_sub(rows);
    if entries.is_empty() {
        put(buf, area.x, area.y + 2, area.right(), &[("Nothing matches.".into(), t.quiet())]);
    }
    for (row, (at, entry)) in entries.iter().enumerate().skip(from).take(rows).enumerate() {
        let y = area.y + 2 + row as u16;
        let chosen = at == app.menu_at;
        let line = Rect::new(area.x, y, area.width, 1);
        let (style, soft) = if chosen { (t.mark(), t.mark()) } else { (t.text(), t.quiet()) };
        if chosen {
            buf.set_style(line, style);
        }
        let (right, room) = match entry {
            menu::Entry::Command(_, _, key) => (key.to_string(), 0),
            menu::Entry::File(place, _) => (format!("Step {}", place.step + 1), area.width.saturating_sub(12)),
            menu::Entry::Show(_, _, state) => (state.to_string(), 0),
            menu::Entry::Send(..) => (String::new(), 0),
            menu::Entry::Commit(at) => {
                (commit(*at).map(|c| format!("{}  {}", fit(&c.author, 18, false), day(c.at))).unwrap_or_default(), 0)
            }
        };
        let (left, folder) = match entry {
            menu::Entry::Command(_, label, _) => (label.to_string(), String::new()),
            menu::Entry::File(_, path) => crate::panel::named(path, room),
            menu::Entry::Show(_, label, _) | menu::Entry::Send(_, label) => (label.clone(), String::new()),
            menu::Entry::Commit(at) => {
                let mark = if range.is_some() { if range == Some(*at) { "● " } else { "  " } } else { "" };
                (commit(*at).map(|c| format!("{mark}{}  {}", c.short(), c.title)).unwrap_or_default(), String::new())
            }
        };
        let stop = put_right(buf, area.right().saturating_sub(1), y, &[(right, soft)]);
        put(buf, area.x + 1, y, stop, &[(fit(&left, stop.saturating_sub(area.x + 2), false), style), (folder, soft)]);
        hits.push((line, Hit::Entry(at)));
    }
}

pub fn settings(app: &App, t: &Theme, buf: &mut Buffer, hits: &mut Hits) {
    let area = window(app, t, "Settings", (62, SETTINGS.len() as u16 + 6), false, buf);
    let rows = area.height.saturating_sub(2).max(1) as usize;
    let from = (app.settings_at + 1).saturating_sub(rows);
    for (at, row) in SETTINGS.iter().enumerate().skip(from).take(rows) {
        let y = area.y + (at - from) as u16;
        let chosen = at == app.settings_at;
        let line = Rect::new(area.x, y, area.width, 1);
        let (style, soft) = if chosen { (t.mark(), t.mark()) } else { (t.text(), t.quiet()) };
        if chosen {
            buf.set_style(line, style);
        }
        put(buf, area.x + 1, y, area.right(), &[(row.label.into(), style)]);
        let value = row.options[app.config.get(row.setting)];
        // A dot marks what differs from the default, so it is easy to see what was changed.
        let dot = if app.config.changed(row.setting) { "• " } else { "  " };
        let own = app.theme_fixes_ground() && row.setting == Setting::Ground;
        let value = if own { "set by the theme" } else { value };
        put(
            buf,
            area.x + 20,
            y,
            area.right(),
            &[
                (dot.into(), soft),
                (if chosen { "‹ " } else { "  " }.into(), soft),
                (value.into(), style),
                (if chosen { " ›" } else { "" }.into(), soft),
            ],
        );
        hits.push((line, Hit::Setting(at)));
    }
    let help = wrap(SETTINGS[app.settings_at].help, area.width as usize);
    if let Some(text) = help.first() {
        put(buf, area.x + 1, area.bottom(), area.right(), &[]);
        put(buf, area.x + 1, area.bottom() - 1, area.right(), &[(text.clone(), t.quiet())]);
    }
}
