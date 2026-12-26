//! Which changes the person has looked at, so what is new since then can be told apart.

use crate::{Change, FileChange, LineKind, Place, Project, Result, Session, StepKind};
use rusqlite::params;
use std::collections::HashSet;

/// FNV-1a. It is saved, so it must give the same number in every version of the program.
struct Digest(u64);

impl Digest {
    fn new() -> Digest {
        Digest(0xcbf2_9ce4_8422_2325)
    }
    fn add(&mut self, bytes: &[u8]) {
        // The end of each piece counts too: "ab" and "c" are not "a" and "bc".
        for byte in bytes.iter().chain([&0xff]) {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// What a change does, wherever it is in the file: an edit above it does not make it new.
fn key(step: i64, file: &FileChange, change: Option<&Change>) -> i64 {
    let mut digest = Digest::new();
    digest.add(&step.to_le_bytes());
    digest.add(file.path.as_bytes());
    match change {
        Some(change) => {
            for line in change.lines.iter().filter(|l| l.kind != LineKind::Context) {
                digest.add(if line.kind == LineKind::Added { b"+" } else { b"-" });
                digest.add(line.text.as_bytes());
            }
        }
        None => digest.add(file.content.as_bytes()),
    }
    digest.0 as i64
}

impl Session {
    /// Every change that someone else made, in order, with the number it is remembered by.
    pub fn change_keys(&self) -> Vec<(Place, i64)> {
        let mut out = Vec::new();
        for (step, s) in self.steps.iter().enumerate().filter(|(_, s)| s.kind != StepKind::Yours) {
            for (file, f) in s.files.iter().enumerate() {
                for change in 0..f.changes.len().max(1) {
                    out.push((Place { step, file, change, line: 0 }, key(s.id, f, f.changes.get(change))));
                }
            }
        }
        out
    }
}

/// Saved with the first look, so a session opened before it had any change is not taken for one never opened.
const OPENED: i64 = 0;

impl Project {
    /// The changes looked at before now. The first time a session is opened, nothing in it is new.
    pub fn looked_at(&mut self, session: &str, present: &[i64]) -> Result<HashSet<i64>> {
        let change = self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let known: HashSet<i64> = {
            let mut query = change.prepare("select change from looked where session = ?1")?;
            let rows = query.query_map([session], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let present: HashSet<i64> = present.iter().copied().chain([OPENED]).collect();
        let (known, sql, list) = if known.is_empty() {
            (present.clone(), "insert or ignore into looked values(?1, ?2)", present)
        } else {
            // Changes that are gone, committed or written over, need no remembering.
            let gone = known.difference(&present).copied().collect();
            (known, "delete from looked where session = ?1 and change = ?2", gone)
        };
        {
            let mut write = change.prepare(sql)?;
            for number in list {
                write.execute(params![session, number])?;
            }
        }
        change.commit()?;
        Ok(known)
    }

    /// Remembers that the person has looked at these.
    pub fn look_at(&mut self, session: &str, changes: &[i64]) -> Result<()> {
        let change = self.db.transaction()?;
        for number in changes {
            change.execute("insert or ignore into looked values(?1, ?2)", params![session, number])?;
        }
        change.commit()?;
        Ok(())
    }
}
