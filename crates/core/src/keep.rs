//! Pinning, deleting, and the clean-up of old sessions.

use crate::store::now;
use crate::{Error, Project, Result};
use rusqlite::params;

const DAY: i64 = 24 * 60 * 60 * 1000;

impl Project {
    pub fn pin(&self, session: &str, pinned: bool) -> Result<()> {
        self.db.execute("update sessions set pinned = ?2 where id = ?1", params![session, pinned])?;
        Ok(())
    }

    /// Deletes a session and everything written on it. Refused while it is being recorded.
    pub fn delete(&mut self, session: &str) -> Result<()> {
        if self.is_open(session) {
            return Err(Error::StillRecording);
        }
        let change = self.db.transaction()?;
        // Comments sent from commits to this session are kept, and become unsent again.
        let sent_here = "(select id from messages where session = ?1)";
        change.execute(
            &format!("update comments set message = null where message in {sent_here} and session <> ?1"),
            [session],
        )?;
        change.execute("delete from comments where session = ?1", [session])?;
        change.execute("delete from reviewed where session = ?1", [session])?;
        change.execute("delete from looked where session = ?1", [session])?;
        change.execute("delete from sessions where id = ?1", [session])?;
        change.commit()?;
        self.clean_pictures()
    }

    /// Deletes sessions untouched for more than `days`, unless pinned or recording. None keeps them all.
    /// Returns how many were deleted.
    pub fn clean(&mut self, days: Option<u32>) -> Result<usize> {
        let Some(days) = days else { return Ok(0) };
        let before = now() - i64::from(days) * DAY;
        let old: Vec<String> = {
            let sql = "select id from sessions where root = ?1 and pinned = 0 and last < ?2";
            let mut query = self.db.prepare(sql)?;
            let rows = query.query_map(params![self.root().to_string_lossy(), before], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut deleted = 0;
        for session in old {
            match self.delete(&session) {
                Ok(()) => deleted += 1,
                Err(Error::StillRecording) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(deleted)
    }

    /// Drops pictures no session needs. Waits for a moment when nothing is recording here.
    fn clean_pictures(&self) -> Result<()> {
        let open: i64 = self.db.query_row(
            "select count(*) from sessions where root = ?1 and open = 1 and seen > ?2",
            params![self.root().to_string_lossy(), now() - crate::record::ALIVE_FOR],
            |r| r.get(0),
        )?;
        if open > 0 {
            return Ok(());
        }
        let trees: Vec<String> = {
            let sql = "select before from steps join sessions on sessions.id = steps.session where root = ?1
                       union select after from steps join sessions on sessions.id = steps.session where root = ?1
                       union select tree from sessions where root = ?1";
            let mut query = self.db.prepare(sql)?;
            let rows = query.query_map([self.root().to_string_lossy()], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        self.camera.forget_old_indexes(std::time::Duration::from_secs(24 * 60 * 60));
        self.camera.keep_only(&trees)
    }
}
