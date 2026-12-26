//! The list of recorded sessions: switch to one, pin it, or delete it.

use crate::app::App;
use crate::canvas::{Buffer, Rect};
use crate::looks::Theme;
use crate::menu::{self, Entry};
use crate::text::{fit, when};
use crate::view::{Hit, Hits, put, put_right};
use crate::view_windows::window;

/// The line under the search: how long sessions are kept, or what deleting one means.
fn summary(app: &App, room: u16) -> (String, bool) {
    let deleting = app.deleting.as_ref().and_then(|(id, _)| app.sessions.iter().find(|s| &s.id == id));
    if let Some(info) = deleting {
        // The key comes first, and the title is what gives way: the rest must be read before pressing it.
        let title = if info.title.is_empty() { "no message yet" } else { &info.title };
        let title = fit(title, room.saturating_sub(46).clamp(8, 40), false);
        return (format!("Ctrl+D again deletes \"{title}\" for good, comments included."), true);
    }
    let rule = match app.config.keep_days() {
        Some(days) => {
            format!("Sessions are deleted {days} days after their last change, unless pinned. Settings change that.")
        }
        None => "Sessions are kept until you delete them. Settings change that.".into(),
    };
    (rule, false)
}

pub fn draw(app: &App, t: &Theme, buf: &mut Buffer, hits: &mut Hits) {
    let height = app.size.1.saturating_sub(4).min(app.sessions.len() as u16 + 9).max(12);
    let area = window(app, t, "Sessions", (96, height), true, buf);
    let end = area.right();
    put(buf, area.x, area.y, end, &[("Find  ".into(), t.quiet()), (format!("{}▏", app.query), t.bold())]);
    let (text, warning) = summary(app, area.width);
    put(buf, area.x, area.y + 1, end, &[(fit(&text, area.width, false), if warning { t.note() } else { t.quiet() })]);
    let room = area.width.saturating_sub(31) as usize;
    let head = format!("  {:<8}{:<room$}{:>7}  {:<11}", "Last", "First message", "Steps", "State");
    put(buf, area.x, area.y + 3, end, &[(head, t.quiet())]);
    let entries = menu::entries(app);
    if entries.is_empty() {
        let text = if app.sessions.is_empty() {
            "No session has been recorded in this repository yet. Run /buildframe in your agent."
        } else {
            "No session matches."
        };
        put(buf, area.x, area.y + 5, end, &[(text.into(), t.quiet())]);
    }
    let rows = area.height.saturating_sub(5) as usize;
    let first = (app.menu_at + 1).saturating_sub(rows);
    for (row, (at, entry)) in entries.iter().enumerate().skip(first).take(rows).enumerate() {
        let Entry::Session(index) = entry else { continue };
        let info = &app.sessions[*index];
        let y = area.y + 4 + row as u16;
        let line = Rect::new(area.x, y, area.width, 1);
        let chosen = at == app.menu_at;
        let (plain, soft) = if chosen { (t.mark(), t.mark()) } else { (t.text(), t.quiet()) };
        if chosen {
            buf.set_style(line, plain);
        }
        // The one on screen behind this window.
        let here = if info.id == app.session.id { "▸ " } else { "  " };
        let state = match (info.open, info.pinned) {
            (true, true) => "recording, pinned",
            (true, false) => "recording",
            (false, true) => "pinned",
            (false, false) => "",
        };
        let title = if info.title.is_empty() { "no message yet" } else { &info.title };
        let stop = put_right(buf, end, y, &[(format!("{:>7}  {:<11}", info.steps, state), soft)]);
        let spans = [
            (here.into(), soft),
            (format!("{:<8}", when(info.last)), soft),
            (fit(title, stop.saturating_sub(area.x + 11), false), plain),
        ];
        put(buf, area.x, y, stop, &spans);
        hits.push((line, Hit::Entry(at)));
    }
}
