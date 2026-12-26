//! Moving through the page. The rule: nothing moves the line being read unless the user asks.

use crate::app::{App, Focus};
use crate::config::Setting;
use crate::doc::{Row, Scope};
use buildframe_core::Place;
use std::time::{Duration, Instant};

const GLIDE: Duration = Duration::from_millis(110);

/// The page easing from where it was to where it already is. Only drawing knows about it.
#[derive(Clone, Copy)]
pub struct Glide {
    rows: f64,
    start: Instant,
}

/// Where the page was before a key.
pub struct Before {
    scope: Scope,
    top: f64,
}

impl App {
    fn height(&self) -> i32 {
        self.geometry().reader.height as i32
    }
    pub fn row_of(rows: &[Row], place: Place) -> usize {
        let found = rows.iter().position(|r| r.starts && r.holds(&place));
        found.or_else(|| rows.iter().position(|r| r.in_change(&place))).unwrap_or(0)
    }
    pub fn highest_top(&self, rows: &[Row]) -> i32 {
        (rows.len() as i32 - self.height()).max(0)
    }
    /// The first visible row.
    pub fn top(&self, rows: &[Row]) -> i32 {
        (Self::row_of(rows, self.cursor) as i32 - self.screen_row).clamp(0, self.highest_top(rows))
    }

    /// The first row on screen now, while the page glides too.
    pub fn first_shown(&self, rows: &[Row]) -> usize {
        (self.top(rows) + self.lag().round() as i32).clamp(0, self.highest_top(rows)) as usize
    }

    /// How many rows the drawing still lags behind the real position.
    pub fn lag(&self) -> f64 {
        self.glide.map_or(0.0, |g| {
            let left = 1.0 - (self.since(g.start).as_secs_f64() / GLIDE.as_secs_f64()).min(1.0);
            g.rows * left.powi(3)
        })
    }
    pub fn before(&self) -> Before {
        Before { scope: self.scope(), top: self.top(&self.rows()) as f64 + self.lag() }
    }
    /// Starts from what is on screen now, so quick keys join into one movement.
    pub fn glide_from(&mut self, before: Before) {
        self.glide = None;
        if before.scope != self.scope() || self.config.is(Setting::Motion, "instant") {
            return;
        }
        let far = self.height() as f64;
        let rows = (before.top - self.top(&self.rows()) as f64).clamp(-far, far);
        if rows.abs() >= 2.0 {
            self.glide = Some(Glide { rows, start: self.now() });
        }
    }

    /// Opens a page from its beginning when the cursor is near it.
    pub fn show_start(&mut self) {
        let rows = self.page().rows();
        let row = Self::row_of(&rows, self.cursor) as i32;
        self.screen_row = if row < self.height() - 2 { row } else { 3 };
    }

    /// An explicit jump. It scrolls only when the change is not fully on screen.
    pub fn go(&mut self, to: Place) {
        let rows = self.page().rows();
        self.go_on(&rows, to);
    }
    /// `go`, with the rows of the page the cursor is on: a big Step takes a while to lay out again.
    fn go_on(&mut self, rows: &[Row], to: Place) {
        let (top, height, before, step) = (self.top(rows), self.height(), self.scope(), self.cursor.step);
        self.cursor = to;
        self.notice = None;
        if self.scope() != before {
            if to.step != step {
                self.notice = self.session.steps.get(to.step).map(|s| format!("Now in: {}", s.title));
            }
            if to.change == 0 {
                self.show_start()
            } else {
                self.screen_row = 3
            }
            return;
        }
        let first = rows.iter().position(|r| r.in_change(&to)).unwrap_or(0) as i32;
        let last = rows.iter().rposition(|r| r.in_change(&to)).unwrap_or(0) as i32;
        let row = Self::row_of(rows, to) as i32;
        let fits = first > top && last < top + height || row > top + 1 && row < top + height - 4 && to.line > 0;
        self.screen_row = if fits { row - top } else { 4.min(height / 3) };
    }

    pub fn go_step(&mut self, forward: bool) {
        let last = self.session.steps.len().saturating_sub(1);
        let step = if forward { (self.cursor.step + 1).min(last) } else { self.cursor.step.saturating_sub(1) };
        if step == self.cursor.step {
            self.notice = Some(if forward { "This is the latest Step." } else { "This is the first Step." }.into());
            return;
        }
        self.cursor = self.first_left(step);
        self.show_start();
        self.notice = None;
    }

    pub fn go_file(&mut self, forward: bool) {
        let count = self.session.steps.get(self.cursor.step).map_or(0, |s| s.files.len());
        let file = if forward { self.cursor.file + 1 } else { self.cursor.file.wrapping_sub(1) };
        if file < count {
            self.go(Place::start(self.cursor.step, file))
        } else {
            self.notice = Some("No more files in this Step.".into())
        }
    }

    /// Scrolls the page and leaves the cursor on its line.
    pub fn scroll(&mut self, by: i32) {
        let rows = self.page().rows();
        let top = (self.top(&rows) + by).clamp(0, self.highest_top(&rows));
        self.screen_row = Self::row_of(&rows, self.cursor) as i32 - top;
    }

    /// Brings the cursor to the nearest visible line after scrolling away.
    fn cursor_in_view(&mut self, rows: &[Row]) -> bool {
        let (top, height) = (self.top(rows), self.height());
        let row = Self::row_of(rows, self.cursor) as i32;
        if (top..top + height).contains(&row) {
            return false;
        }
        let mut seen = rows.iter().enumerate().filter(|(i, r)| r.starts && (top..top + height).contains(&(*i as i32)));
        let near = if row < top { seen.next() } else { seen.next_back() };
        if let Some((index, found)) = near {
            self.cursor = found.place.unwrap();
            self.screen_row = index as i32 - top;
        }
        true
    }

    pub fn line(&mut self, by: i32) {
        let rows = self.page().rows();
        self.notice = None;
        if self.cursor_in_view(&rows) {
            return;
        }
        let top = self.top(&rows);
        let starts: Vec<usize> = (0..rows.len()).filter(|i| rows[*i].starts).collect();
        let here = Self::row_of(&rows, self.cursor);
        let Some(at) = starts.iter().position(|i| *i == here) else { return };
        let next = (at as i32 + by).clamp(0, starts.len() as i32 - 1) as usize;
        self.cursor = rows[starts[next]].place.unwrap();
        // To the next line's start, so a wrapped line or a comment comes into view whole.
        let end = starts.get(next + 1).map_or(rows.len(), |i| *i) as i32 - 1;
        let row = starts[next] as i32;
        let keep = if next == 0 { 0 } else { (row - 2).max(0) };
        let lowest = (end + 2 - self.height()).min(row - 2);
        self.screen_row = row - top.max(lowest).min(keep).max(0);
    }

    pub fn page_by(&mut self, forward: bool, share: i32) {
        let rows = self.page().rows();
        let step = ((self.height() - 3) / share).max(1);
        let old = Self::row_of(&rows, self.cursor) as i32 - self.top(&rows);
        let top = self.top(&rows) + if forward { step } else { -step };
        let top = top.clamp(0, self.highest_top(&rows));
        let near = rows.iter().enumerate().filter(|(_, r)| r.starts).min_by_key(|(i, _)| (*i as i32 - top - old).abs());
        if let Some((index, row)) = near {
            self.cursor = row.place.unwrap();
            self.screen_row = index as i32 - top;
        }
    }

    /// The one key that reads everything: the rest of this change, then the next change.
    pub fn read_on(&mut self) {
        let rows = self.page().rows();
        self.cursor_in_view(&rows);
        let (top, height, here) = (self.top(&rows), self.height(), self.cursor);
        let last = rows.iter().rposition(|r| r.in_change(&here)).unwrap_or(0) as i32;
        if last >= top + height {
            let top = (top + height - 3).min(last - 2);
            let next = rows.iter().enumerate().find(|(i, r)| r.starts && r.in_change(&here) && *i as i32 > top);
            if let Some((index, row)) = next {
                self.cursor = row.place.unwrap();
                self.screen_row = index as i32 - top;
                return;
            }
        }
        self.change_on(Some(&rows), true);
    }

    /// The way back: the earlier part of this change, then the end of the previous one.
    pub fn read_back(&mut self) {
        let rows = self.page().rows();
        self.cursor_in_view(&rows);
        let (top, here) = (self.top(&rows), self.cursor);
        let first = rows.iter().position(|r| r.in_change(&here)).unwrap_or(0) as i32;
        if first < top {
            self.up_within(&rows, (top - self.height() + 3).max(first - 2).max(0));
            return;
        }
        let Some(place) = self.session.neighbour(here, false, self.only_left()) else {
            self.notice = Some("This is the first change.".into());
            return;
        };
        let scope = self.scope();
        self.go_on(&rows, place);
        // Still on the same page, its rows have not changed.
        let rows = if self.scope() == scope { rows } else { self.page().rows() };
        let last = rows.iter().rposition(|r| r.in_change(&place)).unwrap_or(0) as i32;
        let from = last + 2 - self.height();
        if from > self.top(&rows) && from > Self::row_of(&rows, place) as i32 {
            self.up_within(&rows, from);
        }
    }
    /// Shows the current change from this row on, with the cursor on its first visible line.
    fn up_within(&mut self, rows: &[Row], top: i32) {
        let here = self.cursor;
        if let Some((index, row)) =
            rows.iter().enumerate().find(|(i, r)| r.starts && r.in_change(&here) && *i as i32 >= top)
        {
            self.cursor = row.place.unwrap();
            self.screen_row = index as i32 - top;
        }
    }

    pub fn change(&mut self, forward: bool) {
        self.change_on(None, forward);
    }
    /// `change`, with the rows of the page the cursor is on when the caller has them already.
    fn change_on(&mut self, rows: Option<&[Row]>, forward: bool) {
        match (self.session.neighbour(self.cursor, forward, self.only_left()), rows) {
            (Some(place), Some(rows)) => self.go_on(rows, place),
            (Some(place), None) => self.go(place),
            (None, _) => {
                self.notice =
                    Some(if forward { "That was the last change." } else { "This is the first change." }.into())
            }
        }
    }

    /// After a change of settings or marks: stay on this line, or on the next one still shown.
    pub fn settle(&mut self) {
        let step = self.cursor.step;
        if matches!(self.scope(), Scope::Left(_)) && self.session.is_reviewed(step, self.cursor.file) {
            let next = self.session.neighbour(self.cursor, true, true).filter(|p| p.step == step);
            self.cursor = next.unwrap_or_else(|| self.first_left(step));
            self.show_start();
        }
    }

    /// Shows the whole comment under the cursor, moving the page as little as possible.
    pub fn show_note(&mut self) {
        let rows = self.page().rows();
        let end = rows.iter().rposition(|r| r.place == Some(self.cursor)).unwrap_or(0) as i32;
        let row = Self::row_of(&rows, self.cursor) as i32;
        let over = end + 1 - (self.top(&rows) + self.height());
        if over > 0 {
            self.screen_row = row - (self.top(&rows) + over).min(row);
        }
    }

    pub fn leave_panel(&mut self) {
        self.focus = Focus::Reader;
        self.panel_open = false;
        self.filter.clear();
        self.filtering = false;
    }
}
