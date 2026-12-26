//! What the app shows. The words are the ones in GLOSSARY.md.

use crate::Commit;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

/// What a tab looks like on screen.
pub const TAB: &str = "    ";

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub kind: LineKind,
    /// Its number in the file it belongs to: the old one when removed, else the new one.
    pub number: usize,
    /// Its number before the Step.
    pub old: usize,
    /// As it is shown: a tab is four spaces.
    pub text: String,
    /// The characters of `text` where a tab was.
    pub tabs: Vec<usize>,
    /// Characters that changed, when this line replaces another one.
    pub changed: Option<(usize, usize)>,
}

impl Line {
    /// These characters of `text` as the file has them, with its tabs.
    pub fn source(&self, from: usize, to: usize) -> String {
        let mut out = String::new();
        let mut skip = 0;
        for (at, c) in self.text.chars().enumerate().take(to).skip(from) {
            if at < skip {
                continue;
            }
            if self.tabs.contains(&at) && to >= at + TAB.len() {
                skip = at + TAB.len();
                out.push('\t');
            } else {
                out.push(c);
            }
        }
        out
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Change {
    pub label: String,
    pub lines: Vec<Line>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Author {
    Agent,
    /// It changed while this command ran.
    Shell(String),
    You,
    /// Another recorded Session edited the same file at the same time.
    Shared,
    Unknown,
}

impl Author {
    /// Only said when it is not simply the agent.
    pub fn words(&self) -> Option<String> {
        match self {
            Author::Agent => None,
            Author::Shell(command) => Some(format!("during a shell command: {command}")),
            Author::You => Some("by you".into()),
            Author::Shared => Some("shared with another session".into()),
            Author::Unknown => Some("unknown author".into()),
        }
    }
    pub fn short(&self) -> &'static str {
        match self {
            Author::Agent => "agent",
            Author::Shell(_) => "shell",
            Author::You => "you",
            Author::Shared => "shared",
            Author::Unknown => "unknown",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct FileChange {
    pub path: String,
    /// "added", "deleted", "renamed", "binary", "mode" or "modified".
    pub status: &'static str,
    pub renamed_from: Option<String>,
    pub author: Author,
    /// Both versions of the file, as Git names them.
    pub content: String,
    pub changes: Vec<Change>,
}

impl FileChange {
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
    pub fn folder(&self) -> String {
        self.path.rsplit_once('/').map_or("top folder", |(folder, _)| folder).into()
    }
    pub fn size(&self) -> (usize, usize) {
        let count = |kind| self.changes.iter().flat_map(|c| &c.lines).filter(|l| l.kind == kind).count();
        (count(LineKind::Added), count(LineKind::Removed))
    }
    pub fn size_words(&self) -> String {
        let (added, removed) = self.size();
        if self.changes.is_empty() { self.status.into() } else { format!("+{added} −{removed}") }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepKind {
    /// The changes after one message typed in the harness.
    Message,
    /// The same, for a message sent from BuildFrame.
    FromHere,
    Yours,
    Outside,
    /// What Git has not committed, with no session behind it.
    Uncommitted,
    /// One commit, read as a Step.
    Commit,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    pub id: i64,
    pub kind: StepKind,
    pub title: String,
    /// When it started, in milliseconds since 1970.
    pub started: i64,
    pub files: Vec<FileChange>,
    /// Only a message sent from BuildFrame has its answer here.
    pub answer: Option<String>,
    pub working: bool,
    pub commit: Option<Commit>,
}

/// Above this many files a Step is shown by folder.
pub const MANY: usize = 12;

impl Step {
    pub fn size(&self) -> (usize, usize) {
        self.files.iter().map(FileChange::size).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    }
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
}

/// One line of one change: the only thing a cursor or comment points at on screen.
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

/// A place that means the same after the session is read again.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Anchor {
    pub step: i64,
    pub path: String,
    pub old_side: bool,
    pub line: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommentState {
    NotSent,
    Waiting,
    Working,
    Done,
    Stopped,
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
            CommentState::Stopped => "stopped",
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
            CommentState::Stopped => "■",
            CommentState::Failed => "✗",
            CommentState::Unknown => "?",
        }
    }
    pub(crate) fn from_word(word: &str) -> Self {
        match word {
            "waiting" => CommentState::Waiting,
            "handed" | "working" => CommentState::Working,
            "done" => CommentState::Done,
            "stopped" => CommentState::Stopped,
            "failed" => CommentState::Failed,
            _ => CommentState::Unknown,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Comment {
    pub text: String,
    pub state: CommentState,
    pub answer: Option<String>,
    /// The code it was written on, once that code has changed.
    pub original: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mark {
    #[default]
    Open,
    Reviewed,
    /// Reviewed once, then changed again.
    Reopened,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Session {
    pub id: String,
    pub harness: String,
    pub steps: Vec<Step>,
    pub comments: HashMap<Place, Comment>,
    pub marks: HashMap<(usize, usize), Mark>,
    /// The harness session is running and can take a message.
    pub open: bool,
}

impl Session {
    pub fn mark(&self, step: usize, file: usize) -> Mark {
        self.marks.get(&(step, file)).copied().unwrap_or_default()
    }
    pub fn is_reviewed(&self, step: usize, file: usize) -> bool {
        self.mark(step, file) == Mark::Reviewed
    }
    pub fn left_in(&self, step: usize) -> usize {
        self.steps.get(step).map_or(0, |s| (0..s.files.len()).filter(|f| !self.is_reviewed(step, *f)).count())
    }
    pub fn unsent(&self) -> usize {
        self.comments.values().filter(|c| c.state == CommentState::NotSent).count()
    }

    pub fn line(&self, place: Place) -> Option<&Line> {
        self.steps.get(place.step)?.files.get(place.file)?.changes.get(place.change)?.lines.get(place.line)
    }
    pub fn anchor(&self, place: Place) -> Option<Anchor> {
        let step = self.steps.get(place.step)?;
        let line = self.line(place)?;
        let path = step.files[place.file].path.clone();
        Some(Anchor { step: step.id, path, old_side: line.kind == LineKind::Removed, line: line.number })
    }
    /// The same line, or the nearest one still shown in that file.
    pub fn find(&self, anchor: &Anchor) -> Option<Place> {
        let step = self.steps.iter().position(|s| s.id == anchor.step)?;
        let file = self.steps[step].files.iter().position(|f| f.path == anchor.path)?;
        let changes = self.steps[step].files[file].changes.iter().enumerate();
        let lines = changes.flat_map(|(change, c)| c.lines.iter().enumerate().map(move |(line, l)| (change, line, l)));
        let same_side = lines.filter(|(.., l)| (l.kind == LineKind::Removed) == anchor.old_side);
        let near = same_side.min_by_key(|(.., l)| l.number.abs_diff(anchor.line));
        Some(near.map_or(Place::start(step, file), |(change, line, _)| Place { step, file, change, line }))
    }

    /// The change after (or before) this one, across files and Steps.
    pub fn neighbour(&self, from: Place, forward: bool, only_left: bool) -> Option<Place> {
        let mut all = self.steps.iter().enumerate().flat_map(|(step, s)| {
            s.files.iter().enumerate().flat_map(move |(file, f)| {
                (0..f.changes.len().max(1)).map(move |change| Place { step, file, change, line: 0 })
            })
        });
        let here = Place { line: 0, ..from };
        let wanted = |p: &Place| !only_left || !self.is_reviewed(p.step, p.file);
        if forward { all.find(|p| *p > here && wanted(p)) } else { all.take_while(|p| *p < here).filter(wanted).last() }
    }
}
