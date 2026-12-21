//! One frame: header, optional side, reader, footer, and whatever floats on top.

use crate::app::{App, Focus, Layout, Sample};
use crate::looks::{Look, Theme};
use crate::menu;
use crate::model::Place;
use crate::{view_lists, view_reader};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy)]
pub enum Hit {
    Line(Place, i32),
    Item(crate::app::Item),
    MapFile(usize),
    Entry(usize),
}
pub type Hits = Vec<(Rect, Hit)>;
pub type Span = (String, Style);

pub fn width(text: &str) -> u16 {
    text.width() as u16
}

/// Cuts from the end, or from the start for paths, so the useful part stays.
pub fn fit(text: &str, room: u16, keep_end: bool) -> String {
    if width(text) <= room {
        return text.into();
    }
    if room == 0 {
        return String::new();
    }
    let mut out: Vec<char> = Vec::new();
    let mut used = 1;
    let chars: Vec<char> = if keep_end { text.chars().rev().collect() } else { text.chars().collect() };
    for c in chars {
        let wide = width(c.encode_utf8(&mut [0; 4]));
        if used + wide > room {
            break;
        }
        used += wide;
        out.push(c);
    }
    if keep_end {
        out.push('…');
        out.iter().rev().collect()
    } else {
        out.push('…');
        out.iter().collect()
    }
}

/// Writes spans from the left and returns the next free column.
pub fn put(buf: &mut Buffer, x: u16, y: u16, end: u16, spans: &[Span]) -> u16 {
    let mut x = x;
    for (text, style) in spans {
        if x >= end || y >= buf.area.height {
            break;
        }
        x = buf.set_stringn(x, y, text, (end - x) as usize, *style).0;
    }
    x
}

pub fn put_right(buf: &mut Buffer, end: u16, y: u16, spans: &[Span]) -> u16 {
    let total: u16 = spans.iter().map(|s| width(&s.0)).sum();
    let x = end.saturating_sub(total);
    put(buf, x, y, end, spans);
    x
}

pub fn draw(app: &App, buf: &mut Buffer) -> Hits {
    let t = app.theme();
    let g = app.geometry();
    let mut hits = Hits::new();
    buf.set_style(buf.area, t.base());
    header(app, &t, g.header, buf);
    if app.session.steps.is_empty() {
        empty(&t, g.reader, buf);
    } else {
        if let Some(stops) = g.stops {
            view_lists::stops(app, &t, stops, buf);
        }
        let map_fills = app.layout == Layout::Overview && app.map && g.side.is_none();
        if map_fills {
            let area = Rect::new(2, g.reader.y, app.size.0.min(120).saturating_sub(4), g.reader.height);
            view_lists::map(app, &t, area, buf, &mut hits);
        } else {
            view_reader::draw(app, &t, &g, buf, &mut hits);
        }
        if let Some(side) = g.side {
            if app.layout == Layout::Overview {
                let area = Rect::new(2, side.y, side.width - 4, side.height);
                view_lists::map(app, &t, area, buf, &mut hits);
            } else {
                view_lists::items(app, &t, Rect::new(1, side.y, side.width - 2, side.height), buf, &mut hits);
            }
        }
    }
    footer(app, &t, g.footer, buf);
    if let Some(strip) = g.strip {
        prototype_strip(app, &t, strip, buf);
    }
    if app.list_open {
        let area = floating(app, &t, "Steps and files", 72, buf);
        view_lists::items(app, &t, area, buf, &mut hits);
    }
    if app.focus == Focus::Menu {
        menu_view(app, &t, buf, &mut hits);
    }
    hits
}

fn header(app: &App, t: &Theme, area: Rect, buf: &mut Buffer) {
    let end = area.right() - 1;
    let Some(step) = app.session.steps.get(app.cursor.step) else {
        let style = if t.look == Look::Timetable { t.mark() } else { t.bold() };
        buf.set_style(Rect::new(0, 0, area.width, 1), style);
        put(buf, 2, 0, end, &[("BuildFrame".into(), style)]);
        return;
    };
    let steps = app.session.steps.len();
    let mut right: Vec<Span> = Vec::new();
    let filled = t.look == Look::Timetable;
    let (strong, soft) = if filled { (t.mark(), t.mark()) } else { (t.bold(), t.quiet()) };
    if app.unseen > 0 {
        let word = if app.unseen == 1 { "change" } else { "changes" };
        right.push((format!("{} new {word}", app.unseen), if filled { strong } else { t.ink() }));
        right.push(("   ".into(), soft));
    }
    if app.follow {
        right.push(("Following   ".into(), if filled { strong } else { t.ink() }));
    } else if app.sample == Sample::Working && app.session.steps.last().is_some_and(|s| s.working) {
        right.push(("Agent working   ".into(), soft));
    }
    if app.session.closed {
        right.push(("Session closed   ".into(), soft));
    }
    right.push((format!("Step {} of {steps}", app.cursor.step + 1), soft));

    if app.layout != Layout::Code {
        if filled {
            buf.set_style(Rect::new(0, 0, area.width, 1), t.mark());
        }
        let stop = put_right(buf, end, 0, &right);
        let left = if app.layout == Layout::Left { progress(app, t, filled) } else { vec![(step.title.clone(), strong)] };
        let room = stop.saturating_sub(4);
        if let [(title, style)] = &left[..] {
            put(buf, 2, 0, stop, &[(fit(title, room, false), *style)]);
        } else {
            put(buf, 2, 0, stop, &left);
        }
    }
    file_line(app, t, area, if app.layout == Layout::Code { Some(right) } else { None }, buf);
}

fn progress(app: &App, t: &Theme, filled: bool) -> Vec<Span> {
    let step = app.cursor.step;
    let total = app.session.steps[step].files.len();
    let left = app.session.left_in(step);
    let elsewhere: usize = (0..app.session.steps.len()).filter(|s| *s != step).map(|s| app.session.left_in(s)).sum();
    let (strong, soft) = if filled { (t.mark(), t.mark()) } else { (t.bold(), t.quiet()) };
    let cells = 12;
    let done = if total == 0 { cells } else { (total - left) * cells / total };
    let mut out = vec![
        (format!("{left} of {} left  ", crate::doc::files(total)), strong),
        ("━".repeat(done), strong),
        ("─".repeat(cells - done), soft),
    ];
    if app.size.0 >= 84 && elsewhere > 0 {
        out.push((format!("  {elsewhere} in other Steps"), soft));
    }
    out
}

/// Which file, who changed it and where in it. The one place that says "you are here".
fn file_line(app: &App, t: &Theme, area: Rect, right: Option<Vec<Span>>, buf: &mut Buffer) {
    let y = area.bottom() - 1;
    let end = area.right() - 1;
    let sign = t.look == Look::Airport || (t.look == Look::Timetable && app.layout == Layout::Code);
    let step = &app.session.steps[app.cursor.step];
    let (strong, soft) = if sign { (t.mark(), t.mark().remove_modifier(ratatui::style::Modifier::BOLD)) } else { (t.bold(), t.quiet()) };
    if sign {
        buf.set_style(Rect::new(0, y, area.width, 1), t.mark());
    }
    let on_map = app.layout == Layout::Overview && app.map;
    let file = step.files.get(app.cursor.file).filter(|_| !on_map);
    let Some(file) = file else {
        let stop = right.map_or(end, |r| put_right(buf, end, y, &r.into_iter().map(|(s, _)| (s, soft)).collect::<Vec<_>>()));
        let (added, removed) = step.size();
        let text = if step.files.is_empty() { step.title.clone() } else { format!("{} · +{added} −{removed}", crate::doc::files(step.files.len())) };
        put(buf, 2, y, stop, &[(fit(&text, stop.saturating_sub(4), false), soft)]);
        return;
    };
    let mut tail: Vec<Span> = Vec::new();
    let wide = app.size.0 >= 84;
    if app.session.is_reviewed(app.cursor.step, app.cursor.file) {
        tail.push(("✓ reviewed   ".into(), strong));
    } else if app.session.reopened.contains(&(app.cursor.step, app.cursor.file)) {
        tail.push((if wide { "changed since you reviewed it   " } else { "changed again   " }.into(), strong));
    }
    if file.changes.len() > 1 {
        let (at, of) = (app.cursor.change + 1, file.changes.len());
        tail.push((if wide { format!("change {at} of {of}   ") } else { format!("{at}/{of}   ") }, soft));
    }
    let (at, of) = (app.cursor.file + 1, step.files.len());
    tail.push((if wide { format!("file {at} of {of}") } else { format!("file {at}/{of}") }, soft));
    if t.look == Look::Airport && app.size.0 >= 120 && let Some(next) = app.session.neighbour(app.cursor, true, app.layout == Layout::Left) {
        let name = app.session.steps[next.step].files[next.file].name().to_string();
        let same = next.step == app.cursor.step && next.file == app.cursor.file;
        tail.push((if same { "   next change below".into() } else { format!("   next: {name} →") }, strong));
    }
    if let Some(right) = right {
        tail.push(("   ".into(), soft));
        tail.extend(right.into_iter().map(|(s, style)| (s, if sign { soft } else { style })));
    }
    let stop = put_right(buf, end, y, &tail);
    let room = stop.saturating_sub(4);
    let about = match (&file.renamed_from, file.author.words()) {
        (Some(from), _) => format!("   was {from}"),
        (_, Some(words)) => format!("   {words}"),
        _ => String::new(),
    };
    let path = fit(&file.path, room, true);
    let left = room.saturating_sub(width(&path));
    let about = if left < 14 { String::new() } else { fit(&about, left, false) };
    put(buf, 2, y, stop, &[(path, strong), (about, soft)]);
}

fn empty(t: &Theme, area: Rect, buf: &mut Buffer) {
    let lines = [
        ("No Steps recorded yet", t.bold()),
        ("", t.text()),
        ("Run /buildframe in your agent's session, then send it a message.", t.text()),
        ("Its changes appear here as a Step.", t.text()),
        ("", t.text()),
        ("To review Git changes or a commit without an agent, press ? and search.", t.quiet()),
    ];
    let mut y = area.y + 1;
    for (text, style) in lines {
        for part in crate::doc::wrap(text, area.width.saturating_sub(4) as usize) {
            put(buf, area.x + 2, y, area.right(), &[(part, style)]);
            y += 1;
        }
    }
}

fn hints(app: &App) -> Vec<(String, String)> {
    let hint = |key: &str, what: &str| (key.to_string(), what.to_string());
    match app.focus {
        Focus::Writing => vec![hint("Enter", "done"), hint("Alt+Enter", "new line")],
        Focus::List => vec![hint("↑↓", "choose"), hint("Enter", "open"), hint("Esc", "back")],
        Focus::Menu => vec![hint("Enter", "run"), hint("Esc", "close")],
        Focus::Reader if app.session.steps.is_empty() => vec![hint("?", "all commands")],
        Focus::Reader if app.layout == Layout::Overview && app.map => {
            vec![hint("Enter", "open file"), hint("Space", "start reading"), hint("←→", "Step"), hint("?", "all commands")]
        }
        Focus::Reader => {
            let mut out = vec![hint("Space", "read on")];
            if app.unseen > 0 {
                out.push(hint("f", "follow the agent"));
            }
            out.extend([hint("c", "comment"), hint("m", "reviewed")]);
            if app.session.unsent() > 0 {
                out.push(("s".into(), format!("send {}", app.session.unsent())));
            }
            out.extend([hint("Tab", "files"), hint("?", "all commands")]);
            out
        }
    }
}

fn footer(app: &App, t: &Theme, area: Rect, buf: &mut Buffer) {
    let end = area.right() - 1;
    if let Some(notice) = app.notice.as_ref().filter(|_| app.focus == Focus::Reader) {
        put(buf, 2, area.y, end, &[(fit(notice, end - 2, false), t.bold())]);
        return;
    }
    let mut list = hints(app);
    let size = |list: &[(String, String)]| list.iter().map(|(k, w)| width(k) + width(w) + 4).sum::<u16>();
    // The way to every other command is the last thing to go.
    while list.len() > 2 && size(&list) > end - 1 {
        list.remove(list.len() - 2);
    }
    let mut x = 2;
    for (key, what) in list {
        x = put(buf, x, area.y, end, &[(key, t.bold()), (" ".into(), t.quiet()), (what, t.quiet()), ("   ".into(), t.quiet())]);
    }
}

fn prototype_strip(app: &App, t: &Theme, area: Rect, buf: &mut Buffer) {
    let ground = if app.colour { if app.dark { "dark" } else { "light" } } else { "no colour" };
    let sample = format!("{:?}", app.sample).to_lowercase();
    let short = format!("1-5 {}   6-9 {}   0 - {ground}   = {sample}", app.layout.name(), app.look.name());
    let style = if t.bare() { t.quiet() } else { t.quiet().bg(t.p.panel) };
    buf.set_style(area, style);
    put(buf, 2, area.y, area.right() - 1, &[(fit(&short, area.width - 3, false), style)]);
}

/// A window over the page. The page fades, so cut-off code does not compete with it.
fn floating(app: &App, t: &Theme, title: &str, most: u16, buf: &mut Buffer) -> Rect {
    let (w, h) = app.size;
    let width = most.min(w.saturating_sub(4));
    let height = (h * 3 / 4).max(10).min(h - 2);
    let area = Rect::new((w - width) / 2, (h - height) / 3, width, height);
    let style = if t.bare() { t.base() } else { t.text().bg(t.p.panel) };
    let faded = if t.bare() { Style::reset().patch(t.quiet()) } else { Style::reset().fg(t.p.rule).bg(t.p.ground) };
    for y in 0..h.saturating_sub(1 + app.strip as u16) {
        for x in 0..w {
            buf[(x, y)].set_style(faded);
        }
    }
    for y in area.y..area.bottom() {
        buf.set_stringn(area.x, y, " ".repeat(width as usize), width as usize, style);
        for x in area.x..area.right() {
            buf[(x, y)].set_style(Style::reset().patch(style));
        }
    }
    let border = if t.bare() { t.text() } else { t.rule().bg(t.p.panel) };
    ratatui::widgets::Widget::render(ratatui::widgets::Block::bordered().border_style(border), area, buf);
    put(buf, area.x + 2, area.y, area.right() - 2, &[(format!(" {title} "), t.bold().patch(if t.bare() { Style::new() } else { Style::new().bg(t.p.panel) }))]);
    Rect::new(area.x + 2, area.y + 2, width - 4, height - 3)
}

fn menu_view(app: &App, t: &Theme, buf: &mut Buffer, hits: &mut Hits) {
    let area = floating(app, t, "All commands and files", 68, buf);
    let typed = if app.query.is_empty() { vec![("▏".into(), t.bold()), ("Type to search".into(), t.quiet())] } else { vec![(format!("{}▏", app.query), t.bold())] };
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
        let style = if chosen { t.mark() } else { t.text() };
        let soft = if chosen { t.mark() } else { t.quiet() };
        if chosen {
            buf.set_style(line, style);
        }
        let (left, right, path) = match entry {
            menu::Entry::Command(_, label, key) => (label.to_string(), key.to_string(), false),
            menu::Entry::File(place, path) => (path.clone(), format!("Step {}", place.step + 1), true),
        };
        let stop = put_right(buf, area.right() - 1, y, &[(right, soft)]);
        put(buf, area.x + 1, y, stop, &[(fit(&left, stop.saturating_sub(area.x + 2), path), style)]);
        hits.push((line, Hit::Entry(at)));
    }
}
