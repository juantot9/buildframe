//! Taking Steps off the list, and bringing them back. Nothing is deleted.

use crate::{Project, Result};
use rusqlite::params;

impl Project {
    /// Clears these Steps and returns the ones it did. One still running, or with a comment that is
    /// not sent or has no outcome yet, stays: clearing must never hide what waits for someone.
    pub fn clear_steps(&mut self, session: &str, steps: &[i64]) -> Result<Vec<i64>> {
        let sql = "update steps set cleared = 1 where session = ?1 and id = ?2 and cleared = 0
                   and (ended is not null or not exists(select 1 from sessions where id = ?1 and open = 1))
                   and not exists(
                       select 1 from comments left join messages on messages.id = comments.message
                       where comments.session = ?1 and comments.step = ?2
                       and (messages.id is null or messages.state in ('waiting', 'handed', 'working')))";
        let change = self.db.transaction()?;
        let mut done = Vec::new();
        for step in steps {
            if change.execute(sql, params![session, step])? > 0 {
                done.push(*step);
            }
        }
        change.commit()?;
        Ok(done)
    }

    /// Brings these Steps back to the list, or every cleared one when there is no list.
    pub fn bring_back(&mut self, session: &str, steps: Option<&[i64]>) -> Result<()> {
        let Some(steps) = steps else {
            self.db.execute("update steps set cleared = 0 where session = ?1 and cleared = 1", [session])?;
            return Ok(());
        };
        let change = self.db.transaction()?;
        for step in steps {
            change.execute("update steps set cleared = 0 where session = ?1 and id = ?2", params![session, step])?;
        }
        change.commit()?;
        Ok(())
    }
}
