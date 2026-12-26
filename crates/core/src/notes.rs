//! Comments, messages and reviewed marks: everything the person adds.

use crate::compose::{self, Part};
use crate::record::ALIVE_FOR;
use crate::store::now;
use crate::{Anchor, Comment, CommentState, FileChange, Place, Project, Result, Session};
use rusqlite::params;
use std::rc::Rc;

struct Saved {
    anchor: Anchor,
    quote: String,
    text: String,
    message: Option<(i64, String, Option<String>)>,
}

impl Project {
    fn saved(&self, session: &str) -> Result<Vec<Saved>> {
        // A bridge that was killed could not write what became of its message, and nobody else will know.
        let sql = "select step, path, side, line, quote, comments.body, messages.id,
                   case when state in ('handed', 'working') and (sessions.open = 0 or sessions.seen <= ?2)
                   then 'unknown' else state end, answer
                   from comments left join messages on messages.id = comments.message
                   left join sessions on sessions.id = messages.session
                   where comments.session = ?1 order by comments.id";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map(params![session, now() - ALIVE_FOR], |r| {
            let message: Option<i64> = r.get(6)?;
            Ok(Saved {
                anchor: Anchor {
                    step: r.get(0)?,
                    path: r.get(1)?,
                    old_side: r.get::<_, String>(2)? == "old",
                    line: r.get(3)?,
                },
                quote: r.get(4)?,
                text: r.get(5)?,
                message: message.map(|id| Ok::<_, rusqlite::Error>((id, r.get(7)?, r.get(8)?))).transpose()?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn text(&mut self, tree: &str, path: &str) -> Option<Rc<str>> {
        let key = (tree.to_string(), path.to_string());
        if let Some(known) = self.texts.get(&key) {
            return known;
        }
        let text = self.camera.file(tree, path).map(Rc::from);
        self.texts.insert(key, text.clone());
        text
    }

    pub(crate) fn read_comments(&mut self, session: &mut Session, latest: Option<&str>) -> Result<()> {
        // One message has one answer: it goes with its first comment, and the others point there.
        let mut answered: Vec<(i64, String)> = Vec::new();
        for saved in self.saved(&session.id)? {
            let first = session.steps.iter().position(|s| s.id == saved.anchor.step).map(|s| Place::start(s, 0));
            let Some(place) = session.find(&saved.anchor).or(first) else {
                continue;
            };
            // An old line is history already; it cannot change again.
            let same =
                |text: Rc<str>| text.lines().any(|l| l.replace('\t', "    ").trim_end() == saved.quote.trim_end());
            let kept = match latest.filter(|_| !saved.anchor.old_side) {
                Some(tree) => self.text(tree, &saved.anchor.path).is_some_and(same),
                None => true,
            };
            let (state, answer) = match saved.message {
                None => (CommentState::NotSent, None),
                Some((id, state, answer)) => {
                    let elsewhere = answered
                        .iter()
                        .find(|(known, _)| *known == id)
                        .map(|(_, at)| format!("See the answer at {at}."));
                    let here = format!("{}:{}", saved.anchor.path, saved.anchor.line);
                    let answer = answer.map(|full| elsewhere.unwrap_or(full));
                    answered.push((id, here));
                    (CommentState::from_word(&state), answer)
                }
            };
            session
                .comments
                .insert(place, Comment { text: saved.text, state, answer, original: (!kept).then_some(saved.quote) });
        }
        Ok(())
    }

    /// Saves an unsent comment as it is now. An empty one is removed.
    pub fn write_comment(&self, session: &str, anchor: &Anchor, quote: &str, text: &str) -> Result<()> {
        let side = if anchor.old_side { "old" } else { "new" };
        if text.trim().is_empty() {
            let sql = "delete from comments where session = ?1 and step = ?2 and path = ?3 and side = ?4 and line = ?5 and message is null";
            self.db.execute(sql, params![session, anchor.step, anchor.path, side, anchor.line])?;
            return Ok(());
        }
        let sql = "insert into comments(session, step, path, side, line, quote, body, written) values(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                   on conflict(session, step, path, side, line) do update set body = ?7, written = ?8 where message is null";
        self.db.execute(sql, params![session, anchor.step, anchor.path, side, anchor.line, quote, text, now()])?;
        Ok(())
    }

    /// Puts the unsent comments on these Steps in one message to an open session, which is
    /// another one when the Steps are commits or uncommitted changes. None when there were none.
    /// The caller checks that the session is open first.
    pub fn send(&mut self, from: &Session, to: &str) -> Result<Option<usize>> {
        let change = self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut unsent: Vec<(i64, Part)> = Vec::new();
        // Only what is on screen: another commit may have comments the person is not looking at.
        for step in &from.steps {
            let sql = "select id, body, path, line, side, quote from comments
                       where session = ?1 and step = ?2 and message is null and trim(body) <> '' order by path, line";
            let mut query = change.prepare_cached(sql)?;
            let rows = query.query_map(params![from.id, step.id], |r| {
                let part = Part {
                    text: r.get(1)?,
                    path: r.get(2)?,
                    line: r.get(3)?,
                    old_side: r.get::<_, String>(4)? == "old",
                    quote: r.get(5)?,
                    commit: step.commit.as_ref().map(|c| c.short().into()),
                };
                Ok((r.get(0)?, part))
            })?;
            for row in rows {
                unsent.push(row?);
            }
        }
        if unsent.is_empty() {
            return Ok(None);
        }
        let (ids, parts): (Vec<i64>, Vec<Part>) = unsent.into_iter().unzip();
        let body = compose::message(&parts);
        change.execute(
            "insert into messages(session, body, state, saved) values(?1, ?2, 'waiting', ?3)",
            params![to, body, now()],
        )?;
        let message = change.last_insert_rowid();
        for id in &ids {
            change.execute("update comments set message = ?2 where id = ?1", params![id, message])?;
        }
        change.commit()?;
        Ok(Some(ids.len()))
    }

    pub fn set_reviewed(&self, session: &str, step: i64, file: &FileChange, reviewed: bool) -> Result<()> {
        if reviewed {
            let sql = "insert or replace into reviewed(session, step, path, content) values(?1, ?2, ?3, ?4)";
            self.db.execute(sql, params![session, step, file.path, file.content])?;
        } else {
            let sql = "delete from reviewed where session = ?1 and step = ?2 and path = ?3";
            self.db.execute(sql, params![session, step, file.path])?;
        }
        Ok(())
    }
}
