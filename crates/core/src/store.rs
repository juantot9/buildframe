//! One SQLite file, opened by every process. There is no server.

use crate::Result;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Where everything is kept. `BFRAME_HOME` replaces it, for tests and trials.
pub fn home() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(own) = var("BFRAME_HOME") {
        return own;
    }
    let user = var("HOME").or_else(|| var("USERPROFILE")).unwrap_or_default();
    if cfg!(windows) {
        var("LOCALAPPDATA").unwrap_or_else(|| user.join("AppData").join("Local")).join("bframe")
    } else if cfg!(target_os = "macos") {
        user.join("Library/Application Support/bframe")
    } else {
        var("XDG_STATE_HOME").unwrap_or_else(|| user.join(".local/state")).join("bframe")
    }
}

/// Milliseconds since 1970: comparable between processes on one machine.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Each entry runs once, in order. Never edit one that has shipped; add another.
const CHANGES: &[&str] = &[
    "
    create table sessions(
        id text primary key, harness text not null, root text not null,
        created integer not null, last integer not null,
        -- The bridge writes here while it lives, so a killed one is noticed.
        seen integer not null, open integer not null,
        -- The newest picture of the working tree.
        tree text not null
    );
    create table steps(
        id integer primary key, session text not null references sessions on delete cascade,
        kind text not null, title text not null, started integer not null, ended integer,
        before text not null, after text not null, message integer
    );
    create index steps_by_session on steps(session, id);
    create table credits(
        step integer not null references steps on delete cascade, session text not null,
        at integer not null, path text not null, who text not null, detail text not null,
        primary key(step, path)
    );
    create index credits_by_time on credits(at);
    create table messages(
        id integer primary key, session text not null references sessions on delete cascade,
        body text not null, state text not null, saved integer not null, answer text
    );
    create table comments(
        id integer primary key, session text not null, step integer not null,
        path text not null, side text not null, line integer not null, quote text not null,
        body text not null, written integer not null, message integer references messages,
        unique(session, step, path, side, line)
    );
    create table reviewed(
        session text not null, step integer not null, path text not null,
        -- What the file was when it was reviewed. Anything else reopens it.
        content text not null,
        primary key(session, step, path)
    );
",
    "
    alter table sessions add column pinned integer not null default 0;
",
    // What windows compare to know when to read again. Any write moves SQLite's data_version, a
    // bridge's heartbeat (sessions.seen) every 2 seconds included; this counts only what is shown.
    "
    create table changes(count integer not null);
    insert into changes values(0);
    create trigger sessions_added after insert on sessions begin update changes set count = count + 1; end;
    create trigger sessions_changed after update of id, harness, root, created, last, open, tree, pinned on sessions
        begin update changes set count = count + 1; end;
    create trigger sessions_gone after delete on sessions begin update changes set count = count + 1; end;
    create trigger steps_added after insert on steps begin update changes set count = count + 1; end;
    create trigger steps_changed after update on steps begin update changes set count = count + 1; end;
    create trigger steps_gone after delete on steps begin update changes set count = count + 1; end;
    create trigger credits_added after insert on credits begin update changes set count = count + 1; end;
    create trigger credits_changed after update on credits begin update changes set count = count + 1; end;
    create trigger credits_gone after delete on credits begin update changes set count = count + 1; end;
    create trigger messages_added after insert on messages begin update changes set count = count + 1; end;
    create trigger messages_changed after update on messages begin update changes set count = count + 1; end;
    create trigger messages_gone after delete on messages begin update changes set count = count + 1; end;
    create trigger comments_added after insert on comments begin update changes set count = count + 1; end;
    create trigger comments_changed after update on comments begin update changes set count = count + 1; end;
    create trigger comments_gone after delete on comments begin update changes set count = count + 1; end;
    create trigger reviewed_added after insert on reviewed begin update changes set count = count + 1; end;
    create trigger reviewed_changed after update on reviewed begin update changes set count = count + 1; end;
    create trigger reviewed_gone after delete on reviewed begin update changes set count = count + 1; end;
",
    // From a trial of clearing Steps by hand. Nothing reads it, but databases already have it.
    "
    alter table steps add column cleared integer not null default 0;
",
    // The changes the person has looked at (look.rs). No trigger: other windows need not read again.
    "
    create table looked(session text not null, change integer not null, primary key(session, change)) without rowid;
",
];

pub fn open(home: &Path) -> Result<Connection> {
    make_private(home)?;
    let mut db = Connection::open(home.join("bframe.db"))?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "synchronous", "FULL")?;
    db.pragma_update(None, "foreign_keys", true)?;
    // Two processes may start together, so check again once the write lock is ours.
    let version = |db: &Connection| db.query_row("pragma user_version", [], |r| r.get::<_, usize>(0));
    if version(&db)? < CHANGES.len() {
        let change = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for sql in &CHANGES[version(&change)?.min(CHANGES.len())..] {
            change.execute_batch(sql)?;
        }
        change.pragma_update(None, "user_version", CHANGES.len())?;
        change.commit()?;
    }
    Ok(db)
}

fn make_private(folder: &Path) -> Result<()> {
    std::fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}
