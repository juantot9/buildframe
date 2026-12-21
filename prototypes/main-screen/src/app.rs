//! What the user is looking at, and what they can do to it. Moving around lives in movement.rs.

use crate::colours::Terminal;
use crate::config::{Config, Setting};
use crate::doc::{Page, Scope};
use crate::geometry::{Geometry, geometry};
use crate::looks::{LOOKS, Theme, read_theme};
use crate::model::*;
use crate::movement::Glide;
use crate::samples;
use crate::text::files;
use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    Reader,
    Panel,
    Overview,
    Settings,
    Menu,
    Writing,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Files,
    Comments,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sample {
    Finished,
    Working,
    Closed,
    Empty,
}

pub struct App {
    pub session: Session,
    pub config: Config,
    pub colour: bool,
    pub sample: Sample,
    pub cursor: Place,
    /// Where the cursor's row sits on screen. Rows added above it change nothing.
    pub screen_row: i32,
    pub focus: Focus,
    pub tab: Tab,
    /// The panel is floating over the code, because it has no place of its own.
    pub panel_open: bool,
    pub panel_at: usize,
    pub filter: String,
    /// Letters go to the filter, not to commands.
    pub filtering: bool,
    pub terminal: Option<Terminal>,
    pub glide: Option<Glide>,
    pub opened: HashSet<(usize, String)>,
    pub over_row: usize,
    pub over_step: usize,
    pub settings_at: usize,
    pub follow: bool,
    pub unseen: usize,
    pub query: String,
    pub menu_at: usize,
    pub notice: Option<String>,
    pub strip: bool,
    pub size: (u16, u16),
    pub quit: bool,
    pub last_mark: Vec<(usize, usize)>,
    mine: Option<Theme>,
    mine_saved: Option<SystemTime>,
    live: Vec<FileChange>,
    live_at: Instant,
    sent_at: Option<Instant>,
}

const THEME_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/my-theme.txt");

impl App {
    pub fn new(size: (u16, u16)) -> Self {
        let mut app = App {
            session: Session::default(),
            config: Config::default(),
            colour: true,
            sample: Sample::Finished,
            cursor: Place::default(),
            screen_row: 0,
            focus: Focus::Reader,
            tab: Tab::Files,
            panel_open: false,
            panel_at: 0,
            filter: String::new(),
            filtering: false,
            terminal: None,
            glide: None,
            opened: HashSet::new(),
            over_row: 0,
            over_step: 0,
            settings_at: 0,
            follow: false,
            unseen: 0,
            query: String::new(),
            menu_at: 0,
            notice: None,
            strip: true,
            size,
            quit: false,
            last_mark: vec![],
            mine: None,
            mine_saved: None,
            live: vec![],
            live_at: Instant::now(),
            sent_at: None,
        };
        app.load(Sample::Finished);
        app.read_my_theme();
        app
    }

    pub fn load(&mut self, sample: Sample) {
        self.session = if sample == Sample::Empty { Session::default() } else { samples::session() };
        self.session.closed = sample == Sample::Closed;
        self.sample = sample;
        self.focus = Focus::Reader;
        self.panel_open = false;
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
        let pick = self.config.get(Setting::Theme);
        if let Some(own) = self.terminal.filter(|_| self.colour && self.config.is(Setting::Theme, "Your terminal")) {
            return own.theme();
        }
        let mine = self.mine.filter(|_| pick == LOOKS.len() && self.colour);
        mine.unwrap_or_else(|| Theme::new(LOOKS[pick.min(LOOKS.len() - 1)], self.config.is(Setting::Ground, "dark"), self.colour))
    }
    /// The user's own theme and the terminal's colours decide the background themselves.
    pub fn theme_fixes_ground(&self) -> bool {
        self.config.is(Setting::Theme, "My theme") || self.config.is(Setting::Theme, "Your terminal")
    }
    /// Reads the user's theme again when the file was saved. True when it changed.
    fn read_my_theme(&mut self) -> bool {
        let saved = std::fs::metadata(THEME_FILE).and_then(|m| m.modified()).ok();
        if saved == self.mine_saved {
            return false;
        }
        self.mine_saved = saved;
        if let Ok(text) = std::fs::read_to_string(THEME_FILE) {
            let (theme, problems) = read_theme(&text);
            self.mine = Some(theme);
            self.notice = problems.into_iter().next();
        }
        true
    }

    pub fn geometry(&self) -> Geometry {
        geometry(&self.config, self.size, self.strip)
    }
    pub fn only_left(&self) -> bool {
        self.config.is(Setting::Show, "only what is left")
    }
    pub fn scope(&self) -> Scope {
        let Place { step, file, .. } = self.cursor;
        if self.config.is(Setting::Page, "one file at a time") {
            Scope::File(step, file)
        } else if self.only_left() {
            Scope::Left(step)
        } else {
            Scope::Step(step)
        }
    }
    pub fn page(&self) -> Page<'_> {
        let g = self.geometry();
        Page {
            session: &self.session,
            scope: self.scope(),
            width: g.reader.width as usize,
            margin: g.margin.is_some(),
            split: g.split,
            roomy: self.config.is(Setting::Spacing, "roomy"),
            wrap: self.config.is(Setting::LongLines, "wrap"),
            title: self.session.steps.get(self.cursor.step).is_some_and(|s| crate::text::width(&s.title) + 56 > self.size.0),
            writing: (self.focus == Focus::Writing).then_some(self.cursor),
        }
    }

    pub fn first_left(&self, step: usize) -> Place {
        let count = self.session.steps.get(step).map_or(0, |s| s.files.len());
        let file = (0..count).find(|f| !self.session.is_reviewed(step, *f)).unwrap_or(0);
        Place::start(step, file)
    }

    /// Marks these files, or unmarks them when all of them already were.
    pub fn mark_files(&mut self, step: usize, list: &[usize]) {
        let all = list.iter().all(|f| self.session.is_reviewed(step, *f));
        self.last_mark.clear();
        for file in list {
            let key = (step, *file);
            if all {
                self.session.reviewed.remove(&key);
            } else if self.session.reviewed.insert(key) {
                self.session.reopened.remove(&key);
                self.last_mark.push(key);
            }
        }
        let left = self.session.left_in(step);
        self.notice = Some(if all {
            format!("{} not reviewed any more.", files(list.len()))
        } else if left == 0 {
            "This Step is reviewed. u undoes it".into()
        } else {
            format!("Reviewed. {} left in this Step · u undoes it", files(left))
        });
    }

    pub fn mark(&mut self) {
        let Place { step, file, .. } = self.cursor;
        if self.session.steps.get(step).is_none_or(|s| s.files.is_empty()) {
            return;
        }
        let was = self.session.is_reviewed(step, file);
        if was && self.only_left() && !self.config.is(Setting::Page, "one file at a time") {
            self.notice = Some("Nothing left here. Space goes on to the next change.".into());
            return;
        }
        self.mark_files(step, &[file]);
        if !was {
            let notice = self.notice.take();
            match self.session.neighbour(self.cursor, true, true).filter(|p| p.step == step) {
                Some(next) => self.go(next),
                None if self.session.left_in(step) > 0 => self.go(self.first_left(step)),
                None => self.settle(),
            }
            self.notice = notice;
        }
    }

    pub fn undo_mark(&mut self) {
        let marks = std::mem::take(&mut self.last_mark);
        let Some(first) = marks.first().copied() else {
            self.notice = Some("There is no mark to undo.".into());
            return;
        };
        for key in &marks {
            self.session.reviewed.remove(key);
        }
        self.go(Place::start(first.0, first.1));
        self.notice = Some(format!("{} not reviewed any more.", files(marks.len())));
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

    /// Time passing in the made-up session. True when something changed.
    pub fn tick(&mut self) -> bool {
        let mut changed = self.read_my_theme();
        if self.glide.is_some() {
            changed = true;
            if self.lag().abs() < 0.5 {
                self.glide = None;
            }
        }
        if let Some(at) = self.sent_at {
            let (from, to) = match at.elapsed() {
                t if t > Duration::from_secs(5) => (CommentState::Working, CommentState::Done),
                t if t > Duration::from_secs(1) => (CommentState::Waiting, CommentState::Working),
                _ => return changed,
            };
            for comment in self.session.comments.values_mut().filter(|c| c.state == from) {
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
