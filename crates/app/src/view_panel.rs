//! Draws the panel, and its one-line version for narrow panes.

use crate::app::{App, Focus, Tab};
use crate::looks::{Look, Theme};
use crate::panel::{self, stop_glyph};
use crate::panel_lines::{self, Role};
use crate::text::{fit, when, width};
use crate::tint::sizes;
use crate::view::{Hit, Hits, Span, put, put_right, roomy};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

pub fn draw(app: &App, t: &Theme, area: Rect, buf: &mut Buffer, hits: &mut Hits) {
    let end = area.right();
    let focused = app.focus == Focus::Panel;
    let count = app.session.comments.len();
    // The open list is a filled label: strong while the keys go to it, soft while they go to the code.
    let tab = |tab: Tab| match (app.tab == tab, focused) {
        (true, true) => t.mark(),
        (true, false) if t.bare() => t.bold().add_modifier(Modifier::UNDERLINED),
        (true, false) => t.bold().patch(t.here()),
        _ => t.quiet(),
    };
    if !app.filtering {
        let x = put(buf, area.x, area.y, end, &[(" Steps ".into(), tab(Tab::Files))]);
        hits.push((Rect::new(area.x, area.y, x - area.x, 1), Hit::Tab(Tab::Files)));
        let words = if count == 0 { " Comments ".into() } else { format!(" Comments {count} ") };
        put(buf, x + 1, area.y, end, &[(words, tab(Tab::Comments))]);
        hits.push((Rect::new(x + 1, area.y, end.saturating_sub(x + 1), 1), Hit::Tab(Tab::Comments)));
    } else {
        put(
            buf,
            area.x,
            area.y,
            end,
            &[(" Find ".into(), t.mark()), (" ".into(), t.quiet()), (format!("{}▏", app.filter), t.bold())],
        );
    }
    let area = Rect::new(area.x, area.y + 2, area.width, area.height.saturating_sub(2));
    let items = panel::items(app);
    if items.is_empty() {
        let text = if app.tab == Tab::Comments {
            "No comments yet.\n\nYour comments, and the agent's answers to them, are listed here. To write one, go to a line of code and press c."
        } else {
            "No file matches. Backspace widens the search."
        };
        let lines = text.split('\n').flat_map(|line| crate::text::wrap(line, area.width as usize - 2));
        for (at, part) in lines.enumerate() {
            let style = if at == 0 { t.text() } else { t.quiet() };
            put(buf, area.x + 1, area.y + at as u16, end, &[(part, style)]);
        }
        return;
    }
    let timetable = t.look == Look::Timetable && app.tab == Tab::Files;
    let lines = panel_lines::lines(app, &items, area.width, timetable, roomy(app));
    let current = panel::current(app, &items);
    let shown = if focused { app.panel_at } else { current };
    let at = lines.iter().position(|l| l.item == Some(shown)).unwrap_or(0) as i32;
    let height = area.height as i32;
    let from = (at - height / 2).clamp(0, (lines.len() as i32 - height).max(0)) as usize;
    let (above, below) = (from, lines.len().saturating_sub(from + height as usize));
    for (row, line) in lines.iter().skip(from).take(height as usize).enumerate() {
        let y = area.y + row as u16;
        let chosen = focused && line.item == Some(app.panel_at);
        let is_step = |i: usize| matches!(items[i], panel::Item::Step(_));
        let here =
            line.item == Some(current) && (app.tab == Tab::Files || app.session.comments.contains_key(&app.cursor));
        let strong = here || line.item.is_some_and(|i| items[i] == panel::Item::Step(app.cursor.step));
        let whole = Rect::new(area.x, y, area.width, 1);
        if chosen {
            buf.set_style(whole, t.mark());
        } else if here && !t.bare() && !line.item.is_some_and(is_step) {
            buf.set_style(whole, t.here());
        }
        let style = |role| match role {
            _ if chosen => t.mark(),
            Role::Plain if strong => t.bold(),
            Role::Plain => t.text(),
            Role::Soft | Role::Facts => t.quiet(),
            Role::Done => t.text().fg(t.p.plus),
            Role::Ink => t.ink(),
            Role::Note => t.note().add_modifier(Modifier::BOLD),
        };
        let tinted = |text: &str| if chosen { vec![(text.into(), t.mark())] } else { sizes(t, t.quiet(), text) };
        if timetable {
            put(buf, area.x + 7, y, end, &[("│".into(), if chosen { t.mark() } else { t.rule() })]);
        }
        let stop = put_right(buf, end - 1, y, &tinted(&line.right));
        let mut x = area.x;
        for (text, role) in &line.left {
            // Leading spaces are skipped, so the timetable's line shows through.
            let body = text.trim_start_matches(' ');
            x += (text.len() - body.len()) as u16;
            let room = stop.saturating_sub(x + (!line.right.is_empty()) as u16);
            let body = fit(body, room, false);
            let spans = if *role == Role::Facts { tinted(&body) } else { vec![(body, style(*role))] };
            x = put(buf, x, y, stop, &spans);
        }
        if let Some(item) = line.item {
            hits.push((whole, Hit::Panel(items[item].clone())));
        }
    }
    if above > 0 {
        put_right(buf, end - 1, area.y - 1, &[(format!("↑ {above}"), t.quiet())]);
    }
    if below > 0 && area.bottom() < buf.area.height {
        put_right(buf, end - 1, area.bottom(), &[(format!("↓ {below}"), t.quiet())]);
    }
}

pub fn stops(app: &App, t: &Theme, area: Rect, buf: &mut Buffer) {
    let joint = if t.look == Look::Timetable { "──" } else { "  " };
    let mut spans: Vec<Span> = Vec::new();
    for step in 0..app.session.steps.len() {
        if step > 0 {
            spans.push((joint.into(), t.rule()));
        }
        let glyph = stop_glyph(app, step);
        if step == app.cursor.step {
            spans.push((format!(" {glyph} {} ", when(app.session.steps[step].started)), t.mark()));
        } else {
            spans.push((glyph.into(), t.text()));
        }
    }
    let end = area.right() - 1;
    while spans.iter().map(|s| width(&s.0)).sum::<u16>() > end.saturating_sub(2) && spans.len() > 1 {
        spans.remove(0);
    }
    put(buf, area.x + 2, area.y, end, &spans);
}
