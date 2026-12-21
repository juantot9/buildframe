//! What the user is looking at, and how it moves. The rule: nothing moves the line being read.

use crate::doc::{Body, Page, Row, Scope};
use crate::geometry::{Geometry, geometry};
use crate::looks::{Look, Theme};
use crate::model::*;
use crate::samples;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    Steps,
    Code,
    Page,
    Left,
    Overview,
}

pub const LAYOUTS: [Layout; 5] = [Layout::Steps, Layout::Code, Layout::Page, Layout::Left, Layout::Overview];

impl Layout {
    pub fn name(self) -> &'static str {
        match self {
            Layout::Steps => "Steps",
            Layout::Code => "Code",
            Layout::Page => "One long page",
            Layout::Left => "What's left",
            Layout::Overview => "Overview",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    Reader,
    List,
    Menu,
    Writing,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sample {
    Finished,
    Working,
    Closed,
    Empty,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Step(usize),
    File(usize, usize),
}

pub struct App {
    pub session: Session,
    pub layout: Layout,
    pub look: Look,
    pub dark: bool,
    pub colour: bool,
    pub sample: Sample,
    pub cursor: Place,
    /// Where the cursor's row sits on screen. Rows added above it change nothing.
    pub screen_row: i32,
    pub focus: Focus,
    pub list_open: bool,
    pub list_at: usize,
    /// Overview only: the map is showing instead of code.
    pub map: bool,
    pub follow: bool,
    pub unseen: usize,
    pub query: String,
    pub menu_at: usize,
    pub notice: Option<String>,
    pub strip: bool,
    pub size: (u16, u16),
    pub quit: bool,
    pub last_mark: Option<(usize, usize)>,
    live: Vec<FileChange>,
    live_at: Instant,
    sent_at: Option<Instant>,
}

impl App {
    pub fn new(size: (u16, u16)) -> Self {
        let mut app = App {
            session: Session::default(),
            layout: Layout::Steps,
            look: Look::Timetable,
            dark: true,
            colour: true,
            sample: Sample::Finished,
            cursor: Place::default(),
            screen_row: 0,
            focus: Focus::Reader,
            list_open: false,
            list_at: 0,
            map: true,
            follow: false,
            unseen: 0,
            query: String::new(),
            menu_at: 0,
            notice: None,
            strip: true,
            size,
            quit: false,
            last_mark: None,
            live: vec![],
            live_at: Instant::now(),
            sent_at: None,
        };
        app.load(Sample::Finished);
        app
    }

    pub fn load(&mut self, sample: Sample) {
        self.session = if sample == Sample::Empty { Session::default() } else { samples::session() };
        self.session.closed = sample == Sample::Closed;
        self.sample = sample;
        self.focus = Focus::Reader;
        self.list_open = false;
        self.follow = false;
        self.unseen = 0;
        self.sent_at = None;
        self.live = vec![];
        if sample == Sample::Working {
            self.live = samples::live_files();
            self.live_at = Instant::now();
            self.session.steps.push(Step {
                title: "Now do the same for logout".into(),
                time: "15:31".into(),
                files: vec![],
                answer: None,
                working: true,
            });
        }
        self.cursor = self.first_left(samples::LATEST);
        self.show_start();
    }

    pub fn theme(&self) -> Theme {
        Theme::new(self.look, self.dark, self.colour)
    }
    pub fn geometry(&self) -> Geometry {
        geometry(self)
    }
    pub fn scope(&self) -> Scope {
        match self.layout {
            Layout::Page => Scope::Step(self.cursor.step),
            Layout::Left => Scope::Left(self.cursor.step),
            _ => Scope::File(self.cursor.step, self.cursor.file),
        }
    }
    pub fn page(&self) -> Page<'_> {
        let g = self.geometry();
        Page {
            session: &self.session,
            scope: self.scope(),
            width: g.reader.width as usize,
            margin: g.margin.is_some(),
            writing: (self.focus == Focus::Writing).then_some(self.cursor),
        }
    }
    fn height(&self) -> i32 {
        self.geometry().reader.height as i32
    }
    pub fn row_of(rows: &[Row], place: Place) -> usize {
        rows.iter()
            .position(|r| r.starts && r.place == Some(place))
            .or_else(|| rows.iter().position(|r| r.place.is_some_and(|p| p.same_change(&place))))
            .unwrap_or(0)
    }
    /// The first visible row.
    pub fn top(&self, rows: &[Row]) -> i32 {
        let most = (rows.len() as i32 - self.height()).max(0);
        (Self::row_of(rows, self.cursor) as i32 - self.screen_row).clamp(0, most)
    }

    fn first_left(&self, step: usize) -> Place {
        let files = self.session.steps.get(step).map_or(0, |s| s.files.len());
        let file = (0..files).find(|f| !self.session.is_reviewed(step, *f)).unwrap_or(0);
        Place::start(step, file)
    }

    /// Opens a page from its beginning when the cursor is near it.
    pub fn show_start(&mut self) {
        let rows = self.page().rows();
        let row = Self::row_of(&rows, self.cursor) as i32;
        self.screen_row = if row < self.height() * 2 / 3 { row } else { 3 };
    }

    /// An explicit jump. It scrolls only when the change is not fully on screen.
    pub fn go(&mut self, to: Place) {
        let rows = self.page().rows();
        let (top, height, before) = (self.top(&rows), self.height(), self.scope());
        self.cursor = to;
        self.notice = None;
        if self.scope() != before {
            if to.step != self.step_of(before) {
                self.notice = self.session.steps.get(to.step).map(|s| format!("Now in: {}", s.title));
            }
            if to.change == 0 && self.layout != Layout::Left { self.show_start() } else { self.screen_row = 3 }
            return;
        }
        let of_change = |r: &Row| r.place.is_some_and(|p| p.same_change(&to));
        let first = rows.iter().position(of_change).unwrap_or(0) as i32;
        let last = rows.iter().rposition(of_change).unwrap_or(0) as i32;
        let fits = first > top && last < top + height;
        self.screen_row = if fits { first - top } else { 3 };
    }
    fn step_of(&self, scope: Scope) -> usize {
        match scope {
            Scope::File(step, _) | Scope::Step(step) | Scope::Left(step) => step,
        }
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
        let files = self.session.steps.get(self.cursor.step).map_or(0, |s| s.files.len());
        let file = if forward { self.cursor.file + 1 } else { self.cursor.file.wrapping_sub(1) };
        if file < files { self.go(Place::start(self.cursor.step, file)) } else { self.notice = Some("No more files in this Step.".into()) }
    }

    fn set_top(&mut self, rows: &[Row], top: i32) {
        let most = (rows.len() as i32 - self.height()).max(0);
        self.screen_row = Self::row_of(rows, self.cursor) as i32 - top.clamp(0, most);
    }

    /// Scrolls the page and leaves the cursor on its line.
    pub fn scroll(&mut self, by: i32) {
        let rows = self.page().rows();
        let top = self.top(&rows) + by;
        self.set_top(&rows, top);
    }

    /// Brings the cursor back to the nearest visible line after scrolling away.
    fn cursor_in_view(&mut self, rows: &[Row]) -> bool {
        let (top, height) = (self.top(rows), self.height());
        let row = Self::row_of(rows, self.cursor) as i32;
        if (top..top + height).contains(&row) {
            return false;
        }
        let seen = || rows.iter().enumerate().filter(|(i, r)| r.starts && (top..top + height).contains(&(*i as i32)));
        let near = if row < top { seen().next() } else { seen().last() };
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
        // The next row's end, so a wrapped line or a comment comes into view whole.
        let end = starts.get(next + 1).map_or(rows.len(), |i| *i) as i32 - 1;
        let height = self.height();
        let row = starts[next] as i32;
        let keep = if next == 0 { 0 } else { (row - 2).max(0) };
        let lowest = (end + 2 - height).min(row - 2);
        self.screen_row = row - top.max(lowest).min(keep).max(0);
    }

    pub fn page_by(&mut self, forward: bool) {
        let rows = self.page().rows();
        let step = (self.height() - 3).max(1);
        let old = Self::row_of(&rows, self.cursor) as i32 - self.top(&rows);
        let top = self.top(&rows) + if forward { step } else { -step };
        let top = top.clamp(0, (rows.len() as i32 - self.height()).max(0));
        let near = rows.iter().enumerate().filter(|(_, r)| r.starts).min_by_key(|(i, _)| (*i as i32 - top - old).abs());
        if let Some((index, row)) = near {
            self.cursor = row.place.unwrap();
            self.screen_row = index as i32 - top;
        }
    }

    /// The one key that reads everything: the rest of this change, then the next change.
    pub fn read_on(&mut self) {
        if self.layout == Layout::Overview && self.map {
            self.map = false;
            self.show_start();
            return;
        }
        let rows = self.page().rows();
        self.cursor_in_view(&rows);
        let (top, height) = (self.top(&rows), self.height());
        let here = self.cursor;
        let last = rows.iter().rposition(|r| r.place.is_some_and(|p| p.same_change(&here))).unwrap_or(0) as i32;
        if last >= top + height {
            let top = (top + height - 3).min(last - 2);
            let next = rows.iter().enumerate().find(|(i, r)| r.starts && *i as i32 >= top + 1);
            if let Some((index, row)) = next {
                self.cursor = row.place.unwrap();
                self.screen_row = index as i32 - top;
            }
            return;
        }
        self.change(true);
    }

    pub fn change(&mut self, forward: bool) {
        match self.session.neighbour(self.cursor, forward, self.layout == Layout::Left) {
            Some(place) => self.go(place),
            None => self.notice = Some(if forward { "That was the last change." } else { "This is the first change." }.into()),
        }
    }

    /// After a change of layout or marks: stay on this line, or on the next one that is still shown.
    pub fn settle(&mut self) {
        if self.layout == Layout::Left && self.session.is_reviewed(self.cursor.step, self.cursor.file) {
            let step = self.cursor.step;
            let next = self.session.neighbour(self.cursor, true, true).filter(|p| p.step == step);
            let any = || (0..self.session.steps[step].files.len()).find(|f| !self.session.is_reviewed(step, *f));
            if let Some(place) = next.or_else(|| any().map(|f| Place::start(step, f))) {
                self.cursor = place;
            }
        }
    }

    pub fn mark(&mut self) {
        let key = (self.cursor.step, self.cursor.file);
        if self.session.steps.get(key.0).is_none_or(|s| s.files.is_empty()) {
            return;
        }
        if self.layout == Layout::Left && self.session.is_reviewed(key.0, key.1) {
            self.notice = Some("Nothing left here. Space goes to the next change you have not reviewed.".into());
            return;
        }
        self.last_mark = Some(key);
        if self.session.reviewed.remove(&key) {
            self.notice = Some("Not reviewed any more.".into());
            return;
        }
        self.session.reviewed.insert(key);
        self.session.reopened.remove(&key);
        let left = self.session.left_in(key.0);
        if left == 0 {
            self.settle();
            self.show_start();
            self.notice = Some("This Step is reviewed.".into());
            return;
        }
        let next = self.session.neighbour(self.cursor, true, true).filter(|p| p.step == key.0);
        let place = next.unwrap_or_else(|| self.first_left(key.0));
        self.go(place);
        self.notice = Some(format!("Reviewed. {} left in this Step · u undoes it", crate::doc::files(left)));
    }

    pub fn undo_mark(&mut self) {
        let Some(key) = self.last_mark.take() else { return };
        self.session.reviewed.remove(&key);
        self.go(Place::start(key.0, key.1));
        self.notice = Some("Not reviewed any more.".into());
    }

    /// Shows the whole comment under the cursor, moving the page as little as possible.
    pub fn show_note(&mut self) {
        let rows = self.page().rows();
        let end = rows.iter().rposition(|r| r.place == Some(self.cursor)).unwrap_or(0) as i32;
        let row = Self::row_of(&rows, self.cursor) as i32;
        let over = end + 1 - (self.top(&rows) + self.height());
        if over > 0 {
            let top = (self.top(&rows) + over).min(row);
            self.screen_row = row - top;
        }
    }

    pub fn send(&mut self) {
        let count = self.session.unsent();
        self.notice = Some(if count == 0 {
            "There is nothing to send. Press c on a line to comment.".into()
        } else if self.session.closed {
            "The session is closed. Your comments are kept here, not sent.".into()
        } else {
            for comment in self.session.comments.values_mut().filter(|c| c.state == CommentState::NotSent) {
                comment.state = CommentState::Waiting;
            }
            self.sent_at = Some(Instant::now());
            format!("Sent {count} together.")
        });
    }

    pub fn toggle_follow(&mut self) {
        self.follow = !self.follow && self.sample == Sample::Working;
        self.unseen = 0;
        if self.follow {
            self.map = false;
            self.newest();
        } else {
            self.notice = Some(if self.sample == Sample::Working { "Follow is off." } else { "The agent is not working now." }.into());
        }
    }
    fn newest(&mut self) {
        let step = self.session.steps.len() - 1;
        if let Some(file) = self.session.steps[step].files.len().checked_sub(1) {
            let change = self.session.steps[step].files[file].changes.len().saturating_sub(1);
            self.go(Place { step, file, change, line: 0 });
            self.notice = None;
        }
    }

    pub fn items(&self) -> Vec<Item> {
        let mut out = Vec::new();
        for (step, s) in self.session.steps.iter().enumerate() {
            out.push(Item::Step(step));
            if step == self.cursor.step {
                out.extend((0..s.files.len()).map(|file| Item::File(step, file)));
            }
        }
        out
    }
    pub fn open_list(&mut self) {
        let here = Item::File(self.cursor.step, self.cursor.file);
        let items = self.items();
        self.list_at = items.iter().position(|i| *i == here).or_else(|| items.iter().position(|i| *i == Item::Step(self.cursor.step))).unwrap_or(0);
        self.focus = Focus::List;
        self.list_open = self.geometry().side.is_none() || self.layout == Layout::Overview;
    }
    pub fn pick(&mut self, item: Item) {
        let place = match item {
            Item::Step(step) => self.first_left(step),
            Item::File(step, file) => Place::start(step, file),
        };
        self.focus = Focus::Reader;
        self.list_open = false;
        self.map = false;
        self.go(place);
    }

    /// Time passing in the made-up session. True when something changed.
    pub fn tick(&mut self) -> bool {
        let mut changed = false;
        if let Some(at) = self.sent_at {
            let (from, to) = match at.elapsed() {
                t if t > Duration::from_secs(5) => (CommentState::Working, CommentState::Done),
                t if t > Duration::from_secs(1) => (CommentState::Waiting, CommentState::Working),
                _ => (CommentState::Done, CommentState::Done),
            };
            for comment in self.session.comments.values_mut().filter(|c| c.state == from && from != to) {
                comment.state = to;
                if to == CommentState::Done {
                    comment.answer = Some("This is a made-up answer. The real one would appear here in full.".into());
                }
                changed = true;
            }
        }
        if !self.live.is_empty() && self.live_at.elapsed() > Duration::from_secs(4) {
            self.arrive();
            changed = true;
        }
        changed
    }

    /// The next live change lands. Only Follow moves the view.
    pub fn arrive(&mut self) {
        self.live_at = Instant::now();
        let Some(next) = self.live.first_mut() else { return };
        let change = next.changes.remove(0);
        let (path, empty) = (next.path.clone(), next.changes.is_empty());
        let shell = FileChange { changes: vec![], ..next.clone() };
        if empty {
            self.live.remove(0);
        }
        let done = self.live.is_empty();
        let step = self.session.steps.last_mut().unwrap();
        if step.files.last().is_none_or(|f| f.path != path) {
            step.files.push(shell);
        }
        step.files.last_mut().unwrap().changes.push(change);
        step.working = !done;
        if self.follow && self.focus == Focus::Reader { self.newest() } else { self.unseen += 1 }
    }
}

pub fn has_code(rows: &[Row]) -> bool {
    rows.iter().any(|r| matches!(r.body, Body::Code { .. }))
}
