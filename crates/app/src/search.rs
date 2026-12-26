//! Finding text in the code of every Step. The words are typed in a window that lists the lines; once one is
//! chosen, the page shows every match and n and p go through them.

use crate::app::{App, Picking};
use crate::canvas::{Buffer, Rect};
use crate::looks::Theme;
use crate::menu;
use crate::text::{fit, width};
use crate::view::{Hit, Hits, Span, put, put_right};
use crate::view_windows::window;
use buildframe_core::{LineKind, Place};

pub struct Search {
    pub words: String,
    /// The lines that have them, in the order of the session.
    pub found: Vec<Place>,
}

/// Where the words are in a line, in characters. Capitals do not matter.
pub fn matches(text: &str, words: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if words.trim().is_empty() {
        return out;
    }
    let mut at = 0;
    if text.is_ascii() && words.is_ascii() {
        // Most lines, and there may be a hundred thousand of them at every letter typed.
        let (text, words) = (text.as_bytes(), words.as_bytes());
        while at + words.len() <= text.len() {
            if text[at..at + words.len()].eq_ignore_ascii_case(words) {
                out.push((at, at + words.len()));
                at += words.len();
            } else {
                at += 1;
            }
        }
        return out;
    }
    let lower = |s: &str| s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect::<Vec<char>>();
    let (text, words) = (lower(text), lower(words));
    while at + words.len() <= text.len() {
        if text[at..at + words.len()] == words[..] {
            out.push((at, at + words.len()));
            at += words.len();
        } else {
            at += 1;
        }
    }
    out
}

pub fn open(app: &mut App) {
    app.leave_panel();
    app.search = None;
    menu::open(app, Picking::Lines);
}

/// The words changed, or the session did.
pub fn look(app: &mut App, words: String) {
    let mut found = Vec::new();
    for (step, s) in app.session.steps.iter().enumerate() {
        for (file, f) in s.files.iter().enumerate() {
            if app.only_left() && app.session.is_reviewed(step, file) {
                continue;
            }
            for (change, c) in f.changes.iter().enumerate() {
                let lines = c.lines.iter().enumerate().filter(|(_, l)| !matches(&l.text, &words).is_empty());
                found.extend(lines.map(|(line, _)| Place { step, file, change, line }));
            }
        }
    }
    app.search = Some(Search { words, found });
}

/// After typing in the window: the list starts at the match nearest to where the person was reading.
pub fn typed(app: &mut App) {
    look(app, app.query.clone());
    let found = &app.search.as_ref().expect("just searched").found;
    app.menu_at = found.partition_point(|p| *p < app.cursor).min(found.len().saturating_sub(1));
}

/// To the next match, or the previous one, around the ends of the session.
pub fn go(app: &mut App, forward: bool) {
    let Some(search) = &app.search else { return };
    let here = app.cursor;
    let next = if forward {
        search.found.iter().find(|p| **p > here).map(|p| (*p, None))
    } else {
        search.found.iter().rfind(|p| **p < here).map(|p| (*p, None))
    };
    let around = || {
        let (end, words) = if forward {
            (search.found.first(), "Back at the first match.")
        } else {
            (search.found.last(), "Now at the last match.")
        };
        end.map(|p| (*p, Some(words)))
    };
    match next.or_else(around) {
        Some((place, notice)) => {
            app.go(place);
            app.notice = notice.map(Into::into).or(app.notice.take());
        }
        None => app.notice = Some("Nothing has those words any more.".into()),
    }
}

/// For the footer, while a search is on: `“limiter” 3 of 12`.
pub fn position(app: &App) -> Option<String> {
    let search = app.search.as_ref()?;
    let words = fit(&search.words, 20, false);
    let count = search.found.len();
    Some(match search.found.binary_search(&app.cursor) {
        Ok(at) => format!("“{words}” {} of {count}", at + 1),
        Err(_) => format!("“{words}” {count} found"),
    })
}

fn summary(app: &App, found: &[Place]) -> String {
    if app.query.trim().is_empty() {
        return "Looks in the code of every Step. Capitals do not matter.".into();
    }
    let files: std::collections::HashSet<_> = found.iter().map(|p| (p.step, p.file)).collect();
    match found.len() {
        0 => "No line has that.".into(),
        1 => "1 line.".into(),
        lines => format!("{lines} lines in {}.", crate::text::files(files.len())),
    }
}

pub fn draw(app: &App, t: &Theme, buf: &mut Buffer, hits: &mut Hits) {
    let area = window(app, t, "Find in the code", (110, app.size.1.saturating_sub(4)), true, buf);
    let end = area.right();
    let found = app.search.as_ref().map_or(&[][..], |s| &s.found);
    put(buf, area.x, area.y, end, &[("Find  ".into(), t.quiet()), (format!("{}▏", app.query), t.bold())]);
    put(buf, area.x, area.y + 1, end, &[(summary(app, found), t.quiet())]);
    let rows = area.height.saturating_sub(3) as usize;
    // The chosen line stays off the edges, so what is around it shows.
    let first = app.menu_at.saturating_sub(rows / 2).min(found.len().saturating_sub(rows));
    for (row, (at, place)) in found.iter().enumerate().skip(first).take(rows).enumerate() {
        let Some(line) = app.session.line(*place) else { continue };
        let y = area.y + 3 + row as u16;
        let bar = Rect::new(area.x, y, area.width, 1);
        let chosen = at == app.menu_at;
        let (plain, soft) = if chosen { (t.mark(), t.mark()) } else { (t.text(), t.quiet()) };
        if chosen {
            buf.set_style(bar, plain);
        }
        let step = format!("  Step {}", place.step + 1);
        let name = app.session.steps[place.step].files[place.file].name();
        let name = fit(name, (area.width / 3).saturating_sub(width(&step)), true);
        let stop = put_right(buf, end.saturating_sub(1), y, &[(name, plain), (step, soft)]);
        let sign = match line.kind {
            LineKind::Added => "+",
            LineKind::Removed => "−",
            LineKind::Context => " ",
        };
        let mut spans: Vec<Span> = vec![(format!("{:>5} {sign} ", line.number), soft)];
        spans.extend(excerpt(&line.text, &app.query, stop.saturating_sub(area.x + 10) as usize).map(|(text, hit)| {
            let style = if hit { plain.bold().underline() } else { plain };
            (text, style)
        }));
        put(buf, area.x, y, stop.saturating_sub(1), &spans);
        hits.push((bar, Hit::Entry(at)));
    }
}

/// The part of a line around its first match, without its indent, and which pieces match.
fn excerpt(text: &str, words: &str, room: usize) -> impl Iterator<Item = (String, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let found = matches(text, words);
    let indent = chars.iter().take_while(|c| c.is_whitespace()).count();
    let (from, to) = found.first().copied().unwrap_or_default();
    let cut = to > indent + room;
    let start = if cut { from.saturating_sub(room / 3) } else { indent.min(from) };
    let mut out = vec![(if cut { "…" } else { "" }.to_string(), false)];
    let mut at = start;
    for (from, to) in found.into_iter().filter(|(from, _)| *from >= start) {
        out.push((chars[at..from].iter().collect(), false));
        out.push((chars[from..to].iter().collect(), true));
        at = to;
    }
    out.push((chars[at..].iter().collect(), false));
    out.into_iter()
}
