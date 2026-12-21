//! One SQLite file, shared by every process. No server.

use rusqlite::{Connection, Result, params};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("BFRAME_HOME").expect("set BFRAME_HOME"))
}

/// Microseconds since 1970: comparable between processes on one machine.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros() as i64
}

pub fn open() -> Result<Connection> {
    std::fs::create_dir_all(home()).unwrap();
    let db = Connection::open(home().join("bframe.db"))?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    // Full: a saved message survives a power cut, which is one of the five guarantees.
    db.pragma_update(None, "synchronous", "FULL")?;
    db.execute_batch(
        "create table if not exists sessions(id text primary key, harness text, root text, state text, at integer);
         create table if not exists events(n integer primary key, session text, at integer, kind text, body text);
         create table if not exists pictures(n integer primary key, session text, at integer, why text, tree text, took integer);
         create table if not exists messages(id integer primary key, session text, body text, state text, saved integer, handed integer, started integer, ended integer, answer text);",
    )?;
    Ok(db)
}

pub fn event(db: &Connection, session: &str, kind: &str, body: &str) -> Result<()> {
    db.execute("insert into events(session, at, kind, body) values(?1, ?2, ?3, ?4)", params![session, now(), kind, body])?;
    Ok(())
}

pub fn send(db: &Connection, session: &str, body: &str) -> Result<i64> {
    db.execute("insert into messages(session, body, state, saved) values(?1, ?2, 'waiting', ?3)", params![session, body, now()])?;
    Ok(db.last_insert_rowid())
}
