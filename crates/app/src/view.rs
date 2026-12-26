//! One frame: header, panel, reader, footer, and whatever floats on top.

use crate::app::{App, Focus, Picking, Tab};
use crate::canvas::{Buffer, Rect};
use crate::config::Setting;
use crate::looks::{Look, Theme};
use crate::text::{files, fit, width, wrap};
use crate::{panel, view_overview, view_panel, view_reader, view_windows};
use buildframe_core::{Mark, Place, StepKind};
use opentui::style::{Attributes, Style};

#[derive(Clone)]
pub enum Hit {
    Line(Place, i32),
    Panel(panel::Item),
    Tab(Tab),
    Entry(usize),
    Setting(usize),
    Cell(usize, Option<usize>),
    /// Where this row of the comment box goes.
    Box(usize),
}
pub type Hits = Vec<(Rect, Hit)>;
pub type Span = (String, Style);

/// Writes spans from the left and returns the next free column.
pub fn put(buf: &mut Buffer, x: u16, y: u16, end: u16, spans: &[Span]) -> u16 {
    let mut x = x;
    let end = end.min(buf.area.width);
    for (text, style) in spans {
        if x >= end || y >= buf.area.height {
            break;
        }
        x = buf.write(x, y, end, text, *style);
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
    if app.session.steps.is_empty() {
        empty(app, &t, &g.reader, buf);
    } else if app.focus == Focus::Overview {
        let area = Rect::new(2, 0, app.size.0.saturating_sub(4), g.footer.y.saturating_sub(1));
        view_overview::draw(app, &t, area, buf, &mut hits);
    } else {
        step_line(app, &t, g.header, buf);
        file_line(app, &t, g.header, buf);
        if let Some(stops) = g.stops {
            view_panel::stops(app, &t, stops, buf);
        }
        view_reader::draw(app, &t, &g, buf, &mut hits);
        if let Some(side) = g.panel {
            view_panel::draw(app, &t, Rect::new(side.x + 1, side.y, side.width - 2, side.height), buf, &mut hits);
        }
    }
    footer(app, &t, g.footer, buf);
    if app.panel_open {
        let area = view_windows::window(app, &t, "", (72, app.size.1 * 4 / 5), true, buf);
        view_panel::draw(app, &t, area, buf, &mut hits);
    }
    match app.focus {
        Focus::Menu => view_windows::menu(app, &t, buf, &mut hits),
        Focus::Settings => view_windows::settings(app, &t, buf, &mut hits),
        _ => {}
    }
    hits
}

/// The message that started this Step, and how much of it is left.
fn step_line(app: &App, t: &Theme, area: Rect, buf: &mut Buffer) {
    let end = area.right() - 1;
    let step = &app.session.steps[app.cursor.step];
    let filled = t.look == Look::Timetable;
    let (strong, soft) = if filled { (t.mark(), t.mark()) } else { (t.bold(), t.quiet()) };
    if filled {
        buf.set_style(Rect::new(0, 0, area.width, 1), t.mark());
    }
    let mut right: Vec<Span> = Vec::new();
    let fresh = app.fresh().count();
    if fresh > 0 {
        let word = if fresh == 1 { "change" } else { "changes" };
        right.push((format!("{fresh} new {word}   "), if filled { strong } else { t.ink() }));
    }
    if app.follow {
        right.push(("Following   ".into(), if filled { strong } else { t.ink() }));
    } else if app.working() {
        right.push(("Agent working   ".into(), soft));
    }
    if !app.session.open && !app.is_loose() {
        right.push(("Session closed   ".into(), soft));
    }
    let left = app.session.left_in(app.cursor.step);
    if left > 0 && app.size.0 >= 84 {
        right.push((format!("{left} left   "), soft));
    }
    if step.kind != StepKind::Uncommitted {
        let word = if step.kind == StepKind::Commit { "Commit" } else { "Step" };
        right.push((format!("{word} {} of {}", app.cursor.step + 1, app.session.steps.len()), soft));
    }
    let stop = put_right(buf, end, 0, &right);
    put(buf, 2, 0, stop, &[(fit(&step.title, stop.saturating_sub(4), false), strong)]);
}

/// Which file, who changed it and where in it. The one place that says "you are here".
fn file_line(app: &App, t: &Theme, area: Rect, buf: &mut Buffer) {
    let y = area.bottom() - 1;
    let end = area.right() - 1;
    let sign = t.look == Look::Airport;
    let step = &app.session.steps[app.cursor.step];
    let (strong, soft) = if sign {
        (t.mark(), Style { attributes: t.mark().attributes & !Attributes::BOLD, ..t.mark() })
    } else {
        (t.bold(), t.quiet())
    };
    if sign {
        buf.set_style(Rect::new(0, y, area.width, 1), soft);
    }
    let Some(file) = step.files.get(app.cursor.file) else { return };
    let mut tail: Vec<Span> = Vec::new();
    let wide = app.size.0 >= 84;
    if app.is_fresh(app.cursor) {
        tail.push(("new   ".into(), strong));
    }
    if app.session.is_reviewed(app.cursor.step, app.cursor.file) {
        tail.push(("✓ reviewed   ".into(), strong));
    } else if app.session.mark(app.cursor.step, app.cursor.file) == Mark::Reopened {
        tail.push((if wide { "changed since you reviewed it   " } else { "changed again   " }.into(), strong));
    }
    if file.changes.len() > 1 {
        let (at, of) = (app.cursor.change + 1, file.changes.len());
        tail.push((if wide { format!("change {at} of {of}   ") } else { format!("{at}/{of}   ") }, soft));
    }
    let (at, of) = (app.cursor.file + 1, step.files.len());
    tail.push((if wide { format!("file {at} of {of}") } else { format!("file {at}/{of}") }, soft));
    if sign
        && app.size.0 >= 120
        && let Some(next) = app.session.neighbour(app.cursor, true, app.only_left())
    {
        let name = app.session.steps[next.step].files[next.file].name().to_string();
        let same = next.step == app.cursor.step && next.file == app.cursor.file;
        tail.push((if same { "   next change below".into() } else { format!("   next: {name} →") }, strong));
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

fn empty(app: &App, t: &Theme, area: &Rect, buf: &mut Buffer) {
    if !app.loaded {
        put(buf, 2, 2, area.right(), &[("Reading the session…".into(), t.quiet())]);
        return;
    }
    let lines = if app.session.harness.is_empty() {
        [
            ("Nothing to review yet", t.bold()),
            ("", t.text()),
            (
                "Run /buildframe in your agent's session, then send it a message. Its changes appear here as a Step.",
                t.text(),
            ),
            ("Changes you make yourself appear here too, until you commit them.", t.quiet()),
        ]
    } else {
        [
            ("This session is being recorded", t.bold()),
            ("", t.text()),
            ("Send your agent a message. What it changes appears here as a Step.", t.text()),
            ("", t.text()),
        ]
    };
    let mut y = 2;
    for (text, style) in lines {
        for part in wrap(text, area.width.saturating_sub(4) as usize) {
            put(buf, 2, y, area.right(), &[(part, style)]);
            y += 1;
        }
    }
}

fn hints(app: &App) -> Vec<(String, String)> {
    let hint = |key: &str, what: &str| (key.to_string(), what.to_string());
    match app.focus {
        Focus::Writing => vec![hint("Enter", "done"), hint("Alt+Enter", "new line"), hint("Ctrl+Z", "undo")],
        Focus::Panel if app.filtering => vec![hint("Enter", "open"), hint("↑↓", "choose"), hint("Esc", "all files")],
        Focus::Panel if app.tab == Tab::Comments => vec![
            hint("Enter", "go to it"),
            hint("h", "Steps"),
            hint("Esc", "back to the code"),
            hint("?", "everything"),
        ],
        Focus::Panel => vec![
            hint("Enter", "open"),
            hint("Space", "reviewed"),
            hint("/", "find"),
            hint("l", "comments"),
            hint("Esc", "back to the code"),
            hint("?", "everything"),
        ],
        Focus::Overview => vec![hint("Enter", "open"), hint("h l", "Step"), hint("Esc", "back to the code")],
        Focus::Settings => vec![hint("h l", "change"), hint("r", "all defaults"), hint("Esc", "done")],
        Focus::Menu if matches!(app.picking, Picking::Commits(..)) => match crate::view_picker::range(app) {
            None => vec![hint("Enter", "review this commit"), hint("Tab", "start a range here"), hint("Esc", "close")],
            Some((newest, oldest)) => {
                let count = oldest - newest + 1;
                let review =
                    if count == 1 { "review this commit".into() } else { format!("review these {count} commits") };
                vec![("Enter".into(), review), hint("Tab", "stop choosing a range"), hint("Esc", "close")]
            }
        },
        Focus::Menu if app.picking == Picking::Sessions => {
            let delete = if app.deleting.is_some() { "delete: press again" } else { "delete" };
            vec![hint("Enter", "show it"), hint("Ctrl+P", "pin or unpin"), hint("Ctrl+D", delete), hint("Esc", "close")]
        }
        Focus::Menu if app.picking == Picking::Target => vec![hint("Enter", "send"), hint("Esc", "do not send")],
        Focus::Menu if app.picking == Picking::Lines => {
            vec![hint("Enter", "go to it"), hint("↑↓", "choose"), hint("Esc", "close")]
        }
        Focus::Menu => vec![hint("Enter", "run"), hint("Esc", "close")],
        Focus::Reader if app.session.steps.is_empty() => vec![hint(",", "settings"), hint("?", "everything")],
        Focus::Reader => {
            let mut out = vec![hint("Space", "read on"), hint("b", "back")];
            if let Some(at) = crate::search::position(app) {
                out = vec![("n p".into(), at), hint("Esc", "end the search"), hint("Space", "read on")];
            }
            if app.fresh().next().is_some() {
                out.push(hint("w", "what is new"));
                if app.working() && !app.follow {
                    out.push(hint("f", "follow the agent"));
                }
            }
            out.extend([hint("c", "comment"), hint("m", "reviewed")]);
            if app.session.unsent() > 0 {
                out.push(("s".into(), format!("send {}", app.session.unsent())));
            }
            out.extend([hint("Tab", "Steps"), hint("v", "comments"), hint("o", "overview"), hint("?", "everything")]);
            out
        }
    }
}

fn footer(app: &App, t: &Theme, area: Rect, buf: &mut Buffer) {
    let end = area.right() - 1;
    if let Some(notice) = app.notice.as_ref().filter(|_| !matches!(app.focus, Focus::Writing | Focus::Overview)) {
        put(buf, 2, area.y, end, &[(fit(notice, end.saturating_sub(2), false), t.bold())]);
        return;
    }
    let mut list = hints(app);
    let size = |list: &[(String, String)]| list.iter().map(|(k, w)| width(k) + width(w) + 4).sum::<u16>();
    // The way to everything else is the last thing to go.
    while list.len() > 2 && size(&list) > end + 1 {
        list.remove(list.len() - 2);
    }
    let mut x = 2;
    for (key, what) in list {
        x = put(
            buf,
            x,
            area.y,
            end,
            &[(key, t.bold()), (" ".into(), t.quiet()), (what, t.quiet()), ("   ".into(), t.quiet())],
        );
    }
}

/// Added is solid and removed is shaded, so the bar reads without colour.
pub fn bar(t: &Theme, size: (usize, usize), most: usize, cells: usize, chosen: bool) -> Vec<Span> {
    let share = |n: usize| if n == 0 { 0 } else { (n * cells / most.max(1)).max(1) };
    let (added, removed) = (share(size.0).min(cells), share(size.1));
    let paint = |c| if chosen { t.mark() } else { Style::new().fg(c) };
    vec![("█".repeat(added), paint(t.p.plus)), ("▒".repeat(removed.min(cells - added)), paint(t.p.minus))]
}

pub fn facts(app: &App) -> String {
    let steps = &app.session.steps;
    let (added, removed) = steps.iter().map(|s| s.size()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let left: usize = (0..steps.len()).map(|s| app.session.left_in(s)).sum();
    let count = |who: &str| steps.iter().flat_map(|s| &s.files).filter(|f| f.author.short() == who).count();
    let unique: std::collections::HashSet<&str> =
        steps.iter().flat_map(|s| &s.files).map(|f| f.path.as_str()).collect();
    let mut out = vec![
        format!("{} Step{}", steps.len(), if steps.len() == 1 { "" } else { "s" }),
        files(unique.len()),
        format!("+{added} −{removed}"),
        format!("{left} left to review"),
    ];
    for (who, words) in [
        ("you", "by you"),
        ("shell", "during shell commands"),
        ("shared", "shared with another session"),
        ("unknown", "by an unknown author"),
    ] {
        if count(who) > 0 {
            out.push(format!("{} {words}", count(who)));
        }
    }
    out.join(" · ")
}

pub fn roomy(app: &App) -> bool {
    app.config.is(Setting::Spacing, "roomy")
}
