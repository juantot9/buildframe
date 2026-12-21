//! Made-up session data, shaped like the real thing.

use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub kind: LineKind,
    pub number: usize,
    /// Its number before the Step. The same as `number` for a removed line.
    pub old: usize,
    pub text: String,
    /// Characters that changed, when this line replaces another one.
    pub changed: Option<(usize, usize)>,
}

#[derive(Clone, Debug)]
pub struct Change {
    pub label: String,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Author {
    Agent,
    Shell(String),
    You,
    Unknown,
}

impl Author {
    /// Only said when it is not simply the agent.
    pub fn words(&self) -> Option<String> {
        match self {
            Author::Agent => None,
            Author::Shell(command) => Some(format!("by a shell command: {command}")),
            Author::You => Some("by you".into()),
            Author::Unknown => Some("unknown author".into()),
        }
    }
    pub fn short(&self) -> &'static str {
        match self {
            Author::Agent => "agent",
            Author::Shell(_) => "shell",
            Author::You => "you",
            Author::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileChange {
    pub path: String,
    pub status: String,
    pub renamed_from: Option<String>,
    pub author: Author,
    pub changes: Vec<Change>,
}

impl FileChange {
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
    /// The last two folders: enough to tell files apart without a long path.
    pub fn folder(&self) -> String {
        let parts: Vec<&str> = self.path.split('/').collect();
        let dirs = &parts[..parts.len() - 1];
        if dirs.is_empty() { "top folder".into() } else { dirs[dirs.len().saturating_sub(2)..].join("/") }
    }
    pub fn size_words(&self) -> String {
        let (added, removed) = self.size();
        if self.changes.is_empty() { self.status.clone() } else { format!("+{added} −{removed}") }
    }
    pub fn size(&self) -> (usize, usize) {
        let count = |kind| self.changes.iter().flat_map(|c| &c.lines).filter(|l| l.kind == kind).count();
        (count(LineKind::Added), count(LineKind::Removed))
    }
}

#[derive(Clone, Debug)]
pub struct Step {
    pub title: String,
    pub time: String,
    pub files: Vec<FileChange>,
    /// Only a message sent from BuildFrame has its answer here.
    pub answer: Option<String>,
    pub working: bool,
}

/// Above this many files a Step is shown by folder.
pub const MANY: usize = 12;

impl Step {
    pub fn by_folder(&self) -> bool {
        self.files.len() > MANY
    }
    pub fn folders(&self) -> Vec<(String, Vec<usize>)> {
        let mut out: Vec<(String, Vec<usize>)> = Vec::new();
        for (file, f) in self.files.iter().enumerate() {
            let name = f.folder();
            match out.iter_mut().find(|(n, _)| *n == name) {
                Some((_, files)) => files.push(file),
                None => out.push((name, vec![file])),
            }
        }
        out
    }
    pub fn size(&self) -> (usize, usize) {
        self.files.iter().map(FileChange::size).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    }
}

/// One line of one change: the only thing a cursor or comment points at.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct Place {
    pub step: usize,
    pub file: usize,
    pub change: usize,
    pub line: usize,
}

impl Place {
    pub fn start(step: usize, file: usize) -> Self {
        Place { step, file, change: 0, line: 0 }
    }
    pub fn same_change(&self, other: &Place) -> bool {
        (self.step, self.file, self.change) == (other.step, other.file, other.change)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommentState {
    NotSent,
    Waiting,
    Working,
    Done,
    Failed,
    Unknown,
}

impl CommentState {
    pub fn words(self) -> &'static str {
        match self {
            CommentState::NotSent => "not sent",
            CommentState::Waiting => "waiting",
            CommentState::Working => "working",
            CommentState::Done => "done",
            CommentState::Failed => "failed",
            CommentState::Unknown => "unknown outcome",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            CommentState::NotSent => "○",
            CommentState::Waiting => "◌",
            CommentState::Working => "◐",
            CommentState::Done => "✓",
            CommentState::Failed => "✗",
            CommentState::Unknown => "?",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Comment {
    pub text: String,
    pub state: CommentState,
    pub answer: Option<String>,
    /// The code it was written on, once that code has changed.
    pub original: Option<String>,
}

#[derive(Default)]
pub struct Session {
    pub steps: Vec<Step>,
    pub comments: HashMap<Place, Comment>,
    pub reviewed: HashSet<(usize, usize)>,
    /// Reviewed once, then changed again.
    pub reopened: HashSet<(usize, usize)>,
    pub closed: bool,
}

impl Session {
    pub fn is_reviewed(&self, step: usize, file: usize) -> bool {
        self.reviewed.contains(&(step, file))
    }
    pub fn left_in(&self, step: usize) -> usize {
        self.steps.get(step).map_or(0, |s| (0..s.files.len()).filter(|f| !self.is_reviewed(step, *f)).count())
    }
    pub fn unsent(&self) -> usize {
        self.comments.values().filter(|c| c.state == CommentState::NotSent).count()
    }
    /// The change after (or before) this one, across files and Steps.
    pub fn neighbour(&self, from: Place, forward: bool, only_left: bool) -> Option<Place> {
        let all = self.steps.iter().enumerate().flat_map(|(step, s)| {
            s.files.iter().enumerate().flat_map(move |(file, f)| {
                (0..f.changes.len().max(1)).map(move |change| Place { step, file, change, line: 0 })
            })
        });
        let here = Place { line: 0, ..from };
        let wanted = |p: &Place| !only_left || !self.is_reviewed(p.step, p.file);
        if forward {
            all.filter(wanted).find(|p| *p > here)
        } else {
            all.filter(wanted).take_while(|p| *p < here).last()
        }
    }
}
