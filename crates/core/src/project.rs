//! One repository, as the app reads it.

use crate::diff;
use crate::git::{self, Camera};
use crate::recent::Recent;
use crate::record::ALIVE_FOR;
use crate::store::{self, now};
use crate::{Author, FileChange, Mark, Result, Session, Step, StepKind};
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A session stops being alive when its bridge stops beating, which writes nothing: so it is asked about.
const ALIVE_CHECK: Duration = Duration::from_secs(1);

/// What a window last read, to tell when to read again.
struct Seen {
    data_version: i64,
    changes: i64,
    alive: Vec<String>,
    at: Instant,
}

pub struct Project {
    pub(crate) db: Connection,
    pub(crate) camera: Camera,
    root: PathBuf,
    seen: Option<Seen>,
    diffs: Recent<(String, String), Rc<Vec<FileChange>>>,
    pub(crate) texts: Recent<(String, String), Option<Rc<str>>>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct SessionInfo {
    pub id: String,
    pub harness: String,
    /// The first message, to tell sessions apart.
    pub title: String,
    pub last: i64,
    pub open: bool,
    /// Kept whatever its age.
    pub pinned: bool,
    pub steps: usize,
}

/// The session that stands for what Git has not committed.
const UNCOMMITTED: &str = "uncommitted";

impl Project {
    pub fn open(folder: &Path, home: &Path) -> Result<Project> {
        let root = git::root(folder)?;
        let db = store::open(home)?;
        let camera = Camera::new(&root, home)?;
        Ok(Project { db, camera, root, seen: None, diffs: Recent::default(), texts: Recent::default() })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// True when what a window shows may have changed since the last time this was asked: what was
    /// recorded, or which sessions are alive. A bridge's heartbeat alone is neither. Cheap enough to
    /// ask many times a second.
    pub fn changed(&mut self) -> bool {
        let data_version = self.db.query_row("pragma data_version", [], |r| r.get(0)).unwrap_or(-1);
        if let Some(seen) = &self.seen
            && seen.data_version == data_version
            && seen.at.elapsed() < ALIVE_CHECK
        {
            return false;
        }
        let changes = self.db.query_row("select count from changes", [], |r| r.get(0)).unwrap_or(-1);
        let alive = self.alive().unwrap_or_default();
        let same = self.seen.as_ref().is_some_and(|s| s.changes == changes && s.alive == alive);
        self.seen = Some(Seen { data_version, changes, alive, at: Instant::now() });
        !same
    }

    /// The sessions of this repository whose bridge was heard from lately.
    fn alive(&self) -> Result<Vec<String>> {
        let sql = "select id from sessions where root = ?1 and open = 1 and seen > ?2 order by id";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map(rusqlite::params![self.root.to_string_lossy(), now() - ALIVE_FOR], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The recorded sessions of this repository, the latest first.
    pub fn sessions(&self) -> Result<Vec<SessionInfo>> {
        let sql =
            "select id, harness, last, open, seen, pinned, (select count(*) from steps where session = sessions.id),
                   (select title from steps where session = sessions.id and kind = 'message' order by id limit 1)
                   from sessions where root = ?1 order by last desc";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([self.root.to_string_lossy()], |r| {
            let alive = now() - r.get::<_, i64>(4)? < ALIVE_FOR;
            Ok(SessionInfo {
                id: r.get(0)?,
                harness: r.get(1)?,
                last: r.get(2)?,
                open: r.get::<_, bool>(3)? && alive,
                title: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                pinned: r.get(5)?,
                steps: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn is_open(&self, session: &str) -> bool {
        let seen: rusqlite::Result<Option<i64>> = self
            .db
            .query_row("select seen from sessions where id = ?1 and open = 1", [session], |r| r.get(0))
            .optional();
        seen.ok().flatten().is_some_and(|seen| now() - seen < ALIVE_FOR)
    }

    /// A session is read again: what the last reading did not use leaves the caches.
    pub(crate) fn reading(&mut self) {
        self.diffs.turn();
        self.texts.turn();
    }

    pub(crate) fn diff(&mut self, before: &str, after: &str) -> Result<Rc<Vec<FileChange>>> {
        if before == after {
            return Ok(Rc::new(vec![]));
        }
        let key = (before.to_string(), after.to_string());
        if let Some(known) = self.diffs.get(&key) {
            return Ok(known);
        }
        let files = Rc::new(diff::parse(&self.camera.diff(before, after)?));
        self.diffs.insert(key, files.clone());
        Ok(files)
    }

    fn credits(&self, step: i64) -> Result<HashMap<String, Author>> {
        let mut query = self.db.prepare_cached("select path, who, detail from credits where step = ?1")?;
        let rows = query.query_map([step], |r| {
            let author = match r.get::<_, String>(1)?.as_str() {
                "agent" => Author::Agent,
                "shell" => Author::Shell(r.get(2)?),
                "you" => Author::You,
                "shared" => Author::Shared,
                _ => Author::Unknown,
            };
            Ok((r.get(0)?, author))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A recorded session with its Steps, comments and marks.
    pub fn session(&mut self, id: &str) -> Result<Session> {
        self.reading();
        let harness =
            self.db.query_row("select harness, tree from sessions where id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)));
        let (harness, latest): (String, String) = harness?;
        let cleared = self
            .db
            .query_row("select count(*) from steps where session = ?1 and cleared = 1", [id], |r| r.get::<_, i64>(0))?
            as usize;
        type Found = (i64, String, String, i64, Option<i64>, String, String, Option<String>);
        let found: Vec<Found> = {
            let sql = "select steps.id, kind, title, started, ended, before, after, answer
                       from steps left join messages on messages.id = steps.message
                       where steps.session = ?1 and cleared = 0 order by steps.id";
            let mut query = self.db.prepare(sql)?;
            let row = |r: &rusqlite::Row| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
            };
            query.query_map([id], row)?.collect::<rusqlite::Result<_>>()?
        };
        let open = self.is_open(id);
        let mut steps = Vec::new();
        for (step, kind, title, started, ended, before, after, answer) in found {
            let mut files = (*self.diff(&before, &after)?).clone();
            let credits = self.credits(step)?;
            for file in &mut files {
                file.author = credits.get(&file.path).cloned().unwrap_or(Author::Unknown);
            }
            let kind = match kind.as_str() {
                "here" => StepKind::FromHere,
                "yours" => StepKind::Yours,
                "outside" => StepKind::Outside,
                _ => StepKind::Message,
            };
            let working = ended.is_none() && open;
            // A message typed in the harness that changed no code is only conversation.
            if files.is_empty() && !working && kind != StepKind::FromHere {
                continue;
            }
            steps.push(Step { id: step, kind, title, started, files, answer, working, commit: None });
        }
        self.finish(Session { id: id.into(), harness, steps, open, cleared, ..Default::default() }, Some(&latest))
    }

    /// What Git has not committed, as one Step.
    pub fn uncommitted(&mut self) -> Result<Session> {
        self.reading();
        let (before, after) = (self.camera.committed()?, self.camera.picture()?);
        let mut files = (*self.diff(&before, &after)?).clone();
        for file in &mut files {
            file.author = Author::Agent;
        }
        let step = Step {
            id: 0,
            kind: StepKind::Uncommitted,
            title: "Changes not committed yet".into(),
            started: 0,
            files,
            answer: None,
            working: false,
            commit: None,
        };
        let steps = if step.files.is_empty() { vec![] } else { vec![step] };
        let id = format!("{UNCOMMITTED}:{}", self.root.display());
        self.finish(Session { id, steps, ..Default::default() }, Some(&after))
    }

    /// Adds what the person wrote. `latest` is the newest picture, to notice code that changed since;
    /// a commit never changes.
    pub(crate) fn finish(&mut self, mut session: Session, latest: Option<&str>) -> Result<Session> {
        let marks: Vec<(i64, String, String)> = {
            let mut query = self.db.prepare_cached("select step, path, content from reviewed where session = ?1")?;
            let rows = query.query_map([&session.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let marks: HashMap<(i64, &str), &str> = marks.iter().map(|(s, p, c)| ((*s, p.as_str()), c.as_str())).collect();
        for (at, step) in session.steps.iter().enumerate() {
            for (file, f) in step.files.iter().enumerate() {
                if let Some(content) = marks.get(&(step.id, f.path.as_str())) {
                    let same = *content == f.content;
                    session.marks.insert((at, file), if same { Mark::Reviewed } else { Mark::Reopened });
                }
            }
        }
        self.read_comments(&mut session, latest)?;
        Ok(session)
    }
}
