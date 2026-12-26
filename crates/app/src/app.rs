//! What the user is looking at, and what they can do to it. Moving around lives in movement.rs.

use crate::colours::Terminal;
use crate::config::{Config, Setting};
use crate::doc::{Page, Scope};
use crate::files::{MyTheme, save_settings};
use crate::fresh::Fresh;
use crate::geometry::{Geometry, geometry};
use crate::looks::{LOOKS, Theme};
use crate::memo::Memo;
use crate::movement::Glide;
use crate::search::Search;
use crate::selecting::Selection;
use crate::text::files;
use crate::worker::Source;
use crate::writing::Writing;
use buildframe_core::{CommentState, Commit, Mark, Place, Project, Session, SessionInfo, StepKind};
use std::collections::HashSet;
use std::time::Instant;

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

/// What the main loop does for the app, because it owns the terminal and the worker.
#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Edit { path: String, line: usize },
    Show(Source),
    Copy(String),
}

/// What the menu is choosing from.
#[derive(Clone, PartialEq, Debug)]
pub enum Picking {
    Everything,
    /// Commits, the newest first, and where a range starts once the person said so.
    Commits(Vec<Commit>, Option<usize>),
    /// Which open session gets the comments.
    Target,
    /// The recorded sessions, to switch to, pin or delete.
    Sessions,
    /// Lines of code that have the words being typed.
    Lines,
}

pub struct App {
    pub session: Session,
    pub sessions: Vec<SessionInfo>,
    /// Where comments and marks are saved. None in tests of the screen alone.
    pub project: Option<Project>,
    /// Counts what this window saved, so an older reading of the session is not shown over it.
    pub saves: u64,
    /// The session has been read at least once.
    pub loaded: bool,
    pub config: Config,
    pub colour: bool,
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
    pub mine: MyTheme,
    pub glide: Option<Glide>,
    pub opened: HashSet<(usize, String)>,
    /// The older Steps are listed too.
    pub earlier_open: bool,
    pub over_row: usize,
    pub over_step: usize,
    pub settings_at: usize,
    pub follow: bool,
    pub fresh: Fresh,
    pub search: Option<Search>,
    pub query: String,
    pub menu_at: usize,
    pub picking: Picking,
    pub notice: Option<String>,
    /// The notice on screen, and since when. It leaves by itself.
    pub noticed: Option<(String, Instant)>,
    pub size: (u16, u16),
    pub quit: bool,
    pub last_mark: Vec<(usize, usize)>,
    pub ask: Option<Ask>,
    /// A session asked to be deleted once, and when. A second ask soon after deletes it.
    pub deleting: Option<(String, Instant)>,
    pub memo: Memo,
    /// Since when the comment being typed has not been saved (`typing.rs`).
    pub typing: Option<Instant>,
    /// The box of the comment being written.
    pub writing: Option<Writing>,
    pub selection: Option<Selection>,
    /// What the box is made from. None in tests of the screen alone, which use a terminal of their own.
    pub ui: Option<opentui::App>,
}

impl App {
    pub fn new(size: (u16, u16)) -> Self {
        App {
            session: Session::default(),
            sessions: vec![],
            project: None,
            saves: 0,
            loaded: false,
            config: Config::default(),
            colour: true,
            cursor: Place::default(),
            screen_row: 0,
            focus: Focus::Reader,
            tab: Tab::Files,
            panel_open: false,
            panel_at: 0,
            filter: String::new(),
            filtering: false,
            terminal: None,
            mine: MyTheme::default(),
            glide: None,
            opened: HashSet::new(),
            earlier_open: false,
            over_row: 0,
            over_step: 0,
            settings_at: 0,
            follow: false,
            fresh: Fresh::default(),
            search: None,
            query: String::new(),
            menu_at: 0,
            picking: Picking::Everything,
            notice: None,
            noticed: None,
            size,
            quit: false,
            last_mark: vec![],
            ask: None,
            deleting: None,
            memo: Memo::default(),
            typing: None,
            writing: None,
            selection: None,
            ui: None,
        }
    }

    /// Opens a session on its latest finished Step, at the first change not reviewed.
    pub fn open(&mut self, session: Session) {
        self.session = session;
        self.selection = None;
        self.loaded = true;
        self.follow = false;
        self.earlier_open = false;
        self.last_mark.clear();
        self.search = None;
        self.start_looking();
        if !matches!(self.focus, Focus::Settings | Focus::Menu) {
            self.leave_panel();
        }
        let steps = &self.session.steps;
        let step = if steps.first().is_some_and(|s| s.kind == StepKind::Commit) {
            // Commits are read in the order they were made.
            (0..steps.len()).find(|s| self.session.left_in(*s) > 0).unwrap_or(0)
        } else {
            let finished = steps.iter().rposition(|s| !s.working && !s.files.is_empty());
            finished.unwrap_or(steps.len().saturating_sub(1))
        };
        self.cursor = self.first_left(step);
        self.show_start();
    }

    /// The same session, read again. The line being read stays on its row; only Follow moves the view.
    pub fn refresh(&mut self, session: Session) {
        if session.id != self.session.id || self.session.steps.is_empty() {
            return self.open(session);
        }
        let count = |s: &Session| s.steps.iter().flat_map(|s| &s.files).map(|f| f.changes.len().max(1)).sum::<usize>();
        let (before, after) = (count(&self.session), count(&session));
        let anchor = self.session.anchor(self.cursor);
        let (step, path) = match self.session.steps.get(self.cursor.step) {
            Some(step) => (step.id, step.files.get(self.cursor.file).map(|f| f.path.clone())),
            None => (0, None),
        };
        let chosen = crate::panel::items(self).get(self.panel_at).cloned();
        // What is being typed is newer than anything read.
        let writing = self.session.comments.remove(&self.cursor).filter(|_| self.focus == Focus::Writing);
        let marks = self.last_mark.iter().filter_map(|key| self.file_key(*key)).collect::<Vec<_>>();
        let old = std::mem::replace(&mut self.session, session);
        self.selection = self.keep_selection(&old);
        self.cursor = anchor.and_then(|a| self.session.find(&a)).unwrap_or_else(|| {
            let steps = &self.session.steps;
            let step = steps.iter().position(|s| s.id == step).unwrap_or(steps.len().saturating_sub(1));
            let files = steps.get(step).map(|s| s.files.as_slice()).unwrap_or_default();
            Place::start(step, files.iter().position(|f| Some(&f.path) == path.as_ref()).unwrap_or(0))
        });
        if let Some(comment) = writing {
            self.session.comments.insert(self.cursor, comment);
        }
        self.last_mark = marks.iter().filter_map(|key| self.find_key(key)).collect();
        // A Step without changes leaves when its turn ends.
        let over = old.steps.get(self.over_step).and_then(|o| self.session.steps.iter().position(|s| s.id == o.id));
        self.over_step = over.unwrap_or(self.over_step.min(self.session.steps.len().saturating_sub(1)));
        if self.session.steps.is_empty() && self.focus == Focus::Overview {
            // The last change was committed or undone: nothing is left to have an overview of.
            self.focus = Focus::Reader;
        }
        crate::panel::stay_on(self, chosen);
        self.find_fresh();
        if let Some(search) = self.search.take() {
            crate::search::look(self, search.words);
        }
        if after > before && self.working() && self.follow && self.focus == Focus::Reader {
            self.newest();
        }
        if !self.session.steps.last().is_some_and(|s| s.working) {
            self.follow = false;
        }
    }
    fn file_key(&self, (step, file): (usize, usize)) -> Option<(i64, String)> {
        let step = self.session.steps.get(step)?;
        Some((step.id, step.files.get(file)?.path.clone()))
    }
    fn find_key(&self, (id, path): &(i64, String)) -> Option<(usize, usize)> {
        let step = self.session.steps.iter().position(|s| s.id == *id)?;
        Some((step, self.session.steps[step].files.iter().position(|f| f.path == *path)?))
    }

    pub fn theme(&self) -> Theme {
        if let Some(own) = self.terminal.filter(|_| self.colour && self.config.is(Setting::Theme, "Your terminal")) {
            return own.theme();
        }
        let pick = self.config.get(Setting::Theme);
        let mine = self.mine.theme.filter(|_| pick == LOOKS.len() && self.colour);
        let dark = self.config.is(Setting::Ground, "dark");
        mine.unwrap_or_else(|| Theme::new(LOOKS[pick.min(LOOKS.len() - 1)], dark, self.colour))
    }
    /// The user's own theme and the terminal's colours decide the background themselves.
    pub fn theme_fixes_ground(&self) -> bool {
        self.config.is(Setting::Theme, "My theme") || self.config.is(Setting::Theme, "Your terminal")
    }
    pub fn geometry(&self) -> Geometry {
        geometry(&self.config, self.size)
    }
    pub fn only_left(&self) -> bool {
        self.config.is(Setting::Show, "only what is left")
    }
    /// Commits or uncommitted changes: no harness session is behind them.
    pub fn is_loose(&self) -> bool {
        self.session.harness.is_empty()
    }
    pub fn is_git(&self) -> bool {
        self.session.steps.first().is_some_and(|s| s.kind == StepKind::Uncommitted)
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
        let title = self.session.steps.get(self.cursor.step).map_or(0, |s| crate::text::width(&s.title));
        Page {
            session: &self.session,
            scope: self.scope(),
            width: g.reader.width as usize,
            margin: g.margin.is_some(),
            split: g.split,
            roomy: self.config.is(Setting::Spacing, "roomy"),
            wrap: self.config.is(Setting::LongLines, "wrap"),
            title: title.saturating_add(56) > self.size.0,
            writing: (self.focus == Focus::Writing).then(|| (self.cursor, self.box_rows())),
        }
    }

    pub fn first_left(&self, step: usize) -> Place {
        let count = self.session.steps.get(step).map_or(0, |s| s.files.len());
        let file = (0..count).find(|f| !self.session.is_reviewed(step, *f)).unwrap_or(0);
        Place::start(step, file)
    }

    /// Saves something, and says so if it could not be saved.
    pub fn save(&mut self, work: impl FnOnce(&mut Project, &str) -> buildframe_core::Result<()>) {
        self.saves += 1;
        if let Some(project) = &mut self.project
            && let Err(why) = work(project, &self.session.id)
        {
            self.notice = Some(why.to_string());
        }
    }

    fn set_mark(&mut self, key: (usize, usize), reviewed: bool) {
        self.session.marks.insert(key, if reviewed { Mark::Reviewed } else { Mark::Open });
        let step = &self.session.steps[key.0];
        let (id, file) = (step.id, step.files[key.1].clone());
        self.save(|project, session| project.set_reviewed(session, id, &file, reviewed));
    }

    /// Marks these files, or unmarks them when all of them already were.
    pub fn mark_files(&mut self, step: usize, list: &[usize]) {
        let all = list.iter().all(|f| self.session.is_reviewed(step, *f));
        let turned: Vec<_> =
            list.iter().map(|f| (step, *f)).filter(|k| all || !self.session.is_reviewed(k.0, k.1)).collect();
        for key in &turned {
            self.set_mark(*key, !all);
        }
        self.last_mark = if all { vec![] } else { turned };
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
        if was && matches!(self.scope(), Scope::Left(_)) {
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
            self.set_mark(*key, false);
        }
        self.go(Place::start(first.0, first.1));
        self.notice = Some(format!("{} not reviewed any more.", files(marks.len())));
    }

    /// The sessions that can take a message now.
    pub fn targets(&self) -> Vec<&SessionInfo> {
        self.sessions.iter().filter(|s| s.open).collect()
    }

    pub fn send(&mut self) {
        if self.session.unsent() == 0 {
            self.notice = Some("There is nothing to send. Press c on a line to comment.".into());
        } else if !self.is_loose() {
            if self.session.open {
                self.send_to(&self.session.id.clone());
            } else {
                self.notice = Some("The session is closed. Your comments are kept here, not sent.".into());
            }
        } else {
            match self.targets()[..] {
                [] => {
                    let text = "No session is open in this repository. Your comments are kept here, not sent.";
                    self.notice = Some(text.into());
                }
                [only] => self.send_to(&only.id.clone()),
                _ => {
                    self.focus = Focus::Menu;
                    self.picking = Picking::Target;
                    self.query.clear();
                    self.menu_at = 0;
                }
            }
        }
    }

    pub fn send_to(&mut self, target: &str) {
        let from = self.session.clone();
        let count = from.unsent();
        self.notice = Some(if count == 1 { "Sent.".into() } else { format!("Sent {count} comments together.") });
        for comment in self.session.comments.values_mut().filter(|c| c.state == CommentState::NotSent) {
            comment.state = CommentState::Waiting;
        }
        self.save(|project, _| project.send(&from, target).map(|_| ()));
    }

    pub fn working(&self) -> bool {
        self.session.steps.last().is_some_and(|s| s.working)
    }
    pub fn toggle_follow(&mut self) {
        self.follow = !self.follow && self.working();
        if self.follow {
            self.newest();
        } else {
            self.notice = Some(if self.working() { "Follow is off." } else { "The agent is not working now." }.into());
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

    pub fn keep_settings(&mut self) {
        self.settle();
        if self.project.is_some()
            && let Err(why) = save_settings(&self.config)
        {
            self.notice = Some(format!("Your settings could not be saved: {why}"));
        }
        if self.config.is(Setting::Theme, "My theme") {
            self.notice = self.mine.start();
        }
    }

    pub fn open_editor(&mut self) {
        let line = self.session.line(self.cursor).map_or(1, |l| l.number.max(1));
        let file = self.session.steps.get(self.cursor.step).and_then(|s| s.files.get(self.cursor.file));
        self.ask = file.map(|f| Ask::Edit { path: f.path.clone(), line });
    }
}
