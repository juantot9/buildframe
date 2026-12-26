//! Selecting code with the mouse. A selection is kept as places in the code, not as cells: it stays on its text
//! while the page scrolls or the agent's changes arrive, and what is copied is the source, without the line
//! numbers, signs and wraps of the screen. Letting go of the button copies it.

use crate::app::{App, Ask, Focus};
use crate::doc::{Body, Code, GUTTER, Row};
use crate::text::width;
use buildframe_core::{Line, LineKind, Place};
use std::time::{Duration, Instant};

/// Presses this close together make a double click, then a triple one.
const AGAIN: Duration = Duration::from_millis(500);
/// While the pointer waits past an edge of the page, it scrolls a row this often.
const SCROLL_EVERY: Duration = Duration::from_millis(40);

/// The version of the code a selection takes. Side by side it is the one under the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Both,
    Old,
    New,
}

impl Side {
    fn has(self, kind: LineKind) -> bool {
        match self {
            Side::Both => true,
            Side::Old => kind != LineKind::Added,
            Side::New => kind != LineKind::Removed,
        }
    }
}

/// Characters of one line, the end not included. `usize::MAX` is the end of the line.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Part {
    place: Place,
    from: usize,
    to: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Selection {
    side: Side,
    /// One click selects by character, two by word, three by line.
    clicks: u8,
    pressed: Instant,
    /// What was pressed, and what the pointer is on now.
    anchor: Part,
    head: Part,
    dragging: bool,
    /// A press alone selects nothing: it is a click.
    moved: bool,
    pointer: (u16, u16),
    scrolled: Instant,
}

impl Selection {
    /// The selected characters of a line.
    fn on(&self, place: Place) -> Option<(usize, usize)> {
        if self.clicks == 1 && !self.moved {
            return None;
        }
        let start = (self.anchor.place, self.anchor.from).min((self.head.place, self.head.from));
        let end = (self.anchor.place, self.anchor.to).max((self.head.place, self.head.to));
        let from = if place == start.0 { start.1 } else { 0 };
        let to = if place == end.0 { end.1 } else { usize::MAX };
        ((start.0..=end.0).contains(&place) && from < to).then_some((from, to))
    }
}

/// The column of cells where a character of this row starts, counted from the start of the code.
fn cell_of(code: &Code, character: usize) -> u16 {
    let shown: String = code.pieces.iter().flat_map(|p| p.text.chars()).collect();
    let indent = if code.from == 0 { 0 } else { shown.chars().count() - code.count };
    let wanted = indent + character.saturating_sub(code.from).min(code.count);
    width(&shown.chars().take(wanted).collect::<String>())
}

/// The cells of these characters: the first, and the one after the last. None when the row shows none of them.
pub fn cells(code: &Code, from: usize, to: usize) -> Option<(u16, u16)> {
    let (from, to) = (from.max(code.from), to.min(code.from + code.count));
    (from < to).then(|| (cell_of(code, from), cell_of(code, to)))
}

/// The character at this column of cells, or the end of what the row shows.
fn character_at(code: &Code, column: u16) -> usize {
    let hit = (code.from..code.from + code.count).find(|c| column < cell_of(code, c + 1));
    match hit {
        Some(character) => character,
        None if code.last => usize::MAX,
        // Past a row that goes on below, the last character it shows.
        None => (code.from + code.count).saturating_sub(1),
    }
}

/// The word around a character, or the run of spaces or signs it is in.
fn word(text: &str, at: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let kind = |c: char| if c.is_alphanumeric() || c == '_' { 0 } else { 1 + c.is_whitespace() as u8 };
    let Some(here) = chars.get(at).map(|c| kind(*c)) else { return (usize::MAX, usize::MAX) };
    let same = |c: &&char| kind(**c) == here;
    let from = at - chars[..at].iter().rev().take_while(same).count();
    (from, at + chars[at..].iter().take_while(same).count())
}

impl App {
    /// The code a row shows on one side, and the line it belongs to.
    fn code_on(&self, row: &Row, side: Side) -> Option<(Place, Code)> {
        match &row.body {
            Body::Code(code) if side.has(code.kind) => Some((row.place?, code.clone())),
            Body::Split(old, _) if side == Side::Old => Some((row.other.or(row.place)?, old.clone()?)),
            Body::Split(_, new) if side == Side::New => Some((row.place?, new.clone()?)),
            _ => None,
        }
    }

    fn part(&self, place: Place, character: usize, clicks: u8) -> Part {
        let text = self.session.line(place).map_or("", |l| &l.text);
        let (from, to) = match clicks {
            1 => (character, character.saturating_add(1)),
            2 => word(text, character),
            _ => (0, usize::MAX),
        };
        Part { place, from, to }
    }

    /// The left button went down on the page.
    pub fn press_code(&mut self, x: u16, y: u16) {
        let before = self.selection.take();
        let g = self.geometry();
        if !g.reader.contains(x, y) || self.session.steps.is_empty() {
            return;
        }
        let rows = self.rows();
        let Some(row) = rows.get(self.first_shown(&rows) + (y - g.reader.y) as usize) else { return };
        let half = g.reader.x + g.reader.width / 2;
        let (side, start) = match &row.body {
            Body::Split(..) if x < half => (Side::Old, g.reader.x),
            Body::Split(..) => (Side::New, half),
            Body::Code(code) if g.split && code.kind == LineKind::Removed => (Side::Old, g.reader.x),
            Body::Code(_) if g.split => (Side::New, g.reader.x),
            _ => (Side::Both, g.reader.x),
        };
        let Some((place, code)) = self.code_on(row, side) else { return };
        let character = character_at(&code, x.saturating_sub(start + GUTTER as u16));
        let again = before.filter(|b| {
            let near = b.pointer.0.abs_diff(x) <= 1 && b.anchor.place == place && !b.moved;
            near && self.since(b.pressed) <= AGAIN
        });
        let clicks = again.map_or(1, |b| b.clicks % 3 + 1);
        let part = self.part(place, character, clicks);
        let now = self.now();
        self.selection = Some(Selection {
            side,
            clicks,
            pressed: now,
            anchor: part,
            head: part,
            dragging: true,
            moved: false,
            pointer: (x, y),
            scrolled: now,
        });
    }

    /// The pointer moved with the button down, or the page moved under it.
    pub fn drag_code(&mut self, x: u16, y: u16) {
        let Some(mut now) = self.selection.filter(|s| s.dragging) else { return };
        now.moved |= now.pointer != (x, y);
        now.pointer = (x, y);
        let g = self.geometry();
        let rows = self.rows();
        let Some(end) = rows.len().checked_sub(1) else { return };
        let line = y.clamp(g.reader.y, g.reader.bottom() - 1) - g.reader.y;
        let at = (self.first_shown(&rows) + line as usize).min(end);
        // Between lines of code, the end of the one above.
        let above = rows[..=at].iter().enumerate().rev().find_map(|(i, r)| Some((i, self.code_on(r, now.side)?)));
        let found = above.or_else(|| rows.iter().enumerate().find_map(|(i, r)| Some((i, self.code_on(r, now.side)?))));
        if let Some((index, (place, code))) = found {
            let split = matches!(rows[index].body, Body::Split(..)) && now.side == Side::New;
            let start = g.reader.x + if split { g.reader.width / 2 } else { 0 } + GUTTER as u16;
            let character = match index.cmp(&at) {
                std::cmp::Ordering::Less => usize::MAX,
                std::cmp::Ordering::Equal => character_at(&code, x.saturating_sub(start)),
                std::cmp::Ordering::Greater => 0,
            };
            now.head = self.part(place, character, now.clicks);
        }
        self.selection = Some(now);
    }

    /// The button went up: what is selected is copied.
    pub fn release_code(&mut self, x: u16, y: u16) {
        self.drag_code(x, y);
        let Some(selection) = self.selection.as_mut().filter(|s| s.dragging) else { return };
        selection.dragging = false;
        let text = self.selected_text();
        if !text.is_empty() {
            self.ask = Some(Ask::Copy(text));
        }
    }

    /// Rows the page should scroll by, because the pointer waits past one of its edges.
    fn pull(&self) -> i32 {
        let Some(selection) = self.selection.filter(|s| s.dragging) else { return 0 };
        let reader = self.geometry().reader;
        let rows = self.rows();
        let (top, y) = (self.top(&rows), selection.pointer.1);
        (y >= reader.bottom() && top < self.highest_top(&rows)) as i32 - (y < reader.y && top > 0) as i32
    }
    pub fn pull_due(&self) -> Option<Duration> {
        let selection = self.selection.filter(|_| self.pull() != 0)?;
        Some(SCROLL_EVERY.saturating_sub(self.since(selection.scrolled)))
    }
    /// Scrolls a row when it is due, and selects on to there.
    pub fn pull_on(&mut self) {
        if self.pull_due().is_some_and(|wait| wait.is_zero()) {
            self.scroll(self.pull());
            let now = self.now();
            let Some(selection) = &mut self.selection else { return };
            selection.scrolled = now;
            let (x, y) = selection.pointer;
            self.drag_code(x, y);
        }
    }

    /// The same text after the session was read again. Gone when one of its ends is.
    pub fn keep_selection(&self, before: &buildframe_core::Session) -> Option<Selection> {
        let same = |part: Part| {
            let place = self.session.find(&before.anchor(part.place)?)?;
            let text = |line: Option<&Line>| line.map(|l| l.text.clone());
            (text(self.session.line(place)) == text(before.line(part.place))).then_some(Part { place, ..part })
        };
        let old = self.selection?;
        Some(Selection { anchor: same(old.anchor)?, head: same(old.head)?, ..old })
    }

    /// What is selected, as the source has it. Files hidden from the page are left out.
    fn selected_text(&self) -> String {
        let Some(selection) = self.selection else { return String::new() };
        let mut lines = Vec::new();
        for row in self.rows().iter().filter(|r| r.starts) {
            let Some((place, _)) = self.code_on(row, selection.side) else { continue };
            if let (Some((from, to)), Some(line)) = (selection.on(place), self.session.line(place)) {
                lines.push(line.source(from, to));
            }
        }
        lines.join("\n")
    }

    /// The selected cells of a row of code: the first, and the one after the last. `new` says which half it is in.
    pub fn selected_cells(&self, place: Option<Place>, code: &Code, new: Option<bool>) -> Option<(u16, u16)> {
        let (selection, place) = (self.selection.as_ref()?, place?);
        let wanted = match new {
            None => selection.side.has(code.kind),
            Some(new) => selection.side == if new { Side::New } else { Side::Old },
        };
        let (from, to) = selection.on(place).filter(|_| wanted)?;
        cells(code, from, to)
    }

    /// Whether the keys and the mouse are on the page, with no window over it.
    pub fn on_page(&self) -> bool {
        !self.panel_open && matches!(self.focus, Focus::Reader | Focus::Panel | Focus::Writing)
    }
}
