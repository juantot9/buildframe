//! What an adapter talks to: JSON lines on stdin and stdout, for as long as the session lives.

use crate::picture::Camera;
use crate::store::{self, event, now};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

struct Bridge {
    db: Connection,
    session: String,
    camera: Option<Camera>,
    busy: bool,
    /// The message handed to the session and not yet finished.
    ours: Option<i64>,
    /// Our message's turn has started.
    running: bool,
    /// Free again: something may have been waiting meanwhile.
    look: bool,
}

fn say(value: Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{value}");
    let _ = out.flush();
}

pub fn run() {
    let (tx, rx) = channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let db = store::open().expect("open the database");
    let mut bridge = Bridge { db, session: String::new(), camera: None, busy: false, ours: None, running: false, look: false };
    let mut seen = -1i64;
    loop {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(line) => match serde_json::from_str::<Value>(&line) {
                Ok(value) => {
                    bridge.hear(&value);
                    bridge.look = true;
                }
                Err(error) => say(json!({ "type": "bad-line", "why": error.to_string() })),
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        // Costs microseconds, and changes only when another process wrote.
        let version: i64 = bridge.db.query_row("pragma data_version", [], |r| r.get(0)).unwrap_or(seen);
        if version != seen || bridge.look {
            seen = version;
            bridge.look = false;
            bridge.hand_over();
        }
    }
    bridge.close();
}

impl Bridge {
    fn picture(&self, why: &str) {
        if let Some((tree, took)) = self.camera.as_ref().and_then(Camera::take) {
            let done = self.db.execute("insert into pictures(session, at, why, tree, took) values(?1, ?2, ?3, ?4, ?5)", params![self.session, now(), why, tree, took]);
            done.expect("save a picture");
        }
    }

    fn hear(&mut self, value: &Value) {
        let text = |key: &str| value[key].as_str().unwrap_or("").to_string();
        let kind = text("type");
        if kind == "hello" {
            self.session = text("session");
            self.camera = Camera::new(Path::new(&text("cwd")), &store::home());
            let root = self.camera.as_ref().map(|c| c.root().display().to_string()).unwrap_or_default();
            let known: Option<String> = self.db.query_row("select state from sessions where id = ?1", [&self.session], |r| r.get(0)).optional().unwrap();
            // Whatever was handed over when the last bridge died has an outcome nobody saw.
            self.db.execute("update messages set state = 'unknown' where session = ?1 and state in ('handed', 'working')", [&self.session]).unwrap();
            self.db
                .execute("insert into sessions values(?1, ?2, ?3, 'open', ?4) on conflict(id) do update set state = 'open', at = ?4", params![self.session, text("harness"), root, now()])
                .unwrap();
            event(&self.db, &self.session, "hello", &value.to_string()).unwrap();
            self.picture(if known.is_some() { "back" } else { "hello" });
            say(json!({ "type": "ready", "known": known.is_some(), "root": root }));
            return;
        }
        event(&self.db, &self.session, &kind, &value.to_string()).unwrap();
        match kind.as_str() {
            "turn-start" => {
                self.busy = true;
                self.picture("turn-start");
                if let Some(id) = self.ours.filter(|_| value["ours"] == true) {
                    self.running = true;
                    self.db.execute("update messages set state = 'working', started = ?2 where id = ?1", params![id, value["at"].as_i64().map(|ms| ms * 1000)]).unwrap();
                }
            }
            "tool-start" => {
                self.picture("tool-start");
                say(json!({ "type": "go", "id": value["id"] }));
            }
            "tool-end" => self.picture("tool-end"),
            "turn-end" => {
                self.picture("turn-end");
                self.busy = false;
                if let Some(id) = self.ours.take_if(|_| self.running) {
                    self.running = false;
                    let state = if value["foreign"] == true { "unknown" } else if value["reason"] == "answer" { "done" } else { "failed" };
                    self.db.execute("update messages set state = ?2, ended = ?3, answer = ?4 where id = ?1", params![id, state, now(), value["answer"].as_str()]).unwrap();
                }
            }
            "refused" => {
                if let Some(id) = self.ours.take() {
                    self.db.execute("update messages set state = 'failed' where id = ?1", [id]).unwrap();
                }
            }
            _ => {}
        }
    }

    fn hand_over(&mut self) {
        if self.busy || self.ours.is_some() || self.session.is_empty() {
            return;
        }
        let next = self.db.query_row("select id, body from messages where session = ?1 and state = 'waiting' order by id limit 1", [&self.session], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)));
        if let Ok((id, body)) = next {
            // Recorded before it leaves, so a crash can only make it unknown, never send it twice.
            self.db.execute("update messages set state = 'handed', handed = ?2 where id = ?1", params![id, now()]).unwrap();
            self.ours = Some(id);
            say(json!({ "type": "submit", "id": id, "text": body }));
        }
    }

    fn close(&mut self) {
        if self.session.is_empty() {
            return;
        }
        self.db.execute("update messages set state = 'unknown' where session = ?1 and state in ('handed', 'working')", [&self.session]).unwrap();
        self.db.execute("update sessions set state = 'closed', at = ?2 where id = ?1", params![self.session, now()]).unwrap();
        event(&self.db, &self.session, "closed", "{}").unwrap();
    }
}
