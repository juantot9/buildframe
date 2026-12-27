//! Turns what an adapter reports into Steps, and decides what became of a message.

use crate::git::{self, Camera};
use crate::store::{self, now};
use crate::{Error, Result, compose};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashSet;
use std::path::Path;

mod turn_picture;

/// How long an unclear outcome waits for the harness to show what it did with typed text.
const UNCLEAR_FOR: i64 = 3_000;
/// A bridge not heard from for this long is gone.
pub const ALIVE_FOR: i64 = 6_000;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ended {
    Answered,
    Stopped,
    Failed,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Handover {
    pub id: i64,
    pub text: String,
}

struct Ours {
    id: i64,
    running: bool,
}

struct Unclear {
    id: i64,
    typed: String,
    since: i64,
}

pub struct Recorder {
    db: Connection,
    camera: Camera,
    root: String,
    session: String,
    /// The last picture, and when it was taken.
    tree: String,
    pictured: i64,
    /// A missed picture left a gap, so the next one cannot say who did what.
    uncertain: bool,
    step: Option<i64>,
    edited: HashSet<String>,
    command: Option<String>,
    ours: Option<Ours>,
    unclear: Option<Unclear>,
    /// Text the person typed while our message ran.
    typed: Option<String>,
}

impl Recorder {
    /// Starts recording a harness session, or goes on with one recorded before.
    pub fn open(home: &Path, session: &str, harness: &str, folder: &Path) -> Result<(Recorder, bool)> {
        let root = git::root(folder)?;
        let db = store::open(home)?;
        let camera = Camera::new(&root, home)?;
        let tree = camera.picture()?;
        let root = root.to_string_lossy().into_owned();
        let known: Option<(String, String)> = db
            .query_row("select root, tree from sessions where id = ?1", [session], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let at = now();
        let mut recorder = Recorder {
            db,
            camera,
            root,
            session: session.into(),
            tree: tree.clone(),
            pictured: at,
            uncertain: false,
            step: None,
            edited: HashSet::new(),
            command: None,
            ours: None,
            unclear: None,
            typed: None,
        };
        match &known {
            None => {
                let sql = "insert into sessions(id, harness, root, created, last, seen, open, tree) values(?1, ?2, ?3, ?4, ?4, ?4, 1, ?5)";
                recorder.db.execute(sql, params![session, harness, recorder.root, at, tree])?;
            }
            Some((root, _)) if *root != recorder.root => {
                return Err(Error::Git("this session was recorded in another repository".into()));
            }
            Some((_, before)) => {
                recorder.settle_the_past()?;
                recorder.tree = before.clone();
                recorder.between(&tree, "outside", "Outside this session")?;
                recorder.keep(&tree)?;
                recorder.db.execute(
                    "update sessions set open = 1, seen = ?2, last = ?2 where id = ?1",
                    params![session, at],
                )?;
            }
        }
        Ok((recorder, known.is_some()))
    }

    /// Whatever the last bridge left unfinished has an outcome nobody saw.
    fn settle_the_past(&self) -> Result<()> {
        let mine = [&self.session];
        self.db.execute(
            "update messages set state = 'unknown' where session = ?1 and state in ('handed', 'working')",
            mine,
        )?;
        self.take_back()?;
        self.db.execute("update steps set ended = started where session = ?1 and ended is null", mine)?;
        Ok(())
    }

    /// Messages never handed over become unsent comments again. The person decides, not a reconnection.
    fn take_back(&self) -> Result<()> {
        let mine = [&self.session];
        let waiting = "(select id from messages where session = ?1 and state = 'waiting')";
        self.db.execute(&format!("update comments set message = null where message in {waiting}"), mine)?;
        self.db.execute("delete from messages where session = ?1 and state = 'waiting'", mine)?;
        Ok(())
    }

    fn keep(&mut self, tree: &str) -> Result<()> {
        self.tree = tree.into();
        self.pictured = now();
        self.db.execute(
            "update sessions set tree = ?2, last = ?3 where id = ?1",
            params![self.session, tree, self.pictured],
        )?;
        if let Some(step) = self.step {
            self.db.execute("update steps set after = ?2 where id = ?1", params![step, tree])?;
        }
        Ok(())
    }

    /// Did another recorded session in this repository touch the file since our last picture?
    fn shared(&self, path: &str) -> Result<bool> {
        let sql = "select 1 from credits join sessions on sessions.id = credits.session
                   where credits.path = ?1 and credits.at >= ?2 and credits.session <> ?3 and sessions.root = ?4
                   and credits.who in ('agent', 'shell', 'shared') limit 1";
        Ok(self
            .db
            .query_row(sql, params![path, self.pictured, self.session, self.root], |_| Ok(()))
            .optional()?
            .is_some())
    }

    fn new_step(&self, kind: &str, title: &str, after: &str, message: Option<i64>) -> Result<i64> {
        let sql = "insert into steps(session, kind, title, started, before, after, message) values(?1, ?2, ?3, ?4, ?5, ?6, ?7)";
        self.db.execute(sql, params![self.session, kind, title, now(), self.tree, after, message])?;
        Ok(self.db.last_insert_rowid())
    }

    /// Changes made while no turn ran.
    fn between(&mut self, tree: &str, kind: &str, title: &str) -> Result<()> {
        let mut paths = Vec::new();
        for path in self.camera.changed(&self.tree, tree)? {
            let shared = self.shared(&path)?;
            paths.push((path, shared));
        }
        // All of it belongs to another session, where it is already a Step.
        if paths.iter().all(|(_, shared)| *shared) {
            return Ok(());
        }
        let step = self.new_step(kind, title, tree, None)?;
        self.db.execute("update steps set ended = started where id = ?1", [step])?;
        let alone = if kind == "yours" { "you" } else { "unknown" };
        for (path, shared) in paths {
            self.credit(step, &path, if shared { "shared" } else { alone }, "")?;
        }
        Ok(())
    }

    /// A file changed twice in a Step keeps the less certain author.
    fn credit(&self, step: i64, path: &str, who: &str, detail: &str) -> Result<()> {
        let rank = |who: &str| ["agent", "shell", "shared", "unknown"].iter().position(|w| *w == who).unwrap_or(0);
        let known: Option<String> = self
            .db
            .query_row("select who from credits where step = ?1 and path = ?2", params![step, path], |r| r.get(0))
            .optional()?;
        if known.is_some_and(|known| rank(&known) > rank(who)) {
            return Ok(());
        }
        let sql = "insert or replace into credits(step, session, at, path, who, detail) values(?1, ?2, ?3, ?4, ?5, ?6)";
        self.db.execute(sql, params![step, self.session, now(), path, who, detail])?;
        Ok(())
    }

    /// Takes a picture and credits what is new in it.
    fn look(&mut self, command: Option<&str>) -> Result<()> {
        let result = self.camera.picture().and_then(|tree| self.record_picture(&tree, command));
        if matches!(result, Err(Error::Git(_))) {
            self.uncertain = true;
        }
        result
    }

    fn record_picture(&mut self, tree: &str, command: Option<&str>) -> Result<()> {
        if let Some(step) = self.step {
            for path in self.camera.changed(&self.tree, tree)? {
                // Before crediting the agent, rule out a gap and changes from another session.
                if self.uncertain {
                    self.credit(step, &path, "unknown", "")?;
                } else if self.shared(&path)? {
                    self.credit(step, &path, "shared", "")?;
                } else if self.edited.contains(&path) && command.is_none() {
                    self.credit(step, &path, "agent", "")?;
                } else if let Some(command) = command {
                    self.credit(step, &path, "shell", command)?;
                } else {
                    self.credit(step, &path, "unknown", "")?;
                }
            }
        }
        self.edited.clear();
        self.keep(tree)?;
        self.uncertain = false;
        Ok(())
    }

    fn start_step(&mut self, text: &str, ours: bool) -> Result<()> {
        if let Some(unclear) = self.unclear.take() {
            // The typed text got its own turn, so it never joined ours.
            let state = if unclear.typed.trim() == text.trim() { "done" } else { "unknown" };
            self.settle(unclear.id, state)?;
        }
        let mut message = None;
        let mut title = text.trim().to_string();
        if let Some(own) = self.ours.as_mut().filter(|_| ours) {
            own.running = true;
            message = Some(own.id);
            let mut query = self.db.prepare("select body from comments where message = ?1 order by id")?;
            let texts: Vec<String> = query.query_map([own.id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            if !texts.is_empty() {
                title = compose::title(&texts);
            }
            self.db.execute("update messages set state = 'working' where id = ?1", [own.id])?;
        }
        self.typed = None;
        self.edited.clear();
        let kind = if message.is_some() { "here" } else { "message" };
        self.step = Some(self.new_step(kind, &title, &self.tree, message)?);
        Ok(())
    }

    /// The agent's own edit tool wrote this file.
    pub fn edited(&mut self, path: &str) -> Result<()> {
        self.edited_together(&[path])
    }

    /// The same for edits that run at once. One picture can hold them all, so all are named before it is taken.
    pub fn edited_together(&mut self, paths: &[&str]) -> Result<()> {
        for path in paths {
            self.edited.insert(self.inside(path));
        }
        self.look(None)
    }

    /// The path as Git names it, whatever spelling the harness used.
    fn inside(&self, path: &str) -> String {
        let path = path.replace('\\', "/");
        let full = std::fs::canonicalize(&path).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or(path.clone());
        let full = full.trim_start_matches("//?/");
        let root = std::fs::canonicalize(&self.root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or(self.root.clone());
        let root = root.trim_start_matches("//?/");
        let strip =
            |whole: &str, root: &str| whole.strip_prefix(root).and_then(|p| p.strip_prefix('/')).map(String::from);
        strip(full, root).or_else(|| strip(&path, &self.root)).unwrap_or(path)
    }

    /// Call before a shell command runs, and wait for it: what changes next is credited to the command.
    pub fn shell_starting(&mut self, command: &str) -> Result<()> {
        self.look(None)?;
        self.command = Some(command.lines().next().unwrap_or("").chars().take(200).collect());
        Ok(())
    }

    pub fn shell_ended(&mut self) -> Result<()> {
        let command = self.command.take();
        self.look(command.as_deref())
    }

    /// The person typed this while a turn was running.
    pub fn typed(&mut self, text: &str) {
        if self.ours.as_ref().is_some_and(|o| o.running) {
            self.typed = Some(text.into());
        }
    }

    pub fn turn_ended(&mut self, how: Ended, answer: Option<&str>) -> Result<()> {
        let picture = self.look(None);
        // Missing the picture must not leave the turn running or lose a Message's answer.
        if let Some(step) = self.step.take() {
            self.db.execute("update steps set ended = ?2 where id = ?1", params![step, now()])?;
        }
        self.command = None;
        let Some(own) = self.ours.take_if(|o| o.running) else {
            return picture;
        };
        self.db.execute("update messages set answer = ?2 where id = ?1", params![own.id, answer])?;
        match (self.typed.take(), how) {
            (Some(typed), Ended::Answered) => self.unclear = Some(Unclear { id: own.id, typed, since: now() }),
            (_, Ended::Answered) => self.settle(own.id, "done")?,
            (_, Ended::Stopped) => self.settle(own.id, "stopped")?,
            (_, Ended::Failed) => self.settle(own.id, "failed")?,
        }
        picture
    }

    fn settle(&self, message: i64, state: &str) -> Result<()> {
        self.db.execute("update messages set state = ?2 where id = ?1", params![message, state])?;
        Ok(())
    }

    /// The harness did not take the message.
    pub fn refused(&mut self) -> Result<()> {
        match self.ours.take_if(|o| !o.running) {
            Some(own) => self.settle(own.id, "failed"),
            None => Ok(()),
        }
    }

    /// The next message to submit, when the session is free. It is recorded as handed over
    /// before it is returned, so a crash can leave it unknown but never send it twice.
    pub fn next_message(&mut self) -> Result<Option<Handover>> {
        if let Some(unclear) = self.unclear.take_if(|u| now() - u.since > UNCLEAR_FOR) {
            self.settle(unclear.id, "unknown")?;
        }
        if self.step.is_some() || self.ours.is_some() || self.unclear.is_some() {
            return Ok(None);
        }
        let sql = "select id, body from messages where session = ?1 and state = 'waiting' order by id limit 1";
        let found =
            self.db.query_row(sql, [&self.session], |r| Ok(Handover { id: r.get(0)?, text: r.get(1)? })).optional()?;
        if let Some(message) = &found {
            self.settle(message.id, "handed")?;
            self.ours = Some(Ours { id: message.id, running: false });
        }
        Ok(found)
    }

    /// Changes when another process wrote. Cheap enough to ask many times a second.
    pub fn version(&self) -> Result<i64> {
        Ok(self.db.query_row("pragma data_version", [], |r| r.get(0))?)
    }

    /// Says the session is still here.
    pub fn beat(&self) -> Result<()> {
        self.db.execute("update sessions set seen = ?2 where id = ?1", params![self.session, now()])?;
        Ok(())
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.settle_the_past();
        let _ = self.db.execute("update sessions set open = 0 where id = ?1", [&self.session]);
    }
}
